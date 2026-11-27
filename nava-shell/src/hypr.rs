//! Minimal Hyprland IPC: request socket (.socket.sock) and event socket (.socket2.sock).

use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::Duration;

use crate::Msg;

fn sock(name: &str) -> Option<PathBuf> {
    let sig = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
    let rt = std::env::var("XDG_RUNTIME_DIR").ok()?;
    Some(PathBuf::from(rt).join("hypr").join(sig).join(name))
}

pub fn request(cmd: &str) -> Option<String> {
    let mut s = UnixStream::connect(sock(".socket.sock")?).ok()?;
    s.set_read_timeout(Some(Duration::from_millis(500))).ok();
    s.write_all(cmd.as_bytes()).ok()?;
    let mut out = String::new();
    s.read_to_string(&mut out).ok()?;
    Some(out)
}

pub fn json(cmd: &str) -> Value {
    request(&format!("j/{cmd}"))
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Value::Null)
}

/// Hyprland 0.55+ dispatchers are Lua expressions, e.g. `hl.dsp.focus({ workspace = 2 })`.
pub fn dispatch(lua: &str) {
    let _ = request(&format!("dispatch {lua}"));
}

pub fn focus_workspace(id: i64) {
    dispatch(&format!("hl.dsp.focus({{ workspace = {id} }})"));
}

pub fn focus_window(address: &str) {
    dispatch(&format!("hl.dsp.focus({{ window = \"address:{address}\" }})"));
}

pub fn exit_session() {
    dispatch("hl.dsp.exit()");
}

#[derive(Clone, Debug)]
pub struct Client {
    pub address: String,
    pub class: String,
    pub title: String,
    pub workspace: i64,
}

pub fn clients() -> Vec<Client> {
    json("clients")
        .as_array()
        .map(|a| {
            a.iter()
                .map(|c| Client {
                    address: c["address"].as_str().unwrap_or("").into(),
                    class: c["class"].as_str().unwrap_or("").into(),
                    title: c["title"].as_str().unwrap_or("").into(),
                    workspace: c["workspace"]["id"].as_i64().unwrap_or(0),
                })
                .filter(|c| !c.class.is_empty() && c.workspace > 0)
                .collect()
        })
        .unwrap_or_default()
}

pub fn active_workspace() -> i64 {
    json("activeworkspace")["id"].as_i64().unwrap_or(1)
}

pub fn active_window() -> Option<Client> {
    let v = json("activewindow");
    let class = v["class"].as_str()?.to_string();
    if class.is_empty() {
        return None;
    }
    Some(Client {
        address: v["address"].as_str().unwrap_or("").into(),
        title: v["title"].as_str().unwrap_or("").into(),
        workspace: v["workspace"]["id"].as_i64().unwrap_or(0),
        class,
    })
}

/// Forward relevant compositor events to the UI thread; reconnects forever.
pub fn spawn_event_thread(tx: Sender<Msg>) {
    std::thread::spawn(move || loop {
        if let Some(stream) = sock(".socket2.sock").and_then(|p| UnixStream::connect(p).ok()) {
            for line in BufReader::new(stream).lines() {
                let Ok(line) = line else { break };
                let ev = line.split(">>").next().unwrap_or("");
                if matches!(
                    ev,
                    "workspace" | "workspacev2" | "activewindow" | "activewindowv2" | "openwindow"
                        | "closewindow" | "movewindow" | "movewindowv2" | "windowtitle"
                        | "windowtitlev2" | "createworkspace" | "destroyworkspace"
                ) && tx.send(Msg::Hypr).is_err()
                {
                    return;
                }
            }
        }
        std::thread::sleep(Duration::from_secs(2));
    });
}
