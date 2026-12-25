mod inbox;
mod settings;
mod theme;
pub mod weather;

use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    collections::VecDeque,
    env, fs,
    path::{Path, PathBuf},
    process::{Child, Command},
    time::{Duration, Instant, SystemTime},
};
pub use theme::{Palette, Wallpaper, stamp as palette_stamp};

pub const PAGES: [(&str, &str); 11] = [
    (
        "Appearance",
        "theme palette colors wallpaper background fonts",
    ),
    (
        "Displays",
        "video brightness resolution scaling screen monitor",
    ),
    (
        "Windows",
        "view grid layout borders gaps rounding animations hyprland reset",
    ),
    ("Keyboard", "caps lock ctrl repeat rate delay backlight"),
    ("Trackpad", "touchpad mouse tap click scroll gestures"),
    ("Shortcuts", "hotkeys keybinds super command"),
    (
        "Connections",
        "network wireless wifi wi-fi internet bluetooth devices",
    ),
    (
        "Sound",
        "audio speakers volume microphone mute input output mixer",
    ),
    (
        "Battery",
        "power draw average watts profile energy saver charging cycles adaptive refresh background",
    ),
    (
        "Storage",
        "files thunar drives disks backups clipboard history removable media",
    ),
    (
        "System",
        "computer about software updates kernel hardware memory arch linux startup applications permissions flatpak aur",
    ),
];

#[derive(Clone)]
pub enum Kind {
    Group,
    Preview,
    Info(String),
    Action,
    Palette {
        dots: [u32; 5],
        selected: bool,
    },
    Toggle(bool),
    Slider {
        value: f32,
        min: f32,
        max: f32,
        step: f32,
        unit: String,
    },
    Choice {
        options: Vec<String>,
        selected: usize,
    },
    Entry,
    Level(f32),
    Notice {
        live: bool,
        actionable: bool,
        expanded: bool,
    },
}
#[derive(Clone)]
pub struct Row {
    pub title: String,
    pub subtitle: String,
    pub kind: Kind,
}

#[derive(Clone)]
enum Action {
    None,
    Launch(Vec<String>),
    Theme(String, bool),
    Wallpaper(String),
    Preference(&'static str),
    Brightness(&'static str),
    Volume(&'static str),
    Mute(&'static str),
    Wifi,
    Bluetooth,
    Profile(Vec<String>),
    Confirm(&'static str),
    Reset,
    Wipe,
    Cancel,
    Quiet,
    Notice(u32, bool),
    ClearHistory,
}

fn home() -> PathBuf {
    PathBuf::from(env::var_os("HOME").expect("HOME not set"))
}
fn state() -> PathBuf {
    home().join(".local/state/themes/current")
}
fn read(path: impl AsRef<Path>) -> Result<String> {
    let path = path.as_ref();
    Ok(fs::read_to_string(path)
        .with_context(|| path.display().to_string())?
        .trim()
        .to_owned())
}
fn run(cmd: &str, args: &[&str]) -> Result<String> {
    let out = Command::new(cmd)
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .with_context(|| format!("Could not launch {cmd}"))?;
    ensure!(
        out.status.success(),
        "{cmd}: {}{}",
        String::from_utf8_lossy(&out.stderr).trim(),
        String::from_utf8_lossy(&out.stdout).trim()
    );
    Ok(String::from_utf8(out.stdout)?.trim().into())
}
fn hypr(query: &str) -> Result<Value> {
    Ok(serde_json::from_str(&run("hyprctl", &["-j", query])?)?)
}
fn title(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map(|c| format!("{}{}", c.to_uppercase(), chars.as_str()))
        .unwrap_or_default()
}

pub struct Desktop {
    pub page: usize,
    pub center: bool,
    pub palette: Palette,
    pub rows: Vec<Row>,
    pub message: String,
    pub wallpaper: Option<Wallpaper>,
    pub search: String,
    actions: Vec<Action>,
    pending: Option<(Instant, Action, f32)>,
    launched: Vec<Child>,
    next_check: Instant,
    modified: Option<SystemTime>,
    battery: VecDeque<(Instant, f64)>,
    status: String,
    inbox: Option<inbox::Inbox>,
    theme_job: Option<std::sync::mpsc::Receiver<Result<()>>>,
}

impl Default for Desktop {
    fn default() -> Self {
        Self::new()
    }
}
impl Desktop {
    pub fn new() -> Self {
        let args: Vec<_> = env::args().collect();
        let page = args
            .windows(2)
            .find(|a| a[0] == "--page")
            .and_then(|a| a[1].parse().ok())
            .filter(|&i| i < PAGES.len())
            .unwrap_or(0);
        let mut d = Self {
            page,
            center: args.iter().any(|s| s == "--notifications"),
            palette: Palette::default(),
            rows: vec![],
            message: String::new(),
            wallpaper: None,
            search: String::new(),
            actions: vec![],
            pending: None,
            launched: vec![],
            next_check: Instant::now(),
            modified: None,
            battery: VecDeque::new(),
            status: String::new(),
            inbox: None,
            theme_job: None,
        };
        d.refresh();
        d
    }
    pub fn matches(&self, i: usize) -> bool {
        let (name, words) = PAGES[i];
        let name = name.to_lowercase();
        self.search
            .to_lowercase()
            .split_whitespace()
            .all(|s| name.contains(s) || words.contains(s))
    }
    fn add(
        &mut self,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        kind: Kind,
        action: Action,
    ) {
        self.rows.push(Row {
            title: title.into(),
            subtitle: subtitle.into(),
            kind,
        });
        self.actions.push(action);
    }
    fn group(&mut self, title: impl Into<String>) {
        self.add(title, "", Kind::Group, Action::None);
    }
    fn info(&mut self, title: impl Into<String>, value: impl Into<String>) {
        self.add(title, "", Kind::Info(value.into()), Action::None);
    }
    fn link(&mut self, title: &str, args: &[&str]) {
        self.add(
            title,
            "",
            Kind::Action,
            Action::Launch(args.iter().map(|s| s.to_string()).collect()),
        );
    }
    pub fn navigate(&mut self, page: usize) {
        self.flush();
        self.page = page;
        self.battery.clear();
        self.refresh();
    }
    pub fn refresh(&mut self) {
        self.flush();
        self.rows.clear();
        self.actions.clear();
        self.message.clear();
        if let Err(e) = self.load() {
            self.message = format!("{e:#}");
        }
    }
    fn load(&mut self) -> Result<()> {
        self.next_check = Instant::now() + Duration::from_secs(2);
        self.update_theme()?;
        if self.center {
            self.notifications()
        } else {
            self.settings()
        }
    }
    pub fn activate(&mut self, i: usize, value: f32) {
        let Some(action) = self.actions.get(i).cloned() else {
            return;
        };
        if let Kind::Slider {
            value: current,
            min,
            max,
            step,
            ..
        } = &mut self.rows[i].kind
        {
            let next = ((value / *step).round() * *step).clamp(*min, *max);
            *current = next;
            if self
                .pending
                .as_ref()
                .is_some_and(|(_, a, _)| !a.same_control(&action))
            {
                self.flush();
            }
            self.pending = Some((Instant::now() + Duration::from_millis(150), action, next));
            return;
        }
        self.flush();
        self.message.clear();
        if let Err(e) = self.apply(action, value) {
            self.message = format!("{e:#}");
        }
    }
    fn apply(&mut self, action: Action, value: f32) -> Result<()> {
        use Action::*;
        match action {
            None => return Ok(()),
            Launch(args) => {
                self.launched.push(
                    Command::new(&args[0])
                        .args(&args[1..])
                        .spawn()
                        .with_context(|| format!("Cannot launch {}", args[0]))?,
                );
                return Ok(());
            }
            Confirm(what) => {
                self.rows.clear();
                self.actions.clear();
                let reset = what == "Reset Hyprland preferences";
                self.group(format!("{what}?"));
                self.add("Cancel", "Keep current settings", Kind::Action, Cancel);
                self.add(
                    what,
                    if reset {
                        "Reset layout, scale, keyboard and trackpad together"
                    } else {
                        "Delete all saved clipboard entries for this session"
                    },
                    Kind::Action,
                    if reset { Reset } else { Wipe },
                );
                return Ok(());
            }
            Cancel => {}
            Theme(name, default) => return self.start_theme(name, default, false),
            Wallpaper(name) => return self.start_theme(name, false, true),
            Quiet | Notice(..) | ClearHistory => self
                .inbox
                .as_mut()
                .context("Mako is not connected")?
                .apply(action, value)?,
            other => self.change(other, value)?,
        }
        self.refresh();
        Ok(())
    }
    pub fn flush(&mut self) {
        if let Some((_, action, v)) = self.pending.take() {
            if let Err(e) = self.change(action, v) {
                self.message = format!("{e:#}");
            }
        }
    }
    pub fn delay(&self) -> Duration {
        let limit = if self.theme_job.is_some() || self.inbox.as_ref().is_some_and(|i| i.loading())
        {
            50
        } else if self.center {
            250
        } else {
            2000
        };
        let deadline = self
            .pending
            .as_ref()
            .map_or(self.next_check, |p| p.0.min(self.next_check));
        deadline
            .saturating_duration_since(Instant::now())
            .clamp(Duration::from_millis(5), Duration::from_millis(limit))
    }
    pub fn tick(&mut self) -> bool {
        let now = Instant::now();
        let mut changed = false;
        self.launched
            .retain_mut(|c| matches!(c.try_wait(), Ok(None)));
        if self.pending.as_ref().is_some_and(|p| p.0 <= now) {
            self.flush();
            changed = true;
        }
        if let Some(job) = &self.theme_job {
            if let Ok(result) = job.try_recv() {
                self.theme_job = None;
                self.refresh();
                if let Err(e) = result {
                    self.message = format!("{e:#}");
                }
                return true;
            }
        }
        if self.inbox.as_mut().is_some_and(|i| i.changed()) {
            self.refresh();
            return true;
        }
        if now >= self.next_check {
            self.next_check = now + Duration::from_secs(2);
            if self.theme_job.is_none() && theme::stamp() != self.modified {
                self.refresh();
                return true;
            }
            if self.page == 8 && !self.center {
                self.refresh();
                return true;
            }
        }
        changed
    }
}
impl Action {
    fn same_control(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Preference(a), Self::Preference(b))
            | (Self::Brightness(a), Self::Brightness(b))
            | (Self::Volume(a), Self::Volume(b)) => a == b,
            _ => false,
        }
    }
}
impl Drop for Desktop {
    fn drop(&mut self) {
        self.flush();
    }
}
