#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Zero-dependency Python logger for CogsBeacon (`cogsbeacon/record@1` JSONL).

Privacy: prompt/input text is hashed in memory into `input_hash` and `prefix_hash`
(first 32 hex chars of SHA-256 per docs/SPEC.md §3.3) and immediately discarded.
Prompt and response text are never written to disk.
"""

from __future__ import annotations

import hashlib
import json
import sys
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

SCHEMA = "cogsbeacon/record@1"


def canonical_json(value: Any) -> str:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False)


def text_hashes(input_payload: Any) -> tuple[str, str]:
    """Return (input_hash, prefix_hash) per docs/SPEC.md §3.3."""
    if isinstance(input_payload, str):
        canonical = input_payload
    else:
        canonical = canonical_json(input_payload)
    full_hash = hashlib.sha256(canonical.encode("utf-8")).hexdigest()[:32]
    prefix = canonical[:1024]
    prefix_hash = hashlib.sha256(prefix.encode("utf-8")).hexdigest()[:32]
    return full_hash, prefix_hash


def utc_now_iso() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.%fZ")


class CogsBeaconLogger:
    """Append-only JSONL writer emitting `cogsbeacon/record@1` records."""

    def __init__(self, path: str | Path, *, write_header: bool = True) -> None:
        self.path = Path(path)
        self.path.parent.mkdir(parents=True, exist_ok=True)
        if write_header and (not self.path.exists() or self.path.stat().st_size == 0):
            with self.path.open("a", encoding="utf-8") as fh:
                fh.write(json.dumps({"schema": SCHEMA}, separators=(",", ":")) + "\n")

    def log_record(
        self,
        *,
        model: str,
        provider: str | None = None,
        input_tokens: int | None = None,
        uncached_input_tokens: int | None = None,
        cache_read_tokens: int = 0,
        cache_write_tokens: int | dict[str, int] | None = None,
        output_tokens: int = 0,
        reasoning_tokens: int | None = None,
        service_tier: str | None = None,
        status: str | int | None = None,
        trace_id: str | None = None,
        span_id: str | None = None,
        attempt: int | None = None,
        idempotency_key: str | None = None,
        input_payload: Any = None,
        error_type: str | None = None,
        feature_tag: str | None = None,
        region: str | None = None,
        latency_ms: int | None = None,
        ts: str | None = None,
    ) -> dict[str, Any]:
        if input_tokens is None and uncached_input_tokens is None:
            raise ValueError("either input_tokens or uncached_input_tokens is required")

        rec: dict[str, Any] = {
            "ts": ts or utc_now_iso(),
            "model": model,
            "output_tokens": int(output_tokens),
        }
        if provider:
            rec["provider"] = provider.strip().lower()
        if input_tokens is not None:
            rec["input_tokens"] = int(input_tokens)
        if uncached_input_tokens is not None:
            rec["uncached_input_tokens"] = int(uncached_input_tokens)
        if cache_read_tokens:
            rec["cache_read_tokens"] = int(cache_read_tokens)
        if cache_write_tokens is not None:
            rec["cache_write_tokens"] = cache_write_tokens
        if reasoning_tokens is not None:
            rec["reasoning_tokens"] = int(reasoning_tokens)
        if service_tier:
            rec["service_tier"] = service_tier
        if status is not None:
            rec["status"] = status
        if trace_id:
            rec["trace_id"] = trace_id
        if span_id:
            rec["span_id"] = span_id
        if attempt is not None:
            rec["attempt"] = int(attempt)
        if idempotency_key:
            rec["idempotency_key"] = idempotency_key
        if input_payload is not None:
            in_hash, pref_hash = text_hashes(input_payload)
            rec["input_hash"] = in_hash
            rec["prefix_hash"] = pref_hash
        if error_type:
            rec["error_type"] = error_type
        if feature_tag:
            rec["feature_tag"] = feature_tag
        if region:
            rec["region"] = region
        if latency_ms is not None:
            rec["latency_ms"] = int(latency_ms)

        with self.path.open("a", encoding="utf-8") as fh:
            fh.write(json.dumps(rec, sort_keys=True, separators=(",", ":")) + "\n")
        return rec

    def log_openai(
        self,
        *,
        model: str,
        usage: dict[str, Any],
        input_payload: Any = None,
        status: str | int = "ok",
        **kwargs: Any,
    ) -> dict[str, Any]:
        """Log an OpenAI Chat/Responses usage dict (prompt/input tokens are inclusive of cache)."""
        prompt_tokens = usage.get("prompt_tokens", usage.get("input_tokens", 0))
        completion_tokens = usage.get("completion_tokens", usage.get("output_tokens", 0))
        details = usage.get("prompt_tokens_details") or usage.get("input_tokens_details") or {}
        cached = int(details.get("cached_tokens", 0) or 0)
        comp_details = usage.get("completion_tokens_details") or usage.get("output_tokens_details") or {}
        reasoning = comp_details.get("reasoning_tokens")
        return self.log_record(
            provider="openai",
            model=model,
            input_tokens=int(prompt_tokens),
            cache_read_tokens=cached,
            output_tokens=int(completion_tokens),
            reasoning_tokens=int(reasoning) if reasoning is not None else None,
            input_payload=input_payload,
            status=status,
            **kwargs,
        )

    def log_anthropic(
        self,
        *,
        model: str,
        usage: dict[str, Any],
        input_payload: Any = None,
        status: str | int = "ok",
        **kwargs: Any,
    ) -> dict[str, Any]:
        """Log an Anthropic Messages usage dict (input_tokens excludes cache read/write)."""
        uncached = int(usage.get("input_tokens", 0) or 0)
        cache_read = int(usage.get("cache_read_input_tokens", 0) or 0)
        cache_write = int(usage.get("cache_creation_input_tokens", 0) or 0)
        output_tokens = int(usage.get("output_tokens", 0) or 0)
        return self.log_record(
            provider="anthropic",
            model=model,
            uncached_input_tokens=uncached,
            cache_read_tokens=cache_read,
            cache_write_tokens=cache_write if cache_write > 0 else None,
            output_tokens=output_tokens,
            input_payload=input_payload,
            status=status,
            **kwargs,
        )


def _self_test(out_path: Path) -> int:
    if out_path.exists():
        out_path.unlink()
    logger = CogsBeaconLogger(out_path)
    secret_messages = [
        {"role": "system", "content": "You are a helpful assistant. CB-SECRET-MARKER"},
        {"role": "user", "content": "Summarize ticket #42 with CB-SECRET-MARKER"},
    ]
    logger.log_openai(
        model="gpt-4o-mini",
        usage={
            "prompt_tokens": 1200,
            "completion_tokens": 180,
            "prompt_tokens_details": {"cached_tokens": 800},
        },
        input_payload=secret_messages,
        status="ok",
        trace_id="sdk-trace-1",
        feature_tag="sdk-demo",
        ts="2026-12-16T10:00:00Z",
    )
    logger.log_anthropic(
        model="claude-sonnet-4-5",
        usage={
            "input_tokens": 500,
            "cache_read_input_tokens": 1000,
            "output_tokens": 220,
        },
        input_payload=secret_messages,
        status="ok",
        trace_id="sdk-trace-2",
        feature_tag="sdk-demo",
        ts="2026-12-16T10:01:00Z",
    )
    raw = out_path.read_text(encoding="utf-8")
    if "CB-SECRET-MARKER" in raw:
        print("FAIL: secret marker leaked into JSONL", file=sys.stderr)
        return 1
    print(f"PASS: wrote {out_path} ({len(raw.splitlines())} lines, zero prompt text)")
    return 0


if __name__ == "__main__":
    if len(sys.argv) >= 2 and sys.argv[1] == "--self-test":
        target = Path(sys.argv[2]) if len(sys.argv) >= 3 else Path("/tmp/cogsbeacon-sdk-py.jsonl")
        raise SystemExit(_self_test(target))
    print("Usage: cogsbeacon_logger.py --self-test [OUTPUT.jsonl]", file=sys.stderr)
    raise SystemExit(2)
