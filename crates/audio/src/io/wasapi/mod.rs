//! The Windows microphone backend: raw WASAPI, because cpal cannot set the stream
//! category, and the OS echo canceller is only offered on a Communications stream.
//!
//! The decisions (format, packet decoding, what the echo-cancel answers mean) are
//! pure and compiled on every platform so their tests run on Linux. The COM code is
//! `cfg(windows)`, and all of cc-audio's `unsafe` lives in one module of it
//! (`sys.rs`, with `#![allow(unsafe_code)]` and a SAFETY comment on every block).
#![cfg_attr(not(windows), allow(dead_code))]

pub(crate) mod duck;
pub(crate) mod echo;
pub(crate) mod format;
pub(crate) mod pump;
#[cfg(windows)]
mod source;
#[cfg(windows)]
mod sys;

#[cfg(windows)]
pub(crate) use source::Wasapi;
