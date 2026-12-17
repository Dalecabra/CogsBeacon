// SPDX-License-Identifier: Apache-2.0
//! Normalized data model (docs/SPEC.md sections 3 and 4). Nothing downstream sees provider shapes or text.

use rust_decimal::Decimal;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Ok,
    Error,
    Timeout,
    RateLimited,
    Unknown,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Error => "error",
            Status::Timeout => "timeout",
            Status::RateLimited => "rate_limited",
            Status::Unknown => "unknown",
        }
    }

    pub fn is_failure(self) -> bool {
        matches!(self, Status::Error | Status::Timeout | Status::RateLimited)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Evidence {
    Measured,
    Estimated,
    NotAvailable,
}

impl Evidence {
    pub fn as_str(self) -> &'static str {
        match self {
            Evidence::Measured => "MEASURED",
            Evidence::Estimated => "ESTIMATED",
            Evidence::NotAvailable => "NOT_AVAILABLE",
        }
    }

    /// Weakest label wins when values are combined.
    pub fn rank(self) -> u8 {
        match self {
            Evidence::Measured => 0,
            Evidence::Estimated => 1,
            Evidence::NotAvailable => 2,
        }
    }

    pub fn from_label(s: &str) -> Evidence {
        match s {
            "MEASURED" => Evidence::Measured,
            "ESTIMATED" => Evidence::Estimated,
            _ => Evidence::NotAvailable,
        }
    }
}

/// One model call, or (aggregate = true) one billing bucket.
#[derive(Clone, Debug)]
pub struct Record {
    /// Microseconds since the Unix epoch, UTC.
    pub ts: i64,
    pub provider: String,
    pub model: String,
    pub uncached_input_tokens: u64,
    pub cache_read_tokens: u64,
    /// Sorted (ttl, tokens), zero entries dropped.
    pub cache_write_tokens: Vec<(String, u64)>,
    /// Includes reasoning tokens.
    pub output_tokens: u64,
    /// Informational only; already inside output_tokens.
    pub reasoning_tokens: u64,
    pub service_tier: String,
    pub status: Status,
    pub request_count: u64,
    pub aggregate: bool,
    pub trace_id: Option<String>,
    pub span_id: Option<String>,
    pub attempt: Option<u64>,
    pub idempotency_key: Option<String>,
    pub input_hash: Option<String>,
    pub prefix_hash: Option<String>,
    pub error_type: Option<String>,
    pub latency_ms: Option<u64>,
    pub feature_tag: Option<String>,
    pub region: Option<String>,
    pub provider_reported_cost: Option<Decimal>,
    /// Adapter name.
    pub source: String,
    /// 1-based position in the source file.
    pub line: usize,
}

impl Record {
    pub fn new(ts: i64, model: impl Into<String>) -> Self {
        Record {
            ts,
            provider: String::new(),
            model: model.into(),
            uncached_input_tokens: 0,
            cache_read_tokens: 0,
            cache_write_tokens: Vec::new(),
            output_tokens: 0,
            reasoning_tokens: 0,
            service_tier: "default".to_string(),
            status: Status::Unknown,
            request_count: 1,
            aggregate: false,
            trace_id: None,
            span_id: None,
            attempt: None,
            idempotency_key: None,
            input_hash: None,
            prefix_hash: None,
            error_type: None,
            latency_ms: None,
            feature_tag: None,
            region: None,
            provider_reported_cost: None,
            source: String::new(),
            line: 0,
        }
    }

    pub fn cache_write_total(&self) -> u64 {
        self.cache_write_tokens.iter().map(|(_, n)| *n).sum()
    }

    pub fn input_tokens_total(&self) -> u64 {
        self.uncached_input_tokens + self.cache_read_tokens + self.cache_write_total()
    }
}

#[derive(Clone, Debug)]
pub struct EvalCase {
    pub case_id: String,
    pub passed: bool,
    pub trace_id: Option<String>,
    /// Only when the eval tool itself reports a cost.
    pub cost: Option<Decimal>,
    pub source: String,
}
