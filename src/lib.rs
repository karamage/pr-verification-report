//! `pr-verification-report` reconciles an approved check list with the records
//! one CI run actually produced, and renders what a reviewer needs first: the
//! decision, who acts next, and every check, including the ones whose
//! results never arrived.
//!
//! The crate reads files and computes; it never runs checks, calls an AI,
//! talks to the network or posts to a pull request.

// A rejected record or an unreadable check is not an error here but a
// verdict that ends up in the report, so `Result<_, Verdict>` is the natural
// shape; its size does not matter at this scale.
#![allow(clippy::result_large_err)]

pub mod ci;
pub mod cli;
pub mod context;
pub mod evaluate;
pub mod fields;
pub mod input;
pub mod json;
pub mod model;
pub mod policy;
pub mod record;
pub mod render;
pub mod rubicon;
pub mod text;
pub mod verdict;
