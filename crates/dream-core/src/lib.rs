#![allow(
    clippy::collapsible_if,
    clippy::double_ended_iterator_last,
    clippy::if_same_then_else
)]

//! Shared foundation for the Dream OS control plane.
//!
//! The core deliberately knows nothing about a live desktop session beyond
//! paths and files. It is safe to run against a temporary home directory in
//! tests, which is how every mutating command is verified before it is allowed
//! to touch the real user configuration.

pub mod appearance;
pub mod atomic;
pub mod backup;
pub mod compat;
pub mod cursor;
pub mod desktop;
pub mod doctor;
pub mod gtk;
pub mod icons;
pub mod install;
pub mod lockscreen;
pub mod manifest;
pub mod panel;
pub mod patches;
pub mod paths;
pub mod process;
pub mod ron_merge;
pub mod services;
pub mod shortcuts;
pub mod system;
pub mod systemd;
pub mod theme;
pub mod window_controls;

pub use compat::{Compat, PackageVersion};
pub use paths::Paths;
