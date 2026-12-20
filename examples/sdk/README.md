# CogsBeacon SDK Logging Wrappers (Offline, Zero Text Stored)

Drop-in, zero-dependency helpers that write `cogsbeacon/record@1` JSONL files directly from
Python or Node.js application code.

## Privacy guarantee

- Prompt and response text are **never** written to disk.
- If you pass `input_payload` (a string, message list, or JSON-serializable object), the wrapper
  canonicalizes it in memory, computes:
  - `input_hash`: first 32 hex chars of SHA-256 of the full canonical JSON (`SPEC.md` §3.3),
  - `prefix_hash`: first 32 hex chars of SHA-256 of the first 1,024 characters,
  and immediately drops the raw text before serializing the JSONL line.

## Python (`examples/sdk/python/cogsbeacon_logger.py`)

```python
from cogsbeacon_logger import CogsBeaconLogger

logger = CogsBeaconLogger("usage.jsonl")
logger.log_openai(
    model="gpt-4o-mini",
    usage={"prompt_tokens": 1200, "completion_tokens": 180, "prompt_tokens_details": {"cached_tokens": 800}},
    input_payload=messages,
    status="ok",
    trace_id="trace-1",
    feature_tag="support-chat",
)
```

Self-test:

```sh
python3 examples/sdk/python/cogsbeacon_logger.py --self-test /tmp/cb-sdk-py.jsonl
cogsbeacon report --usage /tmp/cb-sdk-py.jsonl --out /tmp/cb-sdk-py-report
```

## Node.js (`examples/sdk/node/cogsbeacon_logger.mjs`)

```js
import { CogsBeaconLogger } from "./cogsbeacon_logger.mjs";

const logger = new CogsBeaconLogger("usage.jsonl");
logger.logAnthropic({
  model: "claude-sonnet-4-5",
  usage: { input_tokens: 400, cache_read_input_tokens: 800, output_tokens: 150 },
  inputPayload: messages,
  status: "ok",
  traceId: "trace-1",
  featureTag: "code-review",
});
```

Self-test:

```sh
node examples/sdk/node/cogsbeacon_logger.mjs --self-test /tmp/cb-sdk-node.jsonl
cogsbeacon report --usage /tmp/cb-sdk-node.jsonl --out /tmp/cb-sdk-node-report
```
