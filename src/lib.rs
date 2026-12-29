// SPDX-License-Identifier: Apache-2.0
//! CogsBeacon: cost per correct answer, measured waste and gross-margin impact on every pull request.
//!
//! Offline by design: no network, no clock, no randomness. See `docs/SPEC.md`.

#![recursion_limit = "256"]

pub mod adapters;
pub mod analyze;
pub mod cli;
pub mod compare;
pub mod config;
pub mod doctor;
pub mod error;
pub mod evals;
pub mod focus;
pub mod gates;
pub mod html;
mod init;
pub mod inputs;
pub mod jsonutil;
pub mod model;
pub mod pricing;
pub mod render;
pub mod share;
pub mod timeutil;
mod trend;
pub mod verify;
pub mod waste;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
