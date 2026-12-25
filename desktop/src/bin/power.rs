use anyhow::{Context, Result, ensure};
use serde_json::Value;
use slint::{ComponentHandle, VecModel};
use std::{fs, process::Command, rc::Rc, thread, time::Duration};

slint::slint! {
    #[edition = "1.19"]
    export { Power, BackgroundWindow } from "power.slint";
    export { Skin } from "skin.slint";
}

fn command(program: &str, args: &[&str]) -> Result<String> {
    let output = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .with_context(|| format!("Cannot start {program}"))?;
    ensure!(
        output.status.success(),
        "{program}: {}{}",
        String::from_utf8_lossy(&output.stderr).trim(),
        String::from_utf8_lossy(&output.stdout).trim()
    );
    Ok(String::from_utf8(output.stdout)?.trim().to_owned())
}

fn hypr(query: &str) -> Result<Vec<Value>> {
    Ok(serde_json::from_str(&command("hyprctl", &["-j", query])?)?)
}

fn memory(pid: i32) -> Option<u64> {
    fs::read_to_string(format!("/proc/{pid}/status"))
        .ok()?
        .lines()
        .find_map(|line| {
            line.strip_prefix("VmRSS:")?
                .split_whitespace()
                .next()?
                .parse::<u64>()
                .ok()
        })
        .map(|kib| kib.div_ceil(1024))
}

fn windows(monitors: &[Value]) -> Result<Vec<BackgroundWindow>> {
    ensure!(!monitors.is_empty(), "No active displays");
    let mut rows = Vec::new();
    for client in hypr("clients")? {
        let workspace = &client["workspace"];
        if client["mapped"] != true
            || client["pinned"] == true
            || workspace["id"].is_null()
            || monitors.iter().any(|m| {
                [&m["activeWorkspace"], &m["specialWorkspace"]]
                    .iter()
                    .any(|ws| ws["id"] == workspace["id"])
            })
        {
            continue;
        }
        let Some(pid) = client["pid"].as_i64().and_then(|n| i32::try_from(n).ok()) else {
            continue;
        };
        if pid <= 1 || pid as u32 == std::process::id() {
            continue;
        }
        let Some(address) = client["address"].as_str() else {
            continue;
        };
        let class = client["class"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("Window");
        let title = client["title"].as_str().unwrap_or("");
        let name = workspace["name"].as_str().unwrap_or("?");
        let rss = memory(pid).unwrap_or_default();
        rows.push(BackgroundWindow {
            address: address.into(),
            pid,
            label: class.into(),
            detail: format!("Workspace {name}   ·   {title}").into(),
            memory: if rss == 0 {
                "—".into()
            } else {
                format!("{rss} MiB").into()
            },
        });
    }
    rows.sort_by(|a, b| {
        a.label
            .as_str()
            .cmp(b.label.as_str())
            .then_with(|| a.detail.as_str().cmp(b.detail.as_str()))
    });
    Ok(rows)
}

enum Action {
    Read,
    Set(&'static str, bool),
    Close(String, i32),
}

impl Action {
    fn perform(self) -> Result<()> {
        match self {
            Self::Read => (),
            Self::Set(key, enabled) => {
                command("desktop-power", &[key, if enabled { "on" } else { "off" }])?;
            }
            Self::Close(address, pid) => {
                // Recheck visibility and identity inside the compositor. Never let a
                // missing selector turn into a request to close the focused window.
                let id = u64::from_str_radix(address.trim_start_matches("0x"), 16)?;
                let lua = format!(
                    "local w = hl.get_window('address:0x{id:x}'); assert(w and w.pid == {pid} and w.mapped and not w.pinned and w.workspace and not w.workspace.visible, 'Window changed'); hl.dispatch(hl.dsp.window.close({{window=w}}))"
                );
                let reply = command("hyprctl", &["eval", &lua])?;
                ensure!(reply == "ok" || reply.is_empty(), "{reply}");
                // A client can ask to save changes or ignore the request.
                thread::sleep(Duration::from_millis(180));
            }
        }
        Ok(())
    }
}

fn update(ui: &Power, action: Action) {
    if ui.get_busy() {
        return;
    }
    ui.set_busy(true);
    ui.set_pending(Default::default());
    let weak = ui.as_weak();
    thread::spawn(move || {
        let mut error = action.perform().err();
        let state = command("desktop-power", &["status"])
            .and_then(|s| Ok(serde_json::from_str::<Value>(&s)?));
        let profile = command("powerprofilesctl", &["get"]).unwrap_or_else(|_| "No profile".into());
        let displays = hypr("monitors");
        let rate = displays
            .as_ref()
            .ok()
            .and_then(|screens| screens.iter().find(|m| m["name"] == "eDP-1"))
            .and_then(|m| m["refreshRate"].as_f64())
            .map(|hz| format!("  ·  {hz:.0} Hz"))
            .unwrap_or_default();
        let rows = displays.and_then(|screens| windows(&screens));
        let _ = weak.upgrade_in_event_loop(move |ui| {
            match state {
                Ok(state) => {
                    let source = state["source"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .unwrap_or("Unknown source");
                    let charge = state["capacity"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .map(|v| format!("{v}%  ·  "))
                        .unwrap_or_default();
                    ui.set_summary(format!("{charge}{source}  ·  {profile}{rate}").into());
                    ui.set_profiles(state["profiles"] == true);
                    ui.set_refresh(state["refresh"] == true);
                    ui.set_ready(true);
                }
                Err(e) => {
                    ui.set_ready(false);
                    error.get_or_insert(e);
                }
            }
            match rows {
                Ok(rows) => {
                    ui.set_page(ui.get_page().min(rows.len().saturating_sub(1) as i32 / 3));
                    ui.set_windows(Rc::new(VecModel::from(rows)).into());
                }
                Err(e) => {
                    ui.set_windows(Default::default());
                    error.get_or_insert(e);
                }
            }
            ui.set_error(error.map(|e| e.to_string()).unwrap_or_default().into());
            ui.set_busy(false);
        });
    });
}

pub fn run() -> Result<()> {
    let ui = Power::new()?;
    let _theme = crate::watch_palette(&ui, |ui, p| {
        let s = ui.global::<Skin>();
        crate::set_palette!(s, p);
    })?;
    let weak = ui.as_weak();
    ui.on_reload(move || update(&weak.unwrap(), Action::Read));
    let weak = ui.as_weak();
    ui.on_toggle(move |profile, enabled| {
        update(
            &weak.unwrap(),
            Action::Set(if profile { "profiles" } else { "refresh" }, enabled),
        )
    });
    let weak = ui.as_weak();
    ui.on_close_window(move |address, pid| {
        update(&weak.unwrap(), Action::Close(address.to_string(), pid))
    });
    update(&ui, Action::Read);
    ui.run()?;
    Ok(())
}
