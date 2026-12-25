use super::*;
use std::{collections::BTreeMap, thread};

const BATTERY: &str = "/sys/class/power_supply/macsmc-battery";
const PREFS: [(&str, f32, f32, f32); 11] = [
    ("gaps_in", 6., 0., 50.),
    ("gaps_out", 12., 0., 50.),
    ("rounding", 14., 0., 50.),
    ("animations", 1., 0., 1.),
    ("repeat_delay", 250., 100., 1000.),
    ("repeat_rate", 40., 1., 100.),
    ("caps_ctrl", 1., 0., 1.),
    ("natural_scroll", 1., 0., 1.),
    ("tap_to_click", 1., 0., 1.),
    ("scroll_factor", 0.6, 0.1, 3.),
    ("scale", 2., 1., 2.),
];
fn config() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".config"))
        .join("hypr/preferences.conf")
}
fn prefs() -> Result<BTreeMap<&'static str, f32>> {
    let mut map = BTreeMap::new();
    let path = config();
    let data = if path.try_exists()? {
        read(path)?
    } else {
        String::new()
    };
    for (key, default, min, max) in PREFS {
        let value = data
            .lines()
            .filter_map(|l| l.split_once('='))
            .filter(|(k, _)| *k == key)
            .filter_map(|(_, v)| v.parse::<f32>().ok())
            .filter(|&v| v >= min && v <= max && (key == "scroll_factor" || v.fract() == 0.))
            .next_back()
            .unwrap_or(default);
        map.insert(key, value);
    }
    Ok(map)
}
fn store(path: &Path, data: &[u8]) -> Result<()> {
    if data.is_empty() {
        if path.try_exists()? {
            fs::remove_file(path)?;
        }
        return Ok(());
    }
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("tmp.{}", std::process::id()));
    fs::write(&tmp, data)?;
    fs::rename(tmp, path)?;
    Ok(())
}
fn reload(scale: Option<f32>) -> Result<()> {
    let result = run("hyprctl", &["reload"])?;
    ensure!(result == "ok", "{result}");
    let errors = run("hyprctl", &["configerrors"])?;
    ensure!(errors.is_empty(), "{errors}");
    if let Some(scale) = scale {
        let until = Instant::now() + Duration::from_secs(1);
        loop {
            if hypr("monitors")?
                .as_array()
                .context("No monitors")?
                .iter()
                .any(|m| m["name"] == "eDP-1" && m["scale"].as_f64() == Some(scale as f64))
            {
                break;
            }
            ensure!(Instant::now() < until, "Could not apply scale {scale}");
            thread::sleep(Duration::from_millis(50));
        }
    }
    Ok(())
}
fn preference(update: Option<(&str, f32)>) -> Result<()> {
    let path = config();
    let old = if path.try_exists()? {
        fs::read(&path)?
    } else {
        vec![]
    };
    let mut p = prefs()?;
    let scale = p["scale"];
    if let Some((key, v)) = update {
        *p.get_mut(key).context("Unknown preference")? = v;
    } else {
        for (key, v, _, _) in PREFS {
            p.insert(key, v);
        }
    }
    let mut data = String::new();
    for (k, default, min, max) in PREFS {
        let v = p[k];
        ensure!((min..=max).contains(&v), "Invalid {k}");
        if v != default {
            data.push_str(&format!("{k}={v}\n"));
        }
    }
    if data.as_bytes() == old {
        return Ok(());
    }
    let changed = p["scale"] != scale;
    store(&path, data.as_bytes())?;
    if let Err(e) = reload(changed.then_some(p["scale"])) {
        store(&path, &old)
            .and_then(|_| reload(changed.then_some(scale)))
            .with_context(|| format!("{e}; rollback failed"))?;
        return Err(e);
    }
    Ok(())
}
fn brightness(device: &str) -> Result<f32> {
    let s = run("brightnessctl", &["-d", device, "-m"])?;
    Ok(s.split(',')
        .nth(3)
        .context("Missing brightness")?
        .trim_end_matches('%')
        .parse()?)
}
fn terminal() -> &'static str {
    if env::split_paths(&env::var_os("PATH").unwrap_or_default()).any(|p| p.join("tern").is_file())
    {
        "tern"
    } else {
        "foot"
    }
}
fn slider(value: f32, min: f32, max: f32, step: f32, unit: &str) -> Kind {
    Kind::Slider {
        value,
        min,
        max,
        step,
        unit: unit.into(),
    }
}

impl Desktop {
    pub(super) fn settings(&mut self) -> Result<()> {
        match self.page {
            0 => self.appearance()?,
            1 => {
                for m in hypr("monitors")?.as_array().context("No monitors")? {
                    let name = m["name"].as_str().context("Missing display name")?;
                    self.group(if name == "eDP-1" {
                        "Built-in display"
                    } else {
                        name
                    });
                    self.info("Resolution", format!("{} × {}", m["width"], m["height"]));
                    self.info(
                        "Refresh rate",
                        format!("{:.2} Hz", m["refreshRate"].as_f64().unwrap_or_default()),
                    );
                    if name == "eDP-1" {
                        let device = "apple-panel-bl";
                        self.add(
                            "Brightness",
                            "",
                            slider(brightness(device)?, 2., 100., 1., "%"),
                            Action::Brightness(device),
                        );
                        self.add(
                            "Scale",
                            "",
                            Kind::Choice {
                                options: vec!["100%".into(), "200% (default)".into()],
                                selected: prefs()?["scale"] as usize - 1,
                            },
                            Action::Preference("scale"),
                        );
                    } else {
                        self.info(
                            "Scale",
                            format!("{:.0}%", m["scale"].as_f64().unwrap_or(1.) * 100.),
                        );
                    }
                }
            }
            2 => {
                let p = prefs()?;
                self.group("Layout");
                for (k, label) in [
                    ("gaps_in", "Inner gaps"),
                    ("gaps_out", "Outer gaps"),
                    ("rounding", "Corner radius"),
                ] {
                    self.add(
                        label,
                        "",
                        slider(p[k], 0., 50., 1., " px"),
                        Action::Preference(k),
                    );
                }
                self.add(
                    "Animations",
                    "",
                    Kind::Toggle(p["animations"] != 0.),
                    Action::Preference("animations"),
                );
                self.group("Hyprland preferences");
                self.add(
                    "Restore defaults",
                    "Layout, scale, keyboard and trackpad",
                    Kind::Action,
                    Action::Confirm("Reset Hyprland preferences"),
                );
            }
            3 => {
                let p = prefs()?;
                self.group("Typing");
                self.add(
                    "Caps Lock as Control",
                    "",
                    Kind::Toggle(p["caps_ctrl"] != 0.),
                    Action::Preference("caps_ctrl"),
                );
                self.add(
                    "Repeat delay",
                    "",
                    slider(p["repeat_delay"], 100., 1000., 10., " ms"),
                    Action::Preference("repeat_delay"),
                );
                self.add(
                    "Repeat rate",
                    "",
                    slider(p["repeat_rate"], 1., 100., 1., " Hz"),
                    Action::Preference("repeat_rate"),
                );
                self.add("Test key repeat here", "", Kind::Entry, Action::None);
                self.group("Lighting");
                let device = "kbd_backlight";
                self.add(
                    "Keyboard backlight",
                    "",
                    slider(brightness(device)?, 0., 100., 1., "%"),
                    Action::Brightness(device),
                );
            }
            4 => {
                let p = prefs()?;
                self.group("Point and scroll");
                for (k, label) in [
                    ("natural_scroll", "Natural scrolling"),
                    ("tap_to_click", "Tap to click"),
                ] {
                    self.add(label, "", Kind::Toggle(p[k] != 0.), Action::Preference(k));
                }
                self.add(
                    "Scroll speed",
                    "",
                    slider(p["scroll_factor"], 0.1, 3., 0.1, "×"),
                    Action::Preference("scroll_factor"),
                );
                self.group("Gestures");
                self.info("Switch workspaces", "Swipe horizontally with three fingers");
            }
            5 => {
                self.link(
                    "Edit keyboard shortcuts",
                    &["arch-preferences", "shortcuts"],
                );
                self.group("Active shortcuts · Super is Command");
                for bind in hypr("binds")?.as_array().context("No bindings")? {
                    let mask = bind["modmask"].as_u64().unwrap_or_default();
                    let description = bind["description"].as_str().unwrap_or_default();
                    if mask & 64 == 0 || description.is_empty() {
                        continue;
                    }
                    let key = match bind["key"].as_str().unwrap_or_default() {
                        "comma" => ",",
                        "space" => "Space",
                        other => other,
                    };
                    let mut combo = String::from("Super + ");
                    for (bit, name) in [(4, "Ctrl + "), (8, "Alt + "), (1, "Shift + ")] {
                        if mask & bit != 0 {
                            combo.push_str(name);
                        }
                    }
                    combo.push_str(key);
                    self.info(description, combo);
                }
            }
            6 => {
                self.group("Network");
                self.add(
                    "Wi-Fi",
                    "",
                    Kind::Toggle(run("nmcli", &["radio", "wifi"])? == "enabled"),
                    Action::Wifi,
                );
                self.link("Join a network", &[terminal(), "-e", "nmtui", "connect"]);
                self.link("Manage connections", &["nm-connection-editor"]);
                self.group("Bluetooth");
                self.add(
                    "Bluetooth",
                    "",
                    Kind::Toggle(run("bluetoothctl", &["show"])?.contains("Powered: yes")),
                    Action::Bluetooth,
                );
                self.link("Pair and manage devices", &["blueman-manager"]);
            }
            7 => {
                for (name, device) in [
                    ("Output", "@DEFAULT_AUDIO_SINK@"),
                    ("Microphone", "@DEFAULT_AUDIO_SOURCE@"),
                ] {
                    self.group(name);
                    let status = run("wpctl", &["get-volume", device])?;
                    let vol = status
                        .split_whitespace()
                        .nth(1)
                        .context("No volume")?
                        .parse::<f32>()?;
                    self.add(
                        format!("{name} level"),
                        "",
                        slider((vol * 100.).round(), 0., 100., 1., "%"),
                        Action::Volume(device),
                    );
                    self.add(
                        "Mute",
                        "",
                        Kind::Toggle(status.contains("[MUTED]")),
                        Action::Mute(device),
                    );
                }
                self.group("Devices");
                self.link("Audio mixer and routing", &["pavucontrol"]);
            }
            8 => self.battery_page()?,
            9 => {
                self.group("Home volume");
                let df = run(
                    "df",
                    &[
                        "-B1",
                        "--output=size,avail",
                        home().to_str().context("Home path")?,
                    ],
                )?;
                let mut fields = df.split_whitespace().skip(2);
                let mut gib = || -> Result<f64> {
                    Ok(fields.next().context("Disk space")?.parse::<f64>()? / 1073741824.)
                };
                let total = gib()?;
                self.info("Available", format!("{:.1} of {total:.1} GiB", gib()?));
                self.link("Disks", &["gnome-disks"]);
                self.link("Backups", &["pika-backup"]);
                self.group("Files");
                self.link("File manager preferences", &["thunar-settings"]);
                self.link("Removable media", &["thunar-volman-settings"]);
                self.add(
                    "Clear clipboard history",
                    "",
                    Kind::Action,
                    Action::Confirm("Clear clipboard history"),
                );
            }
            10 => {
                self.group("About this Mac");
                let os = read("/etc/os-release")?;
                let pretty = os
                    .lines()
                    .find_map(|l| l.strip_prefix("PRETTY_NAME="))
                    .unwrap_or("Linux")
                    .trim_matches('"');
                self.add(
                    read("/proc/device-tree/model")?.trim_end_matches('\0'),
                    pretty,
                    Kind::Info(String::new()),
                    Action::None,
                );
                let mem = read("/proc/meminfo")?
                    .split_whitespace()
                    .nth(1)
                    .context("Memory")?
                    .parse::<f64>()?
                    / 1048576.;
                self.info("Memory", format!("{mem:.1} GiB"));
                self.info("Kernel", read("/proc/sys/kernel/osrelease")?);
                self.info(
                    "Hyprland",
                    hypr("version")?["version"].as_str().unwrap_or_default(),
                );
                self.group("Applications");
                self.link("App permissions", &["arch-preferences", "permissions"]);
                self.link("Startup applications", &["arch-preferences", "startup"]);
                self.group("Software");
                self.link("Update Manager", &["arch-updates"]);
                self.link("System monitor", &[terminal(), "-e", "btop"]);
                self.link(
                    "System details",
                    &[
                        terminal(),
                        "-e",
                        "fish",
                        "-c",
                        "fastfetch; read -P 'Press Enter to close'",
                    ],
                );
            }
            _ => unreachable!(),
        }
        Ok(())
    }
    pub(super) fn change(&mut self, action: Action, v: f32) -> Result<()> {
        let on = if v == 0. { "off" } else { "on" };
        let percent = format!("{v:.0}%");
        match action {
            Action::Reset => preference(None)?,
            Action::Preference(k) => preference(Some((
                k,
                if k == "scale" {
                    v + 1.
                } else if k == "scroll_factor" {
                    (v * 10.).round() / 10.
                } else {
                    v
                },
            )))?,
            Action::Brightness(dev) => {
                run("brightnessctl", &["-d", dev, "set", &percent])?;
            }
            Action::Volume(dev) => {
                run("wpctl", &["set-volume", dev, &percent])?;
            }
            Action::Mute(dev) => {
                run("wpctl", &["set-mute", dev, if v == 0. { "0" } else { "1" }])?;
            }
            Action::Wifi => {
                run("nmcli", &["radio", "wifi", on])?;
            }
            Action::Bluetooth => {
                run("bluetoothctl", &["power", on])?;
            }
            Action::Profile(keys) => {
                run("powerprofilesctl", &["set", &keys[v as usize]])?;
            }
            Action::Wipe => {
                run("clipboard-history", &["clear"])?;
            }
            _ => unreachable!(),
        }
        Ok(())
    }
    fn battery_page(&mut self) -> Result<()> {
        let field = |k: &str| read(Path::new(BATTERY).join(k));
        let number = |k: &str| -> Result<f64> { Ok(field(k)?.parse()?) };
        self.group("Battery");
        let status = field("status")?;
        let capacity = number("capacity")?;
        self.info(&status, format!("{capacity}%"));
        self.add("", "", Kind::Level(capacity as f32 / 100.), Action::None);
        let (label, interval, power) =
            self.watts(&status, number("power_now").ok(), Instant::now());
        self.add(label, interval, Kind::Info(power), Action::None);
        self.info(
            "Maximum capacity",
            format!(
                "{:.0}%",
                number("charge_full")? * 100. / number("charge_full_design")?
            ),
        );
        self.info("Cycle count", field("cycle_count")?);
        self.group("Energy");
        self.link("Power management and background apps", &["arch-power"]);
        let keys: Vec<_> = run("powerprofilesctl", &["list"])?
            .lines()
            .filter_map(|l| l.trim_start_matches([' ', '*']).strip_suffix(':'))
            .filter(|k| k.chars().all(|c| c.is_ascii_lowercase() || c == '-'))
            .map(String::from)
            .collect();
        let selected_key = run("powerprofilesctl", &["get"])?;
        let selected = keys
            .iter()
            .position(|k| k == &selected_key)
            .context("Power profile unavailable")?;
        self.add(
            "Power profile",
            "",
            Kind::Choice {
                options: keys.iter().map(|k| title(&k.replace('-', " "))).collect(),
                selected,
            },
            Action::Profile(keys),
        );
        Ok(())
    }
    fn watts(
        &mut self,
        status: &str,
        power: Option<f64>,
        now: Instant,
    ) -> (&'static str, String, String) {
        if self.status != status || power.is_none() {
            self.battery.clear();
            self.status = status.into();
        }
        let label = match status {
            "Discharging" => "Battery draw",
            "Charging" => "Charging power",
            _ => {
                return (
                    "Battery power",
                    if matches!(status, "Full" | "Not charging") {
                        "No battery flow"
                    } else {
                        "Status unavailable"
                    }
                    .into(),
                    "—".into(),
                );
            }
        };
        let Some(uw) = power else {
            return (label, "Power reading unavailable".into(), "—".into());
        };
        self.battery.push_back((now, uw.abs() / 1e6));
        while now.duration_since(self.battery[0].0) > Duration::from_secs(60) {
            self.battery.pop_front();
        }
        let seconds = now.duration_since(self.battery[0].0).as_secs();
        let window = match seconds {
            0 => "Current reading · building 60 s average".into(),
            58.. => "60 s rolling average".into(),
            n => format!("{n} s average · building to 60 s"),
        };
        let w = self.battery.iter().map(|s| s.1).sum::<f64>() / self.battery.len() as f64;
        (label, window, format!("{w:.1} W"))
    }
}
