use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result};
use evdev::uinput::VirtualDevice;
use evdev::{
    AttributeSet, Device, EventType, InputEvent, KeyCode, MiscCode, RelativeAxisCode,
    SynchronizationCode,
};

#[derive(Clone, Debug)]
pub struct MouseConfig {
    pub device_name: String,
    pub inject_chords: bool,
    pub reconnect_delay: Duration,
}

impl Default for MouseConfig {
    fn default() -> Self {
        Self {
            device_name: std::env::var("DREAM_OS_MOUSE_NAME")
                .unwrap_or_else(|_| "Lenovo Gaming Mouse".to_string()),
            inject_chords: std::env::var("DREAM_OS_MOUSE_INJECT_CHORDS").as_deref() == Ok("1"),
            reconnect_delay: Duration::from_secs(3),
        }
    }
}

pub fn is_mapped_button(code: KeyCode) -> bool {
    matches!(
        code,
        KeyCode::BTN_SIDE | KeyCode::BTN_BACK | KeyCode::BTN_EXTRA | KeyCode::BTN_FORWARD
    )
}

pub fn chord_for(code: KeyCode) -> Option<(KeyCode, KeyCode)> {
    match code {
        KeyCode::BTN_SIDE | KeyCode::BTN_BACK => Some((KeyCode::KEY_LEFTALT, KeyCode::KEY_LEFT)),
        KeyCode::BTN_EXTRA | KeyCode::BTN_FORWARD => {
            Some((KeyCode::KEY_RIGHTALT, KeyCode::KEY_RIGHT))
        }
        _ => None,
    }
}

pub fn device_name_matches(configured: &str, actual: &str) -> bool {
    actual.to_lowercase().contains(&configured.to_lowercase())
}

pub fn find_device(configured: &str) -> Option<(PathBuf, String)> {
    let entries = std::fs::read_dir("/dev/input").ok()?;
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("event"))
        .map(|entry| entry.path())
        .collect();
    paths.sort();
    for path in paths {
        let sys = Path::new("/sys/class/input")
            .join(path.file_name()?)
            .join("device/name");
        let Ok(name) = std::fs::read_to_string(&sys) else {
            continue;
        };
        let name = name.trim().to_string();
        if device_name_matches(configured, &name) {
            return Some((path, name));
        }
    }
    None
}

fn make_virtual(device: &Device, inject_chords: bool) -> Result<VirtualDevice> {
    let mut keys = AttributeSet::<KeyCode>::new();
    if let Some(supported) = device.supported_keys() {
        for key in supported.iter() {
            keys.insert(key);
        }
    }
    if inject_chords {
        keys.insert(KeyCode::KEY_LEFTALT);
        keys.insert(KeyCode::KEY_LEFT);
        keys.insert(KeyCode::KEY_RIGHTALT);
        keys.insert(KeyCode::KEY_RIGHT);
    }

    let mut relative = AttributeSet::<RelativeAxisCode>::new();
    if let Some(supported) = device.supported_relative_axes() {
        for axis in supported.iter() {
            relative.insert(axis);
        }
    }

    let mut misc = AttributeSet::<MiscCode>::new();
    misc.insert(MiscCode::MSC_SCAN);

    let builder = VirtualDevice::builder()?
        .name("Dream OS Mouse (back/forward remapped)")
        .input_id(device.input_id())
        .with_keys(&keys)?
        .with_relative_axes(&relative)?
        .with_msc(&misc)?
        .with_properties(device.properties())?;
    Ok(builder.build()?)
}

pub fn run(config: MouseConfig) -> Result<()> {
    if config.inject_chords {
        tracing::info!("chord injection enabled");
    }
    loop {
        let Some((path, name)) = find_device(&config.device_name) else {
            tracing::info!("waiting for {}", config.device_name);
            std::thread::sleep(config.reconnect_delay);
            continue;
        };
        tracing::info!("relaying {} ({name})", path.display());
        match relay_device(&path, config.inject_chords) {
            Ok(()) => tracing::info!("device disconnected"),
            Err(err) => tracing::warn!("relay error: {err:#}"),
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

pub fn relay_device(path: &Path, inject_chords: bool) -> Result<()> {
    let mut device = Device::open(path).with_context(|| format!("opening {}", path.display()))?;
    let mut virtual_device = make_virtual(&device, inject_chords)?;
    device.grab()?;
    let result = relay(&mut device, &mut virtual_device, inject_chords);
    let _ = device.ungrab();
    result
}

pub fn relay(
    device: &mut Device,
    virtual_device: &mut VirtualDevice,
    inject_chords: bool,
) -> Result<()> {
    let mut pending_scan: Option<InputEvent> = None;
    let mut pending: Vec<InputEvent> = Vec::new();

    for event in device.fetch_events()? {
        if event.event_type() == EventType::SYNCHRONIZATION {
            if !pending.is_empty() {
                virtual_device.emit(&pending)?;
                pending.clear();
            }
            virtual_device.emit(&[syn_event()])?;
            continue;
        }

        if event.event_type() == EventType::MISC && event.code() == MiscCode::MSC_SCAN.0 {
            pending_scan = Some(event);
            continue;
        }

        if event.event_type() == EventType::KEY {
            let code = KeyCode(event.code());
            if inject_chords && is_mapped_button(code) {
                pending_scan = None;
                if event.value() == 1 {
                    if let Some((modifier, key)) = chord_for(code) {
                        send_chord(virtual_device, modifier, key)?;
                    }
                }
                continue;
            }
        }

        if let Some(scan) = pending_scan.take() {
            pending.push(scan);
        }
        pending.push(event);
    }
    Ok(())
}

fn syn_event() -> InputEvent {
    InputEvent::new(
        EventType::SYNCHRONIZATION.0,
        SynchronizationCode::SYN_REPORT.0,
        0,
    )
}

fn send_chord(virtual_device: &mut VirtualDevice, modifier: KeyCode, key: KeyCode) -> Result<()> {
    let syn = syn_event();
    for event in [
        InputEvent::new(EventType::KEY.0, modifier.0, 1),
        syn,
        InputEvent::new(EventType::KEY.0, key.0, 1),
        syn,
        InputEvent::new(EventType::KEY.0, key.0, 0),
        syn,
        InputEvent::new(EventType::KEY.0, modifier.0, 0),
        syn,
    ] {
        virtual_device.emit(&[event])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_expected_buttons() {
        assert_eq!(
            chord_for(KeyCode::BTN_SIDE),
            Some((KeyCode::KEY_LEFTALT, KeyCode::KEY_LEFT))
        );
        assert_eq!(
            chord_for(KeyCode::BTN_FORWARD),
            Some((KeyCode::KEY_RIGHTALT, KeyCode::KEY_RIGHT))
        );
        assert!(chord_for(KeyCode::BTN_LEFT).is_none());
    }

    #[test]
    fn name_match_is_case_insensitive() {
        assert!(device_name_matches(
            "lenovo gaming mouse",
            "Lenovo Gaming Mouse"
        ));
        assert!(!device_name_matches("logitech", "Lenovo Gaming Mouse"));
    }

    #[test]
    fn mapped_buttons_are_only_intercepted_when_injecting() {
        assert!(is_mapped_button(KeyCode::BTN_SIDE));
        assert!(!is_mapped_button(KeyCode::KEY_LEFTALT));
    }
}
