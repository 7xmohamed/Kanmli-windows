//! # kanmli-tip — Kanmli's TSF Text Input Processor for Windows 10/11 (64-bit & 32-bit)
//!
//! Adapted from the vendored Type3arabi TSF keyboard (`vendor/type3arabi-1.1.5/crates/t3a-tip`),
//! following its host-process safety rules: no panic across COM, no global hooks, no registry writes
//! outside TSF/COM registration, no network code, no typed text in logs.
//!
//! The typing engine, learning, default word list, dialects and writing profiles come from
//! `kanmli-core` (`core/src`), the same Rust core as the macOS app.

pub mod anchor;
pub mod ids;
pub mod keyrouter;
pub mod settings;
pub mod traymenu;

#[cfg(windows)]
pub mod win;

#[cfg(windows)]
#[allow(unused_imports)]
pub use win::*;
