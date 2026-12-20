#!/usr/bin/env node
// SPDX-License-Identifier: Apache-2.0
// Zero-dependency Node.js (ESM) logger for CogsBeacon (`cogsbeacon/record@1` JSONL).
// Privacy: prompt/input text is hashed in memory (`input_hash`, `prefix_hash`, first 32 hex
// chars of SHA-256 per docs/SPEC.md §3.3) and discarded immediately.

import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";

const SCHEMA = "cogsbeacon/record@1";

function canonicalize(value) {
  if (Array.isArray(value)) {
    return `[${value.map(canonicalize).join(",")}]`;
  }
  if (value !== null && typeof value === "object") {
    const keys = Object.keys(value).sort();
    return `{${keys.map((k) => `${JSON.stringify(k)}:${canonicalize(value[k])}`).join(",")}}`;
  }
  return JSON.stringify(value);
}

export function textHashes(inputPayload) {
  const canonical = typeof inputPayload === "string" ? inputPayload : canonicalize(inputPayload);
  const inputHash = crypto.createHash("sha256").update(canonical, "utf8").digest("hex").slice(0, 32);
  const prefix = canonical.slice(0, 1024);
  const prefixHash = crypto.createHash("sha256").update(prefix, "utf8").digest("hex").slice(0, 32);
  return { inputHash, prefixHash };
}

export class CogsBeaconLogger {
  constructor(filePath, { writeHeader = true } = {}) {
    this.filePath = path.resolve(filePath);
    fs.mkdirSync(path.dirname(this.filePath), { recursive: true });
    if (writeHeader && (!fs.existsSync(this.filePath) || fs.statSync(this.filePath).size === 0)) {
      fs.appendFileSync(this.filePath, `${JSON.stringify({ schema: SCHEMA })}\n`, "utf8");
    }
  }

  logRecord(opts) {
    if (opts.inputTokens == null && opts.uncachedInputTokens == null) {
      throw new Error("either inputTokens or uncachedInputTokens is required");
    }
    const rec = {
      ts: opts.ts || new Date().toISOString(),
      model: opts.model,
      output_tokens: Math.trunc(opts.outputTokens ?? 0),
    };
    if (opts.provider) rec.provider = String(opts.provider).trim().toLowerCase();
    if (opts.inputTokens != null) rec.input_tokens = Math.trunc(opts.inputTokens);
    if (opts.uncachedInputTokens != null) {
      rec.uncached_input_tokens = Math.trunc(opts.uncachedInputTokens);
    }
    if (opts.cacheReadTokens) rec.cache_read_tokens = Math.trunc(opts.cacheReadTokens);
    if (opts.cacheWriteTokens != null) rec.cache_write_tokens = opts.cacheWriteTokens;
    if (opts.reasoningTokens != null) rec.reasoning_tokens = Math.trunc(opts.reasoningTokens);
    if (opts.serviceTier) rec.service_tier = opts.serviceTier;
    if (opts.status != null) rec.status = opts.status;
    if (opts.traceId) rec.trace_id = opts.traceId;
    if (opts.spanId) rec.span_id = opts.spanId;
    if (opts.attempt != null) rec.attempt = Math.trunc(opts.attempt);
    if (opts.idempotencyKey) rec.idempotency_key = opts.idempotencyKey;
    if (opts.inputPayload != null) {
      const { inputHash, prefixHash } = textHashes(opts.inputPayload);
      rec.input_hash = inputHash;
      rec.prefix_hash = prefixHash;
    }
    if (opts.errorType) rec.error_type = opts.errorType;
    if (opts.featureTag) rec.feature_tag = opts.featureTag;
    if (opts.region) rec.region = opts.region;
    if (opts.latencyMs != null) rec.latency_ms = Math.trunc(opts.latencyMs);

    fs.appendFileSync(this.filePath, `${canonicalize(rec)}\n`, "utf8");
    return rec;
  }

  logOpenAI({ model, usage, inputPayload, status = "ok", ...rest }) {
    const promptTokens = usage.prompt_tokens ?? usage.input_tokens ?? 0;
    const completionTokens = usage.completion_tokens ?? usage.output_tokens ?? 0;
    const details = usage.prompt_tokens_details || usage.input_tokens_details || {};
    const compDetails = usage.completion_tokens_details || usage.output_tokens_details || {};
    return this.logRecord({
      provider: "openai",
      model,
      inputTokens: promptTokens,
      cacheReadTokens: details.cached_tokens ?? 0,
      outputTokens: completionTokens,
      reasoningTokens: compDetails.reasoning_tokens,
      inputPayload,
      status,
      ...rest,
    });
  }

  logAnthropic({ model, usage, inputPayload, status = "ok", ...rest }) {
    const cacheWrite = usage.cache_creation_input_tokens ?? 0;
    return this.logRecord({
      provider: "anthropic",
      model,
      uncachedInputTokens: usage.input_tokens ?? 0,
      cacheReadTokens: usage.cache_read_input_tokens ?? 0,
      cacheWriteTokens: cacheWrite > 0 ? cacheWrite : undefined,
      outputTokens: usage.output_tokens ?? 0,
      inputPayload,
      status,
      ...rest,
    });
  }
}

if (process.argv[2] === "--self-test") {
  const outPath = process.argv[3] || "/tmp/cogsbeacon-sdk-node.jsonl";
  if (fs.existsSync(outPath)) fs.unlinkSync(outPath);
  const logger = new CogsBeaconLogger(outPath);
  const secretMessages = [
    { role: "system", content: "You are a helpful assistant. CB-SECRET-MARKER" },
    { role: "user", content: "Summarize ticket #42 with CB-SECRET-MARKER" },
  ];
  logger.logOpenAI({
    model: "gpt-4o-mini",
    usage: {
      prompt_tokens: 1200,
      completion_tokens: 180,
      prompt_tokens_details: { cached_tokens: 800 },
    },
    inputPayload: secretMessages,
    traceId: "sdk-node-1",
    featureTag: "sdk-demo",
    ts: "2026-12-16T10:00:00Z",
  });
  logger.logAnthropic({
    model: "claude-sonnet-4-5",
    usage: { input_tokens: 500, cache_read_input_tokens: 1000, output_tokens: 220 },
    inputPayload: secretMessages,
    traceId: "sdk-node-2",
    featureTag: "sdk-demo",
    ts: "2026-12-16T10:01:00Z",
  });
  const raw = fs.readFileSync(outPath, "utf8");
  if (raw.includes("CB-SECRET-MARKER")) {
    console.error("FAIL: secret marker leaked into JSONL");
    process.exit(1);
  }
  console.log(`PASS: wrote ${outPath} (${raw.trim().split("\n").length} lines, zero prompt text)`);
}
