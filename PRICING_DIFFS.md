# Pricing cross-check: genai-prices vs LiteLLM

- Snapshot: `genai-prices-555477bbe2a5` (`data/pricing.json`)
- LiteLLM: [`model_prices_and_context_window.json`](https://github.com/BerriAI/litellm/blob/f2e4a55c6a76cbeaa40993bba1306af6976609c1/model_prices_and_context_window.json) at commit `f2e4a55c6a76cbeaa40993bba1306af6976609c1`
- Matching: exact, case-insensitive snapshot `model` id against the LiteLLM key; aliases and `match_prefixes` are not used; the LiteLLM `litellm_provider` must be in the same provider family as the snapshot provider.
- Rates: USD per 1,000,000 tokens (LiteLLM per-token numbers are multiplied by 1,000,000).
- Difference: `|snapshot - litellm| / max(|snapshot|, |litellm|) * 100`. Rows strictly greater than 1% are listed. An explicit `0` is a real price and is compared as such.
- Field map: `cache_write.default` <- `cache_creation_input_token_cost`; `cache_write.1h` <- `cache_creation_input_token_cost_above_1hr`; long context <- `*_above_<N>k_tokens` (1h write: `*_above_1hr_above_<N>k_tokens`). Missing fields on either side are not scored.


## Summary

Matched **203** of **2293** snapshot model entries; compared **726** fields (of which **135** long-context fields); **44** rows differ by more than 1%.

| Provider | Snapshot entries | Matched | Fields compared | Rows > 1% |
|---|---:|---:|---:|---:|
| anthropic | 27 | 16 | 85 | 0 |
| arcee | 12 | 0 | 0 | 0 |
| avian | 24 | 0 | 0 | 0 |
| aws | 130 | 73 | 250 | 0 |
| azure | 22 | 0 | 0 | 0 |
| baseten | 24 | 0 | 0 | 0 |
| cerebras | 7 | 0 | 0 | 0 |
| cloudflare | 59 | 0 | 0 | 0 |
| cohere | 15 | 5 | 8 | 0 |
| cursor | 8 | 0 | 0 | 0 |
| databricks | 21 | 0 | 0 | 0 |
| deepseek | 8 | 5 | 15 | 15 |
| doubleword | 31 | 0 | 0 | 0 |
| elevenlabs | 2 | 0 | 0 | 0 |
| fireworks | 54 | 0 | 0 | 0 |
| github-copilot | 47 | 0 | 0 | 0 |
| google | 94 | 22 | 60 | 0 |
| groq | 34 | 0 | 0 | 0 |
| huggingface_cerebras | 3 | 0 | 0 | 0 |
| huggingface_fireworks-ai | 6 | 0 | 0 | 0 |
| huggingface_groq | 5 | 0 | 0 | 0 |
| huggingface_hyperbolic | 12 | 0 | 0 | 0 |
| huggingface_nebius | 26 | 0 | 0 | 0 |
| huggingface_novita | 85 | 0 | 0 | 0 |
| huggingface_nscale | 24 | 0 | 0 | 0 |
| huggingface_ovhcloud | 11 | 0 | 0 | 0 |
| huggingface_publicai | 13 | 0 | 0 | 0 |
| huggingface_sambanova | 8 | 0 | 0 | 0 |
| huggingface_together | 33 | 0 | 0 | 0 |
| meta | 8 | 0 | 0 | 0 |
| minimax | 11 | 0 | 0 | 0 |
| mistral | 39 | 0 | 0 | 0 |
| modal | 12 | 0 | 0 | 0 |
| moonshotai | 16 | 0 | 0 | 0 |
| novita | 116 | 0 | 0 | 0 |
| openai | 114 | 81 | 306 | 27 |
| openai-decisions | 1 | 0 | 0 | 0 |
| openrouter | 809 | 0 | 0 | 0 |
| ovhcloud | 28 | 0 | 0 | 0 |
| perplexity | 27 | 1 | 2 | 2 |
| quicksilverpro | 86 | 0 | 0 | 0 |
| together | 101 | 0 | 0 | 0 |
| typesafe | 2 | 0 | 0 | 0 |
| voyageai | 24 | 0 | 0 | 0 |
| x-ai | 19 | 0 | 0 | 0 |
| zai | 19 | 0 | 0 | 0 |
| zhipuai | 16 | 0 | 0 | 0 |

## Differences > 1%

| Provider | Model | Field | Snapshot | LiteLLM | Diff % |
|---|---|---|---:|---:|---:|
| deepseek | deepseek-chat | cache_read | 0.035 | 0.028 | 20 |
| deepseek | deepseek-chat | input | 0.135 | 0.28 | 51.79 |
| deepseek | deepseek-chat | output | 0.55 | 0.42 | 23.64 |
| deepseek | deepseek-flash | cache_read | 0.003 | 0.006 | 50 |
| deepseek | deepseek-flash | input | 0.15 | 0.3 | 50 |
| deepseek | deepseek-flash | output | 0.6 | 1.2 | 50 |
| deepseek | deepseek-reasoner | cache_read | 0.035 | 0.028 | 20 |
| deepseek | deepseek-reasoner | input | 0.135 | 0.28 | 51.79 |
| deepseek | deepseek-reasoner | output | 0.55 | 0.42 | 23.64 |
| deepseek | deepseek-v4-flash | cache_read | 0.0028 | 0.006 | 53.33 |
| deepseek | deepseek-v4-flash | input | 0.14 | 0.3 | 53.33 |
| deepseek | deepseek-v4-flash | output | 0.28 | 1.2 | 76.67 |
| deepseek | deepseek-v4-pro | cache_read | 0.003625 | 0.044 | 91.76 |
| deepseek | deepseek-v4-pro | input | 0.435 | 1.32 | 67.05 |
| deepseek | deepseek-v4-pro | output | 0.87 | 3.96 | 78.03 |
| openai | gpt-4o-mini-tts | output | 12 | 10 | 16.67 |
| openai | gpt-5.6-luna | cache_read | 0.1 | 0.02 | 80 |
| openai | gpt-5.6-luna | cache_write.default | 1.25 | 0.25 | 80 |
| openai | gpt-5.6-luna | input | 1 | 0.2 | 80 |
| openai | gpt-5.6-luna | long_context.cache_read | 0.2 | 0.04 | 80 |
| openai | gpt-5.6-luna | long_context.cache_write.default | 2.5 | 0.5 | 80 |
| openai | gpt-5.6-luna | long_context.input | 2 | 0.4 | 80 |
| openai | gpt-5.6-luna | long_context.output | 9 | 1.8 | 80 |
| openai | gpt-5.6-luna | output | 6 | 1.2 | 80 |
| openai | gpt-5.6-terra | cache_read | 0.25 | 0.2 | 20 |
| openai | gpt-5.6-terra | cache_write.default | 3.125 | 2.5 | 20 |
| openai | gpt-5.6-terra | input | 2.5 | 2 | 20 |
| openai | gpt-5.6-terra | long_context.cache_read | 0.5 | 0.4 | 20 |
| openai | gpt-5.6-terra | long_context.cache_write.default | 6.25 | 5 | 20 |
| openai | gpt-5.6-terra | long_context.input | 5 | 4 | 20 |
| openai | gpt-5.6-terra | long_context.output | 22.5 | 18 | 20 |
| openai | gpt-5.6-terra | output | 15 | 12 | 20 |
| openai | gpt-6-rosalind | cache_read | 1.5 | 1 | 33.33 |
| openai | gpt-6-rosalind | cache_write.default | 18.75 | 12.5 | 33.33 |
| openai | gpt-6-rosalind | input | 15 | 10 | 33.33 |
| openai | gpt-6-rosalind | long_context.cache_read | 3 | 2 | 33.33 |
| openai | gpt-6-rosalind | long_context.cache_write.default | 37.5 | 25 | 33.33 |
| openai | gpt-6-rosalind | long_context.input | 30 | 20 | 33.33 |
| openai | gpt-6-rosalind | long_context.output | 112.5 | 75 | 33.33 |
| openai | gpt-6-rosalind | output | 75 | 50 | 33.33 |
| openai | o3 | input | 10 | 2 | 80 |
| openai | o3 | output | 40 | 8 | 80 |
| perplexity | perplexity/sonar | input | 0.25 | 1 | 75 |
| perplexity | perplexity/sonar | output | 2.5 | 1 | 60 |
