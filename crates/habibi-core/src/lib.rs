//! Habibi's platform-independent core.
//!
//! Nothing here sends data anywhere: the only network code is the model
//! downloader in [`models`], which fetches model files from a fixed list of hosts.

pub mod audio;
pub mod catalogue;
pub mod engine;
pub mod languages;
pub mod meeting;
pub mod memory;
pub mod models;
pub mod pipeline;
pub mod session;
pub mod settings;
