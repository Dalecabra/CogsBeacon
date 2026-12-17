# Sources (index; H7 builds it from docs/sources/*)

Every external schema, field name or price the code depends on is listed in `docs/sources/<TASK>.md`,
one row per item. Quotes are at most 2 lines. If an item could not be confirmed, write `UNCONFIRMED` and
the adapter must not depend on it.

| ID | Topic | Official URL | Accessed | Quoted field names / sentence | Used by |
|---|---|---|---|---|---|
| S-001 | example | https://... | 2026-12-17 | `gen_ai.usage.input_tokens` | otel |
