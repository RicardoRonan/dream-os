#![allow(clippy::collapsible_if, clippy::field_reassign_with_default)]

//! Long-running Dream OS services and their pure testable logic.

pub mod bt_xq;
pub mod dock;
pub mod ds4;
pub mod hdmi;
pub mod media;
pub mod mouse;
pub mod session;
pub mod toplevels;

pub fn status() -> Vec<(&'static str, bool)> {
    vec![
        ("mouse", std::path::Path::new("/dev/uinput").exists()),
        ("ds4", true),
        ("bt-xq", true),
        ("dock", true),
        ("session", true),
    ]
}
