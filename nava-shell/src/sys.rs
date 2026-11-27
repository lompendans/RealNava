//! System status and controls, via standard Debian tools
//! (NetworkManager, BlueZ, PipeWire/WirePlumber, brightnessctl, mako).

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Run a status command with a hard time limit. Some tools wait forever when
/// their daemon is missing (e.g. `bluetoothctl` with no adapter), and the
/// shell must never hang on them.
fn out(cmd: &str, args: &[&str]) -> Option<String> {
    let mut child = Command::new(cmd)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let deadline = Instant::now() + Duration::from_millis(1500);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut s = String::new();
                child.stdout.take()?.read_to_string(&mut s).ok()?;
                return status.success().then_some(s);
            }
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(15)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                crate::debug(&format!("{cmd} timed out"));
                return None;
            }
        }
    }
}

/// Everything the Control Center shows, gathered off the UI thread.
#[derive(Debug, Clone)]
pub struct Status {
    pub wifi: (bool, Option<String>),
    pub bluetooth: Option<bool>,
    pub focus: bool,
    pub volume: f64,
    pub brightness: Option<f64>,
    pub battery: Option<(u8, bool)>,
}

pub fn status() -> Status {
    Status {
        wifi: wifi(),
        bluetooth: has_bluetooth_adapter().then(bluetooth),
        focus: focus_mode(),
        volume: volume(),
        brightness: brightness(),
        battery: battery(),
    }
}

pub fn has_bluetooth_adapter() -> bool {
    std::fs::read_dir("/sys/class/bluetooth")
        .map(|mut d| d.next().is_some())
        .unwrap_or(false)
}

pub fn spawn(cmdline: &str) {
    let _ = gtk::glib::spawn_command_line_async(cmdline);
}

pub fn run_bg(cmd: &str, args: &[&str]) {
    let _ = Command::new(cmd).args(args).spawn();
}

pub fn battery() -> Option<(u8, bool)> {
    let rd = std::fs::read_dir("/sys/class/power_supply").ok()?;
    for e in rd.flatten() {
        let p = e.path();
        if std::fs::read_to_string(p.join("type")).ok()?.trim() == "Battery" {
            let cap = std::fs::read_to_string(p.join("capacity")).ok()?.trim().parse().ok()?;
            let charging = std::fs::read_to_string(p.join("status"))
                .map(|s| s.trim() == "Charging")
                .unwrap_or(false);
            return Some((cap, charging));
        }
    }
    None
}

/// (enabled, connected SSID)
pub fn wifi() -> (bool, Option<String>) {
    let on = out("nmcli", &["radio", "wifi"]).map(|s| s.trim() == "enabled").unwrap_or(false);
    let ssid = out("nmcli", &["-t", "-f", "ACTIVE,SSID", "dev", "wifi"]).and_then(|s| {
        s.lines()
            .find_map(|l| l.strip_prefix("yes:").map(|x| x.to_string()))
            .filter(|x| !x.is_empty())
    });
    let wired = out("nmcli", &["-t", "-f", "TYPE,STATE", "dev"])
        .map(|s| s.lines().any(|l| l.starts_with("ethernet:connected")))
        .unwrap_or(false);
    (on, ssid.or(wired.then(|| "Ethernet".to_string())))
}

pub fn set_wifi(on: bool) {
    run_bg("nmcli", &["radio", "wifi", if on { "on" } else { "off" }]);
}

pub fn bluetooth() -> bool {
    if !has_bluetooth_adapter() {
        return false;
    }
    out("bluetoothctl", &["show"]).map(|s| s.contains("Powered: yes")).unwrap_or(false)
}

pub fn set_bluetooth(on: bool) {
    run_bg("bluetoothctl", &["power", if on { "on" } else { "off" }]);
}

/// 0..=100
pub fn volume() -> f64 {
    out("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"])
        .and_then(|s| s.split_whitespace().nth(1)?.parse::<f64>().ok())
        .map(|v| (v * 100.0).round())
        .unwrap_or(60.0)
}

pub fn set_volume(v: f64) {
    run_bg("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{:.2}", v / 100.0)]);
}

pub fn brightness() -> Option<f64> {
    // brightnessctl -m: device,class,current,percent%,max
    let s = out("brightnessctl", &["-m", "-c", "backlight"])?;
    s.split(',').nth(3)?.trim_end_matches(['%', '\n']).parse().ok()
}

pub fn set_brightness(v: f64) {
    run_bg("brightnessctl", &["-q", "-c", "backlight", "set", &format!("{}%", v.round() as i64)]);
}

pub fn focus_mode() -> bool {
    out("makoctl", &["mode"]).map(|s| s.contains("do-not-disturb")).unwrap_or(false)
}

pub fn set_focus_mode(on: bool) {
    run_bg("makoctl", &["mode", if on { "-a" } else { "-r" }, "do-not-disturb"]);
}

pub fn set_dark(on: bool) {
    run_bg(
        "gsettings",
        &["set", "org.gnome.desktop.interface", "color-scheme", if on { "prefer-dark" } else { "default" }],
    );
}

pub fn set_night_light(on: bool) {
    let _ = Command::new("pkill").arg("-x").arg("wlsunset").status();
    if on {
        run_bg("wlsunset", &["-T", "4500", "-t", "3400", "-S", "00:00", "-s", "23:59"]);
    }
}

pub fn kernel() -> String {
    out("uname", &["-r"]).map(|s| s.trim().to_string()).unwrap_or_default()
}

pub fn cpu() -> String {
    std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("model name"))
                .and_then(|l| l.split(':').nth(1))
                .map(|x| x.trim().to_string())
        })
        .unwrap_or_else(|| "Unknown".into())
}

pub fn memory_gb() -> f64 {
    std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|s| s.lines().next()?.split_whitespace().nth(1)?.parse::<f64>().ok())
        .map(|kb| kb / 1024.0 / 1024.0)
        .unwrap_or(0.0)
}
