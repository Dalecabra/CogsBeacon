# Third-party licenses

## Data: pydantic/genai-prices (MIT)

`data/pricing.json`, `pricing.lock`, `docs/dev/PRICING_SKIPPED.md` and `docs/dev/PRICING_DIFFS.md` are derived
from the pricing data in [pydantic/genai-prices](https://github.com/pydantic/genai-prices),
file `prices/new_data/v3/data.json` at commit
`555477bbe2a59fae337d742407d5971dcbca8df7`. The upstream data is licensed under the MIT
License; this text is copied verbatim from the upstream `LICENSE` file at that commit.

Copyright (c) Pydantic Services Inc. 2025 to present

```
The MIT License (MIT)

Copyright (c) Pydantic Services Inc. 2025 to present

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```


## Rust crates

Generated 2026-12-17 with `cargo deny list --layout crate` (cargo-deny 0.21.0) from the committed
`Cargo.lock`. The workspace crate `cogsbeacon` itself is omitted. A crate listed with more than one
license offers a choice of those licenses. `cargo deny check` in `make check` enforces the allow list
in `deny.toml`.

| Crate | License(s) |
|---|---|
| `anstream` 1.0.1 | Apache-2.0, MIT |
| `anstyle` 1.0.15 | Apache-2.0, MIT |
| `anstyle-parse` 1.0.1 | Apache-2.0, MIT |
| `anstyle-query` 1.1.6 | Apache-2.0, MIT |
| `anstyle-wincon` 3.0.12 | Apache-2.0, MIT |
| `arrayvec` 0.7.9 | Apache-2.0, MIT |
| `autocfg` 1.5.2 | Apache-2.0, MIT |
| `block-buffer` 0.10.4 | Apache-2.0, MIT |
| `cfg-if` 1.0.5 | Apache-2.0, MIT |
| `clap` 4.6.10 | Apache-2.0, MIT |
| `clap_builder` 4.6.10 | Apache-2.0, MIT |
| `clap_derive` 4.6.9 | Apache-2.0, MIT |
| `clap_lex` 1.1.2 | Apache-2.0, MIT |
| `colorchoice` 1.0.6 | Apache-2.0, MIT |
| `cpufeatures` 0.2.17 | Apache-2.0, MIT |
| `crypto-common` 0.1.7 | Apache-2.0, MIT |
| `csv` 1.4.0 | MIT, Unlicense |
| `csv-core` 0.1.13 | MIT, Unlicense |
| `digest` 0.10.7 | Apache-2.0, MIT |
| `generic-array` 0.14.7 | MIT |
| `heck` 0.5.0 | Apache-2.0, MIT |
| `is_terminal_polyfill` 1.70.2 | Apache-2.0, MIT |
| `itoa` 1.0.19 | Apache-2.0, MIT |
| `libc` 0.2.191 | Apache-2.0, MIT |
| `memchr` 2.8.4 | MIT, Unlicense |
| `num-traits` 0.2.19 | Apache-2.0, MIT |
| `once_cell_polyfill` 1.70.2 | Apache-2.0, MIT |
| `proc-macro2` 1.0.107 | Apache-2.0, MIT |
| `quote` 1.0.47 | Apache-2.0, MIT |
| `rust_decimal` 1.43.0 | MIT |
| `ryu` 1.0.23 | Apache-2.0, BSL-1.0 |
| `serde` 1.0.230 | Apache-2.0, MIT |
| `serde_core` 1.0.230 | Apache-2.0, MIT |
| `serde_json` 1.0.157 | Apache-2.0, MIT |
| `serde_spanned` 1.1.3 | Apache-2.0, MIT |
| `sha2` 0.10.9 | Apache-2.0, MIT |
| `strsim` 0.11.1 | MIT |
| `syn` 3.0.10 | Apache-2.0, MIT |
| `toml` 0.9.12+spec-1.1.0 | Apache-2.0, MIT |
| `toml_datetime` 0.7.5+spec-1.1.0 | Apache-2.0, MIT |
| `toml_parser` 1.1.7+spec-1.1.0 | Apache-2.0, MIT |
| `toml_writer` 1.2.0+spec-1.1.0 | Apache-2.0, MIT |
| `typenum` 1.20.1 | Apache-2.0, MIT |
| `unicode-ident` 1.0.27 | Apache-2.0, MIT, Unicode-3.0 |
| `utf8parse` 0.2.2 | Apache-2.0, MIT |
| `version_check` 0.9.5 | Apache-2.0, MIT |
| `windows-link` 0.101.0 | Apache-2.0, MIT |
| `windows-sys` 0.101.0 | Apache-2.0, MIT |
| `winnow` 0.7.15 | MIT |
| `winnow` 1.0.5 | MIT |
| `zmij` 1.0.23 | MIT |
