//! OpenDither for Rust. The engine implements `spec/ALGORITHMS.md` and reproduces
//! `spec/test-vectors.json` bit for bit, like the JavaScript and Python versions.
pub mod cli;
/// The engine lives in its own small crate, `opendither-core` (rust/core).
pub use opendither_core as engine;
pub mod gui;
pub mod io;
pub mod mcp;
pub mod media;
