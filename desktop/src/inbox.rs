use super::*;
use dbus::{
    arg::{PropMap, Variant, prop_cast},
    blocking::{Connection, Proxy},
    message::MatchRule,
};
use std::{
    collections::{HashMap, HashSet},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

const SERVICE: &str = "org.freedesktop.Notifications";
const PATH: &str = "/fr/emersion/Mako";
const MAKO: &str = "fr.emersion.Mako";
const DND: &str = "do-not-disturb";

pub(super) struct Inbox {
    bus: Connection,
    dirty: Arc<AtomicBool>,
    expanded: HashSet<u32>,
    hidden: HashSet<u32>,
    agenda: Option<Value>,
    forecast: String,
    weather_rx: Option<mpsc::Receiver<String>>,
    weather_next: Instant,
    request: Option<mpsc::Receiver<Result<Value>>>,
    next: Instant,
    history_file: PathBuf,
}

impl Inbox {
    fn new() -> Result<Self> {
        let bus = Connection::new_session()?;
        let dirty = Arc::new(AtomicBool::new(false));
        let flag = dirty.clone();
        let signal = MatchRule::new_signal("org.freedesktop.DBus.Properties", "PropertiesChanged")
            .with_path(PATH)
            .with_sender(SERVICE);
        bus.add_match(
            signal,
            move |(interface, _, _): (String, PropMap, Vec<String>), _, _| {
                if interface == MAKO {
                    flag.store(true, Ordering::Relaxed);
                }
                true
            },
        )?;
        let dir =
            PathBuf::from(env::var_os("XDG_RUNTIME_DIR").context("Missing session directory")?);
        let (owner,): (String,) = bus
            .with_proxy(
                "org.freedesktop.DBus",
                "/org/freedesktop/DBus",
                Duration::from_secs(1),
            )
            .method_call("org.freedesktop.DBus", "GetNameOwner", (SERVICE,))?;
        let history_file = dir.join(format!("arch-center-hidden-{owner}"));
        let hidden = fs::read_to_string(&history_file)
            .unwrap_or_default()
            .lines()
            .filter_map(|s| s.parse().ok())
            .collect();
        let mut data = Self {
            bus,
            dirty,
            expanded: HashSet::new(),
            hidden,
            history_file,
            agenda: None,
            forecast: "Weather".into(),
            weather_rx: None,
            weather_next: Instant::now(),
            request: None,
            next: Instant::now(),
        };
        data.query();
        data.weather();
        Ok(data)
    }
    fn weather(&mut self) {
        let (tx, rx) = mpsc::channel();
        self.weather_rx = Some(rx);
        self.weather_next = Instant::now() + Duration::from_secs(300);
        std::thread::spawn(move || {
            weather::summary(|label| {
                let _ = tx.send(label);
            });
        });
    }
    fn query(&mut self) {
        let (tx, rx) = mpsc::channel();
        self.request = Some(rx);
        self.next = Instant::now() + Duration::from_secs(60);
        std::thread::spawn(move || {
            let result = run(
                "python3",
                &["-B", "-c", include_str!("../../config/settings/agenda.py")],
            )
            .and_then(|s| Ok(serde_json::from_str(&s)?));
            let _ = tx.send(result);
        });
    }
    pub(super) fn loading(&self) -> bool {
        self.request.is_some()
    }
    pub(super) fn changed(&mut self) -> bool {
        while matches!(self.bus.process(Duration::ZERO), Ok(true)) {}
        if let Some(rx) = &self.weather_rx {
            match rx.try_recv() {
                Ok(label) if label != self.forecast => {
                    self.forecast = label;
                    return true;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.weather_rx = None,
                _ => {}
            }
        } else if Instant::now() >= self.weather_next {
            self.weather();
        }
        if let Some(rx) = &self.request {
            if let Ok(data) = rx.try_recv() {
                self.agenda = Some(data.unwrap_or_else(|_| serde_json::json!({"errors":true})));
                self.request = None;
                return true;
            }
        } else if Instant::now() >= self.next {
            self.query();
        }
        self.dirty.swap(false, Ordering::Relaxed)
    }
    fn proxy(&self) -> Proxy<'_, &Connection> {
        self.bus.with_proxy(SERVICE, PATH, Duration::from_secs(1))
    }
    fn modes(&self) -> Result<Vec<String>> {
        let (v,) = self.proxy().method_call(MAKO, "ListModes", ())?;
        Ok(v)
    }
    fn notes(&self, live: bool) -> Result<Vec<PropMap>> {
        let (v,) = self.proxy().method_call(
            MAKO,
            if live {
                "ListNotifications"
            } else {
                "ListHistory"
            },
            (),
        )?;
        Ok(v)
    }
    pub(super) fn apply(&mut self, action: Action, value: f32) -> Result<()> {
        match action {
            Action::Quiet => {
                let mut modes = self.modes()?;
                modes.retain(|m| m != DND);
                if value != 0. {
                    modes.push(DND.into());
                }
                self.proxy()
                    .method_call::<(), _, _, _>(MAKO, "SetModes", (modes,))?;
            }
            Action::Notice(id, live) => match value as i32 {
                1 if live => {
                    let args = HashMap::from([("id", Variant(id))]);
                    self.proxy().method_call::<(), _, _, _>(
                        MAKO,
                        "DismissNotifications",
                        (args,),
                    )?;
                }
                1 => {
                    self.hidden.insert(id);
                    self.save()?;
                }
                2 if live => self.proxy().method_call::<(), _, _, _>(
                    MAKO,
                    "InvokeAction",
                    (id, "default"),
                )?,
                _ => {
                    if !self.expanded.remove(&id) {
                        self.expanded.insert(id);
                    }
                }
            },
            Action::ClearHistory => {
                for note in self.notes(false)? {
                    self.hidden.insert(id(&note)?);
                }
                self.save()?;
            }
            _ => unreachable!(),
        }
        Ok(())
    }
    fn save(&self) -> Result<()> {
        fs::write(
            &self.history_file,
            self.hidden
                .iter()
                .map(|id| format!("{id}\n"))
                .collect::<String>(),
        )?;
        Ok(())
    }
}
fn id(n: &PropMap) -> Result<u32> {
    prop_cast::<u32>(n, "id")
        .copied()
        .context("Missing notification ID")
}
fn field<'a>(n: &'a PropMap, k: &str) -> &'a str {
    n.get(k).and_then(|v| v.0.as_str()).unwrap_or_default()
}
fn plain(body: &str) -> String {
    let mut text = String::new();
    let mut rest = body;
    while let Some((before, tag)) = rest.split_once('<') {
        text.push_str(before);
        if let Some((name, after)) = tag.split_once('>') {
            if matches!(
                name.trim_start_matches('/').split_whitespace().next(),
                Some("b" | "i" | "u" | "a" | "img")
            ) {
                rest = after;
                continue;
            }
        }
        text.push('<');
        rest = tag;
    }
    text.push_str(rest);
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}
impl Desktop {
    pub(super) fn notifications(&mut self) -> Result<()> {
        if self.inbox.is_none() {
            self.inbox = Some(Inbox::new()?);
        }
        let inbox = self.inbox.as_mut().unwrap();
        let quiet = inbox.modes()?.iter().any(|s| s == DND);
        let live = inbox.notes(true)?;
        let past = inbox.notes(false)?;
        inbox
            .hidden
            .retain(|i| past.iter().any(|n| id(n).ok() == Some(*i)));
        let agenda = inbox.agenda.clone();
        let forecast = inbox.forecast.clone();
        self.add(
            "Do Not Disturb",
            chrono::Local::now().format("%A, %B %-d").to_string(),
            Kind::Toggle(quiet),
            Action::Quiet,
        );
        self.link("Open Calendar", &["arch-calendar"]);
        self.link("Online Accounts", &["gnome-online-accounts-gtk"]);
        self.add(
            forecast,
            "",
            Kind::Action,
            Action::Launch(vec!["arch-weather".into()]),
        );
        self.group("Up next");
        if let Some(data) = agenda {
            if data["errors"] == true {
                self.info("Some calendars are unavailable", "");
            }
            if let Some(events) = data["events"].as_array() {
                if events.is_empty() && data["errors"] != true {
                    self.info("Nothing scheduled today or tomorrow", "");
                }
                for e in events {
                    self.add(
                        e[1].as_str().unwrap_or("Busy"),
                        e[0].as_str().unwrap_or_default(),
                        Kind::Info(String::new()),
                        Action::Launch(vec![
                            "arch-calendar".into(),
                            e[2].as_str().unwrap_or_default().into(),
                        ]),
                    );
                }
            }
            if data["google"] != true {
                self.link("Connect Google Calendar", &["gnome-online-accounts-gtk"]);
            }
        } else {
            self.info("Checking calendars…", "");
        }
        let mut any = false;
        for (active, notes) in [(true, live), (false, past)] {
            let mut first = true;
            for n in notes {
                let num = id(&n)?;
                let inbox = self.inbox.as_ref().unwrap();
                if !active && inbox.hidden.contains(&num) {
                    continue;
                }
                let expanded = inbox.expanded.contains(&num);
                if first {
                    self.group(if active { "Now" } else { "Earlier" });
                    if !active {
                        self.add(
                            "Clear history",
                            "Hide earlier messages in this panel",
                            Kind::Action,
                            Action::ClearHistory,
                        );
                    }
                    first = false;
                }
                any = true;
                let app = field(&n, "app-name");
                let name = if app.is_empty() { "Notification" } else { app };
                let actionable = active
                    && n.get("actions")
                        .and_then(|a| a.0.as_iter())
                        .is_some_and(|a| a.step_by(2).any(|key| key.as_str() == Some("default")));
                self.add(
                    format!("{name}\n{}", field(&n, "summary")),
                    plain(field(&n, "body")),
                    Kind::Notice {
                        live: active,
                        actionable,
                        expanded,
                    },
                    Action::Notice(num, active),
                );
            }
        }
        if !any {
            self.info("No notifications", "");
        }
        Ok(())
    }
}
