//! OpenDither for Rust. The engine implements `spec/ALGORITHMS.md` and reproduces
//! `spec/test-vectors.json` bit for bit, like the JavaScript and Python versions.
pub mod cli;
pub mod engine;
pub mod gui;
pub mod io;
pub mod mcp;
pub mod media;
