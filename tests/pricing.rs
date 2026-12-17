// SPDX-License-Identifier: Apache-2.0
mod common;

use cogsbeacon::model::Record;
use cogsbeacon::pricing::load_pricebook;
use common::{book, pricing_path, tmpdir};
use rust_decimal::Decimal;
use serde_json::{Value, json};

fn d(s: &str) -> Decimal {
    s.parse().unwrap()
}

fn rec(f: impl FnOnce(&mut Record)) -> Record {
    let mut r = Record::new(1_767_225_600_000_000, "acme-large");
    r.provider = "acme".to_string();
    f(&mut r);
    r
}

fn cost(f: impl FnOnce(&mut Record)) -> Option<Decimal> {
    book().cost(&rec(f)).cost
}

#[test]
fn plain_input_output() {
    assert_eq!(
        cost(|r| {
            r.uncached_input_tokens = 100_000;
            r.output_tokens = 100_000;
        }),
        Some(d("1.8"))
    );
}

#[test]
fn cache_read_and_ttl_writes() {
    let got = cost(|r| {
        r.uncached_input_tokens = 1000;
        r.cache_read_tokens = 8000;
        r.cache_write_tokens = vec![("1h".into(), 500), ("5m".into(), 1000)];
        r.output_tokens = 300;
    });
    let expected =
        (d("1000") * d("3") + d("8000") * d("0.30") + d("1000") * d("3.75") + d("500") * d("6") + d("300") * d("15"))
            / d("1000000");
    assert_eq!(got, Some(expected));
}

#[test]
fn unknown_ttl_is_unpriced_not_guessed() {
    let res = book().cost(&rec(|r| {
        r.uncached_input_tokens = 10;
        r.cache_write_tokens = vec![("24h".into(), 100)];
    }));
    assert!(res.cost.is_none());
    assert!(res.reason.unwrap().contains("cache_write:24h"));
}

#[test]
fn missing_cache_read_rate_is_unpriced() {
    assert!(
        cost(|r| {
            r.provider = "globex".into();
            r.model = "globex-nocache".into();
            r.uncached_input_tokens = 10;
            r.cache_read_tokens = 5;
        })
        .is_none()
    );
}

#[test]
fn explicit_zero_is_a_real_price() {
    assert_eq!(
        cost(|r| {
            r.provider = "globex".into();
            r.model = "globex-free".into();
            r.uncached_input_tokens = 10_000;
            r.output_tokens = 10;
        }),
        Some(Decimal::ZERO)
    );
}

#[test]
fn long_context_band_and_cached_tokens_count_toward_threshold() {
    assert_eq!(cost(|r| r.uncached_input_tokens = 200_000), Some(d("0.6")));
    assert_eq!(
        cost(|r| r.uncached_input_tokens = 200_001),
        Some(d("200001") * d("6") / d("1000000"))
    );
    let mixed = cost(|r| {
        r.uncached_input_tokens = 1000;
        r.cache_read_tokens = 250_000;
    });
    assert_eq!(
        mixed,
        Some((d("1000") * d("6") + d("250000") * d("0.30")) / d("1000000"))
    );
}

#[test]
fn service_tiers() {
    assert_eq!(
        cost(|r| {
            r.model = "acme-small".into();
            r.service_tier = "priority".into();
            r.uncached_input_tokens = 1_000_000;
        }),
        Some(d("0.5"))
    );
    assert_eq!(
        cost(|r| {
            r.service_tier = "batch".into();
            r.uncached_input_tokens = 100_000;
        }),
        Some(d("0.15"))
    );
    let flex = book().cost(&rec(|r| {
        r.service_tier = "flex".into();
        r.uncached_input_tokens = 10;
    }));
    assert!(flex.cost.is_none() && flex.reason.unwrap().contains("flex"));
    for tier in ["standard", "auto", "", "on_demand"] {
        assert!(
            cost(|r| {
                r.service_tier = tier.into();
                r.uncached_input_tokens = 10;
            })
            .is_some(),
            "{tier}"
        );
    }
}

#[test]
fn aliases_prefixes_and_router_names() {
    assert!(
        cost(|r| {
            r.model = "acme-large-2026-01-01".into();
            r.uncached_input_tokens = 1;
        })
        .is_some()
    );
    assert!(
        cost(|r| {
            r.provider = String::new();
            r.model = "openrouter/acme-large".into();
            r.uncached_input_tokens = 1;
        })
        .is_some()
    );
    let m = |model: &str, provider: &str| {
        cost(|r| {
            r.provider = provider.into();
            r.model = model.into();
            r.uncached_input_tokens = 1_000_000;
        })
    };
    assert_eq!(m("acme-mini-2026-03-01", "acme"), Some(d("0.1")));
    assert_eq!(m("acme-mini-pro-2026", "acme"), Some(d("0.2")));
    assert_eq!(m("acme-mini-x", ""), Some(d("0.1")));
    assert_eq!(m("acme-mini-pro", "acme"), Some(d("0.2")));
}

#[test]
fn unknown_model_and_zero_tokens() {
    let res = book().cost(&rec(|r| {
        r.provider = "initech".into();
        r.model = "mystery-1".into();
        r.uncached_input_tokens = 1;
    }));
    assert_eq!(res.reason.as_deref(), Some("model not in pricing snapshot"));
    assert_eq!(
        cost(|r| {
            r.provider = "globex".into();
            r.model = "globex-nocache".into();
        }),
        Some(Decimal::ZERO)
    );
}

fn load_with(models: Value) -> Result<(), String> {
    let mut data: Value = serde_json::from_str(&std::fs::read_to_string(pricing_path()).unwrap()).unwrap();
    data["models"] = models;
    let p = tmpdir().join("p.json");
    std::fs::write(&p, data.to_string()).unwrap();
    load_pricebook(&p).map(|_| ()).map_err(|e| e.to_string())
}

#[test]
fn loader_validation() {
    assert_eq!(book().meta()["snapshot_id"], "test-fixture-0001");
    assert_eq!(book().meta()["sha256"].len(), 64);
    assert!(load_with(json!([{"provider": "x", "model": "y", "input": "-1"}])).is_err());
    assert!(load_with(json!([{"provider": "x", "model": "y", "input": "NaN"}])).is_err());
    assert!(
        load_with(
            json!([{"provider": "x", "model": "y", "input": "1"}, {"provider": "x", "model": "y", "input": "2"}])
        )
        .is_err()
    );
    let p = tmpdir().join("bad.json");
    std::fs::write(&p, r#"{"schema": "other", "snapshot": {}, "models": []}"#).unwrap();
    assert!(load_pricebook(&p).is_err());
}
