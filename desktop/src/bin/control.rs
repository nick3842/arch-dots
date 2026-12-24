use anyhow::{Context, Result, bail};
use slint::{ComponentHandle, Model, VecModel};
use std::{fs, process::Command, rc::Rc, sync::mpsc, thread, time::Duration};

slint::slint! {
    #[edition = "1.19"]
    export { ControlCenter, Device } from "control.slint";
    export { Skin } from "skin.slint";
}

#[derive(Clone, Copy)]
enum Target {
    Wifi,
    Bluetooth,
    Output,
    Mic,
    Display,
    Quiet,
}
use Target::*;
const TARGETS: [Target; 6] = [Wifi, Bluetooth, Output, Mic, Display, Quiet];
const PANEL: &str = "apple-panel-bl";
const MODE: &str = "do-not-disturb";

fn command(program: &str, args: &[&str]) -> Result<String> {
    let out = Command::new("timeout")
        .args(["5s", program])
        .args(args)
        .env("LC_ALL", "C")
        .output()?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        bail!(
            "{program}: {}",
            err.lines().next().unwrap_or("command failed")
        );
    }
    Ok(String::from_utf8(out.stdout)?.trim().to_owned())
}

impl Target {
    fn audio(self) -> &'static str {
        match self {
            Output => "@DEFAULT_AUDIO_SINK@",
            Mic => "@DEFAULT_AUDIO_SOURCE@",
            _ => unreachable!(),
        }
    }

    fn read(self) -> Result<(bool, i32)> {
        let on = match self {
            Wifi => command("nmcli", &["radio", "wifi"])? == "enabled",
            Bluetooth => {
                let status = command("bluetoothctl", &["show"])?;
                if !status.contains("Powered:") {
                    bail!("No Bluetooth controller");
                }
                status.contains("Powered: yes")
            }
            Quiet => command("makoctl", &["mode"])?
                .lines()
                .any(|line| line.trim() == MODE),
            Display => {
                let status = command("brightnessctl", &["-d", PANEL, "-m"])?;
                let level = status
                    .split(',')
                    .nth(3)
                    .context("Missing brightness")?
                    .trim_end_matches('%')
                    .parse()?;
                return Ok((true, level));
            }
            Output | Mic => {
                let status = command("wpctl", &["get-volume", self.audio()])?;
                let level = status
                    .split_whitespace()
                    .nth(1)
                    .context("Missing volume")?
                    .parse::<f32>()?;
                return Ok((!status.contains("[MUTED]"), (level * 100.).round() as i32));
            }
        };
        Ok((on, 0))
    }

    fn apply(self, change: Change) -> Result<()> {
        match change {
            Change::Switch(on) => {
                let state = if on { "on" } else { "off" };
                match self {
                    Wifi => command("nmcli", &["radio", "wifi", state])?,
                    Bluetooth => command("bluetoothctl", &["power", state])?,
                    Quiet => command("makoctl", &["mode", if on { "-a" } else { "-r" }, MODE])?,
                    Output | Mic => command(
                        "wpctl",
                        &["set-mute", self.audio(), if on { "0" } else { "1" }],
                    )?,
                    Display => unreachable!(),
                };
                if self.read()?.0 != on {
                    bail!("Device did not switch {}", state);
                }
            }
            Change::Level(level) => {
                let percent = format!("{level}%");
                match self {
                    Display => command("brightnessctl", &["-d", PANEL, "set", &percent])?,
                    Output | Mic => command("wpctl", &["set-volume", self.audio(), &percent])?,
                    _ => unreachable!(),
                };
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum Change {
    Switch(bool),
    Level(i32),
}

fn battery() -> Result<String> {
    let path = std::path::Path::new("/sys/class/power_supply/macsmc-battery");
    let status = fs::read_to_string(path.join("status"))?;
    let capacity = fs::read_to_string(path.join("capacity"))?;
    Ok(format!("{}% · {}", capacity.trim(), status.trim()))
}

// Serialize writes per device, so a slow radio never stalls the sliders.
fn worker(
    ui: slint::Weak<ControlCenter>,
    target: Target,
    index: usize,
    rx: mpsc::Receiver<Change>,
) {
    let initial = target.read();
    let Ok((mut on, mut level)) = initial else {
        let message = initial.unwrap_err().to_string();
        let _ = ui.upgrade_in_event_loop(move |ui| ui.set_error(message.into()));
        return;
    };
    let _ = ui.upgrade_in_event_loop(move |ui| {
        ui.get_devices().set_row_data(
            index,
            Device {
                on,
                level,
                ready: true,
            },
        )
    });
    let mut next = None;
    while let Some(mut change) = next.take().or_else(|| rx.recv().ok()) {
        if matches!(change, Change::Level(_)) {
            while let Ok(new) = rx.recv_timeout(Duration::from_millis(55)) {
                if matches!(new, Change::Switch(_)) {
                    next = Some(new);
                    break;
                }
                change = new;
            }
        }
        match target.apply(change) {
            Ok(()) => match change {
                Change::Switch(value) => on = value,
                Change::Level(value) => level = value,
            },
            Err(err) => {
                let _ = ui.upgrade_in_event_loop(move |ui| {
                    let devices = ui.get_devices();
                    let mut device = devices.row_data(index).unwrap();
                    match change {
                        Change::Switch(value) if device.on == value => device.on = on,
                        Change::Level(value) if device.level == value => device.level = level,
                        _ => return,
                    }
                    devices.set_row_data(index, device);
                    ui.set_error(err.to_string().into());
                });
            }
        }
    }
}

pub fn run() -> Result<()> {
    let ui = ControlCenter::new()?;
    let _theme = crate::watch_palette(&ui, |ui, p| {
        let s = ui.global::<Skin>();
        crate::set_palette!(s, p);
    })?;
    ui.set_battery(
        battery()
            .unwrap_or_else(|_| "Battery unavailable".into())
            .into(),
    );
    let devices = Rc::new(VecModel::from(vec![Device::default(); TARGETS.len()]));
    ui.set_devices(devices.clone().into());
    let mut senders = Vec::new();
    let mut workers = Vec::new();
    for (index, target) in TARGETS.into_iter().enumerate() {
        let (tx, rx) = mpsc::channel();
        senders.push(tx);
        let weak = ui.as_weak();
        workers.push(thread::spawn(move || worker(weak, target, index, rx)));
    }
    let senders = Rc::new(senders);
    let channels = Rc::downgrade(&senders);
    let weak = ui.as_weak();
    ui.on_change(move |index, value| {
        let index = index as usize;
        let mut device = devices.row_data(index).unwrap();
        let change = if value < 0 {
            device.on = !device.on;
            Change::Switch(device.on)
        } else {
            if device.level == value {
                return;
            }
            device.level = value;
            Change::Level(value)
        };
        weak.unwrap().set_error(Default::default());
        devices.set_row_data(index, device);
        let _ = channels.upgrade().unwrap()[index].send(change);
    });
    let weak = ui.as_weak();
    ui.on_settings(move |page| {
        let ui = weak.unwrap();
        match Command::new("arch-settings")
            .arg("--page")
            .arg(page.to_string())
            .spawn()
        {
            Ok(_) => {
                let _ = ui.hide();
            }
            Err(e) => ui.set_error(format!("Settings: {e}").into()),
        }
    });
    let close = || {
        let _ = slint::quit_event_loop();
    };
    ui.global::<Skin>().on_lost_activation(close);
    ui.run()?;
    drop(senders);
    for worker in workers {
        let _ = worker.join();
    }
    Ok(())
}
