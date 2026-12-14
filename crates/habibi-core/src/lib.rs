//! Habibi's platform-independent core.
//!
//! Network use is limited to two places:
//! - the model downloader in [`models`], which fetches model files from a
//!   fixed list of hosts;
//! - optional cloud notes in [`notes::cloud`], off by default, which send a
//!   transcript only to a service the user set up with their own key, and only
//!   after the user has seen exactly what will be sent and approved it.

pub mod audio;
pub mod catalogue;
pub mod consent;
pub mod engine;
pub mod import;
pub mod languages;
pub mod meeting;
pub mod memory;
pub mod models;
pub mod notes;
pub mod pipeline;
pub mod secrets;
pub mod session;
pub mod settings;
pub mod storage;
