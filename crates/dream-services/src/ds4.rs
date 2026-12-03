use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, Result};
use ksni::blocking::TrayMethods;
use ksni::{Category, Icon, MenuItem, ToolTip, Tray};
use serde::{Deserialize, Serialize};

use dream_core::paths::Paths;

const LOW_BATTERY: u8 = 20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BatteryStatus {
    #[default]
    Unknown,
    Charging,
    Discharging,
    Full,
}

impl BatteryStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::Charging => "Charging",
            Self::Discharging => "Discharging",
            Self::Full => "Fully charged",
        }
    }

    pub fn from_ups(self) -> Self {
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BatteryState {
    pub present: bool,
    pub percentage: Option<u8>,
    pub status: BatteryStatus,
    pub source: &'static str,
}

impl BatteryState {
    pub fn label(&self) -> String {
        match self.percentage {
            Some(pct) if self.status == BatteryStatus::Charging => format!("{pct}% charging"),
            Some(pct) if self.status == BatteryStatus::Full => format!("{pct}% full"),
            Some(pct) => format!("{pct}%"),
            None => "Searching...".to_string(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub interval: u64,
    pub diameter: u8,
    pub mac: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            interval: 12,
            diameter: 5,
            mac: "AC:FD:93:26:54:FC".to_string(),
        }
    }
}

impl Settings {
    pub fn path(paths: &Paths) -> PathBuf {
        paths.dream_config().join("ds4.toml")
    }

    pub fn load(paths: &Paths) -> Self {
        std::fs::read_to_string(Self::path(paths))
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn diameter_px(&self) -> u32 {
        let value = self.diameter.clamp(1, 10) as u32;
        48 * value / 10
    }
}

pub struct Ds4Tray {
    state: Arc<Mutex<BatteryState>>,
    settings: Settings,
}

impl Tray for Ds4Tray {
    fn id(&self) -> String {
        "io.github.kvaynwahey.Ds4BatteryTray".to_string()
    }

    fn category(&self) -> Category {
        Category::Hardware
    }

    fn title(&self) -> String {
        let state = self.state.lock().unwrap();
        if state.present {
            format!("DualShock 4 Battery: {}", state.status.label())
        } else {
            "DualShock 4 Battery: searching".to_string()
        }
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        let state = self.state.lock().unwrap();
        let size = match self.settings.diameter {
            10 => 48,
            d => 48 * d as u32 / 10,
        };
        vec![render_icon(size, &state)]
    }

    fn tool_tip(&self) -> ToolTip {
        let state = self.state.lock().unwrap();
        ToolTip {
            icon_name: "input-gaming-symbolic".to_string(),
            icon_pixmap: Vec::new(),
            title: "DualShock 4".to_string(),
            description: if state.present {
                format!("{} ({})", state.label(), state.status.label())
            } else {
                "No controller found".to_string()
            },
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let state = self.state.lock().unwrap();
        let connected = state.present;
        let label = state.label();
        let status = state.status.label();
        vec![
            MenuItem::Standard(ksni::menu::StandardItem {
                label: format!("Controller: {label}"),
                enabled: false,
                ..Default::default()
            }),
            MenuItem::Standard(ksni::menu::StandardItem {
                label: format!("Power: {status}"),
                enabled: false,
                ..Default::default()
            }),
            MenuItem::Separator,
            MenuItem::Standard(ksni::menu::StandardItem {
                label: "Connect controller".to_string(),
                enabled: !connected,
                activate: Box::new(|this: &mut Self| {
                    bluetooth_action(&this.settings.mac, true);
                    this.refresh();
                }),
                ..Default::default()
            }),
            MenuItem::Standard(ksni::menu::StandardItem {
                label: "Disconnect controller".to_string(),
                enabled: connected,
                activate: Box::new(|this: &mut Self| {
                    bluetooth_action(&this.settings.mac, false);
                    this.refresh();
                }),
                ..Default::default()
            }),
            MenuItem::Separator,
            MenuItem::Standard(ksni::menu::StandardItem {
                label: "Show battery details".to_string(),
                activate: Box::new(|this: &mut Self| this.show_details()),
                ..Default::default()
            }),
            MenuItem::Standard(ksni::menu::StandardItem {
                label: "Refresh".to_string(),
                activate: Box::new(|this: &mut Self| this.refresh()),
                ..Default::default()
            }),
            MenuItem::Separator,
            MenuItem::Standard(ksni::menu::StandardItem {
                label: "Quit".to_string(),
                activate: Box::new(|_| {
                    let _ = std::process::Command::new("systemctl")
                        .args(["--user", "stop", "ds4-battery-tray.service"])
                        .status();
                    std::process::exit(0);
                }),
                ..Default::default()
            }),
        ]
    }
}

impl Ds4Tray {
    fn refresh(&self) {
        if let Ok(reading) = read_battery() {
            *self.state.lock().unwrap() = reading;
        }
    }

    fn show_details(&self) {
        let state = self.state.lock().unwrap();
        let body = if state.present {
            format!("{} — {}", state.label(), state.status.label())
        } else {
            "No controller found".to_string()
        };
        let _ = notify_rust::Notification::new()
            .summary("DualShock 4 Battery")
            .body(&body)
            .icon("input-gaming-symbolic")
            .show();
    }
}

pub fn run(paths: &Paths, _verbose: bool) -> Result<()> {
    let settings = Settings::load(paths);
    let state = Arc::new(Mutex::new(read_battery().unwrap_or_default()));
    let tray = Ds4Tray {
        state: state.clone(),
        settings: settings.clone(),
    };
    let handle = tray.spawn().context("starting StatusNotifierItem")?;
    tracing::info!("DS4 tray started ({}s interval)", settings.interval);
    let mut low_notified = false;

    loop {
        let reading = read_battery().unwrap_or_default();
        if let Some(pct) = reading.percentage {
            let low = pct <= LOW_BATTERY && reading.status != BatteryStatus::Charging;
            if low && !low_notified {
                let _ = notify_rust::Notification::new()
                    .summary(&format!("DualShock 4 battery low: {pct}%"))
                    .body("Connect your controller to charge.")
                    .icon("battery-caution-symbolic")
                    .show();
                low_notified = true;
            } else if !low {
                low_notified = false;
            }
        }
        *state.lock().unwrap() = reading;
        let _ = handle.update(|_| {});
        std::thread::sleep(Duration::from_secs(settings.interval.max(5)));
    }
}

fn bluetooth_action(mac: &str, connect: bool) {
    let action = if connect { "connect" } else { "disconnect" };
    let _ = std::process::Command::new("bluetoothctl")
        .args([action, mac])
        .status();
    std::thread::sleep(Duration::from_millis(1500));
}

pub fn read_battery() -> Result<BatteryState> {
    if let Ok(state) = read_sysfs() {
        if state.present {
            return Ok(state);
        }
    }
    read_upower()
}

pub fn read_sysfs() -> Result<BatteryState> {
    let root = std::path::Path::new("/sys/class/power_supply");
    let entries = std::fs::read_dir(root)?;
    for entry in entries.flatten() {
        let node = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let model = std::fs::read_to_string(node.join("model_name"))
            .unwrap_or_default()
            .trim()
            .to_string();
        if !looks_like_controller(&name, &model) {
            continue;
        }
        let Some(capacity) = read_number(&node.join("capacity")) else {
            continue;
        };
        let status = std::fs::read_to_string(node.join("status"))
            .unwrap_or_default()
            .trim()
            .to_string();
        return Ok(BatteryState {
            present: true,
            percentage: Some(capacity.min(100) as u8),
            status: parse_status(&status),
            source: "sysfs",
        });
    }
    Ok(BatteryState::default())
}

pub fn read_upower() -> Result<BatteryState> {
    let output = std::process::Command::new("upower").arg("-d").output()?;
    if !output.status.success() {
        return Ok(BatteryState::default());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Ok(parse_upower(&text).unwrap_or_default())
}

pub fn parse_upower(text: &str) -> Option<BatteryState> {
    let mut controller = false;
    let mut percentage = None;
    let mut status = BatteryStatus::Unknown;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with("native-path:") || line.starts_with("model:") {
            controller = looks_like_controller(line, line);
        }
        if !controller {
            continue;
        }
        if let Some(value) = line.strip_prefix("percentage:") {
            if let Ok(value) = value.trim().trim_end_matches('%').parse::<f64>() {
                percentage = Some(value.round().clamp(0.0, 100.0) as u8);
            }
        }
        if let Some(value) = line.strip_prefix("state:") {
            status = parse_status(value.trim());
        }
        if percentage.is_some() && line.is_empty() {
            break;
        }
    }
    percentage.map(|percentage| BatteryState {
        present: true,
        percentage: Some(percentage),
        status,
        source: "upower",
    })
}

pub fn looks_like_controller(native_path: &str, model: &str) -> bool {
    let value = format!("{native_path} {model}").to_lowercase();
    value.contains("sony_controller_battery")
        || value.contains("ps-controller-battery")
        || value.contains("ps5_controller_battery")
        || value.contains("dualshock")
        || value.contains("dualsense")
        || value.contains("wireless controller")
}

fn parse_status(value: &str) -> BatteryStatus {
    match value.trim().to_lowercase().as_str() {
        "charging" => BatteryStatus::Charging,
        "discharging" => BatteryStatus::Discharging,
        "full" | "fully-charged" | "not charging" => BatteryStatus::Full,
        _ => BatteryStatus::Unknown,
    }
}

fn read_number(path: &std::path::Path) -> Option<u32> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// Draw a tiny monochrome battery. ARGB32, network byte order.
pub fn render_icon(size: u32, state: &BatteryState) -> Icon {
    let size = size.max(8);
    let mut data = vec![0u8; (size * size * 4) as usize];
    let border = [255, 190, 190, 190];
    let fill = [255, 235, 235, 235];
    let empty = [255, 90, 90, 90];

    let left = (size as f32 * 0.12) as u32;
    let right = (size as f32 * 0.82) as u32;
    let top = (size as f32 * 0.30) as u32;
    let bottom = (size as f32 * 0.70) as u32;
    let nub_left = right;
    let nub_right = (size as f32 * 0.92) as u32;
    let nub_top = (size as f32 * 0.42) as u32;
    let nub_bottom = (size as f32 * 0.58) as u32;

    let mut put = |x: u32, y: u32, color: [u8; 4]| {
        if x < size && y < size {
            let index = ((y * size + x) * 4) as usize;
            data[index..index + 4].copy_from_slice(&color);
        }
    };

    for x in left..=right {
        put(x, top, border);
        put(x, bottom, border);
    }
    for y in top..=bottom {
        put(left, y, border);
        put(right, y, border);
    }
    for x in nub_left..=nub_right {
        put(x, nub_top, border);
        put(x, nub_bottom, border);
    }
    for y in nub_top..=nub_bottom {
        put(nub_right, y, border);
    }

    let pct = state.percentage.unwrap_or(0) as f32 / 100.0;
    let inner_left = left + 1;
    let inner_right = left + (((right - left) as f32 - 1.0) * pct) as u32;
    let color = if pct <= LOW_BATTERY as f32 / 100.0 {
        empty
    } else {
        fill
    };
    if pct > 0.0 {
        for x in inner_left..=inner_right.min(right.saturating_sub(1)) {
            for y in (top + 1)..bottom {
                put(x, y, color);
            }
        }
    }

    Icon {
        width: size as i32,
        height: size as i32,
        data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sysfs_status_parsing() {
        assert_eq!(parse_status("Charging"), BatteryStatus::Charging);
        assert_eq!(parse_status("discharging"), BatteryStatus::Discharging);
        assert_eq!(parse_status("Full"), BatteryStatus::Full);
        assert_eq!(parse_status("weird"), BatteryStatus::Unknown);
    }

    #[test]
    fn controller_detection_is_case_insensitive() {
        assert!(looks_like_controller(
            "sony_controller_battery_acfd9326",
            ""
        ));
        assert!(looks_like_controller("", "Wireless Controller"));
        assert!(!looks_like_controller("hidpp_battery_0", "Logitech Mouse"));
    }

    #[test]
    fn upower_fixture_parses() {
        let text = r#"
Device: /org/freedesktop/UPower/devices/headset_dev_1
  native-path:          /org/bluez/hci0/dev_AC_FD_93_26_54_FC
  model:                Wireless Controller
  percentage:           67%
  state:                discharging
"#;
        let state = parse_upower(text).unwrap();
        assert_eq!(state.percentage, Some(67));
        assert_eq!(state.status, BatteryStatus::Discharging);
        assert_eq!(state.source, "upower");
    }

    #[test]
    fn icon_has_expected_size_and_argb_data() {
        let icon = render_icon(
            24,
            &BatteryState {
                present: true,
                percentage: Some(50),
                status: BatteryStatus::Discharging,
                source: "test",
            },
        );
        assert_eq!(icon.width, 24);
        assert_eq!(icon.height, 24);
        assert_eq!(icon.data.len(), 24 * 24 * 4);
    }

    #[test]
    fn settings_diameter_maps_to_dock_pixels() {
        let mut settings = Settings::default();
        settings.diameter = 5;
        assert_eq!(settings.diameter_px(), 24);
        settings.diameter = 10;
        assert_eq!(settings.diameter_px(), 48);
        settings.diameter = 0;
        assert_eq!(settings.diameter_px(), 4);
    }
}
