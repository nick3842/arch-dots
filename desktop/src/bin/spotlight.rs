use anyhow::{Context, Result, ensure};
use slint::{ComponentHandle, Image, ModelRc, Timer, TimerMode, VecModel};
use std::{
    cell::{OnceCell, RefCell},
    collections::{HashMap, HashSet},
    env, fs,
    io::Write,
    os::unix::{
        ffi::OsStrExt,
        fs::{DirBuilderExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    time::Duration,
};

slint::slint! {
    #[edition = "1.19"]
    export { Spotlight, Hit } from "spotlight.slint";
    export { Skin } from "skin.slint";
}

const APP: &str = "M4 4H10V10H4ZM14 4H20V10H14ZM4 14H10V20H4ZM14 14H20V20H14Z";
const FILE: &str = "M5 3H14L19 8V21H5ZM14 3V8H19M9 13H15M9 17H14";
const WINDOW: &str = "M3 4H21V20H3ZM3 9H21M7 6V7";
const BOOK: &str = "M12 6Q7 3 2 5V19Q7 17 12 20Q17 17 22 19V5Q17 3 12 6V20";
const MATH: &str = "M4 7H10M7 4V10M14 7H20M5 15L9 19M5 19L9 15M14 15H20M14 19H20";
const LIMIT: usize = 80;

enum Action {
    Launch(PathBuf, String),
    Open(PathBuf),
    Run(&'static [&'static str]),
    Focus(String),
    Copy,
}

struct Entry {
    title: String,
    detail: String,
    name: String,
    keywords: String,
    identity: String,
    executable: String,
    uses: u64,
    action: Action,
    symbol: &'static str,
    icon: String,
}

impl Entry {
    fn new(title: &str, detail: &str, symbol: &'static str, action: Action) -> Self {
        Self {
            title: title.into(),
            name: title.to_lowercase(),
            detail: detail.into(),
            keywords: String::new(),
            identity: String::new(),
            executable: String::new(),
            uses: 0,
            action,
            symbol,
            icon: String::new(),
        }
    }

    fn hit(&self, icons: &Icons) -> Hit {
        Hit {
            title: self.title.as_str().into(),
            detail: self.detail.as_str().into(),
            verb: match self.action {
                Action::Copy => "Copy",
                Action::Focus(_) => "Switch",
                Action::Run(_) => "Run",
                _ => "Open",
            }
            .into(),
            symbol: self.symbol.into(),
            icon: icons.get(&self.icon),
        }
    }

    fn activate(&self, copy: bool) -> Result<()> {
        let mut command = match &self.action {
            Action::Open(path) if copy => return copy_bytes(path.as_os_str().as_bytes()),
            _ if copy => return copy_bytes(self.title.as_bytes()),
            Action::Copy => return copy_bytes(self.title.as_bytes()),
            Action::Focus(address) => {
                let mut cmd = Command::new("hyprctl");
                cmd.arg("dispatch")
                    .arg(format!("hl.dsp.focus({{window='address:{address}'}})"));
                cmd
            }
            Action::Launch(path, _) => {
                let mut cmd = Command::new("gio");
                cmd.arg("launch").arg(path);
                cmd
            }
            Action::Open(path) => {
                let mut cmd = Command::new("gio");
                cmd.arg("open").arg(path);
                cmd
            }
            Action::Run(args) => {
                let mut cmd = Command::new(args[0]);
                cmd.args(&args[1..]);
                cmd
            }
        };
        command.spawn().context("Could not start application")?;
        if let Action::Launch(_, id) = &self.action {
            let _ = record_launch(id);
        }
        Ok(())
    }
}

fn copy_bytes(bytes: &[u8]) -> Result<()> {
    let mut copy = Command::new("wl-copy").stdin(Stdio::piped()).spawn()?;
    copy.stdin.take().unwrap().write_all(bytes)?;
    ensure!(copy.wait()?.success(), "Could not copy selection");
    Ok(())
}

type Usage = HashMap<String, u64>;

fn usage_dir() -> Option<PathBuf> {
    let state = env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".local/state")))?;
    Some(state.join("arch-spotlight"))
}

fn usage(dir: &Path) -> Usage {
    fs::read(dir.join("usage.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn record_launch(id: &str) -> Result<()> {
    let dir = usage_dir().context("No state directory")?;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)?;
    let mut counts = usage(&dir);
    let count = counts.entry(id.into()).or_default();
    *count = count.saturating_add(1);
    let tmp = dir.join(format!(".usage-{}", std::process::id()));
    let file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&tmp)?;
    serde_json::to_writer(file, &counts)?;
    fs::rename(tmp, dir.join("usage.json"))?;
    Ok(())
}

fn windows() -> Result<Vec<Entry>> {
    let out = Command::new("timeout")
        .args(["2s", "hyprctl", "-j", "clients"])
        .output()?;
    ensure!(out.status.success(), "Could not list Hyprland windows");
    let clients: Vec<serde_json::Value> = serde_json::from_slice(&out.stdout)?;
    Ok(clients
        .iter()
        .filter_map(|client| {
            if client["mapped"] == false || client["pid"] == std::process::id() {
                return None;
            }
            let address = client["address"].as_str()?;
            u64::from_str_radix(address.strip_prefix("0x")?, 16).ok()?;
            let class = client["class"].as_str().unwrap_or_default();
            let title = client["title"]
                .as_str()
                .filter(|t| !t.is_empty())
                .unwrap_or(class);
            let workspace = client["workspace"]["name"].as_str().unwrap_or("?");
            let mut entry = Entry::new(
                title,
                &format!("{class} · Workspace {workspace}"),
                WINDOW,
                Action::Focus(address.into()),
            );
            entry.keywords = entry.detail.to_lowercase();
            Some(entry)
        })
        .collect())
}

fn dictionary(word: &str) -> Result<Vec<Entry>> {
    ensure!(valid_word(word), "Enter one English word");
    let out = Command::new("curl")
        .args(["-q", "-fsS", "--max-time", "5", "--max-filesize", "524288"])
        .arg(format!(
            "https://api.dictionaryapi.dev/api/v2/entries/en/{word}"
        ))
        .output()?;
    ensure!(out.status.code() != Some(22), "No definition found");
    ensure!(out.status.success(), "Dictionary unavailable");
    let data: Vec<serde_json::Value> = serde_json::from_slice(&out.stdout)?;
    let mut entries = Vec::new();
    for item in data {
        for meaning in item["meanings"].as_array().into_iter().flatten() {
            let part = meaning["partOfSpeech"].as_str().unwrap_or_default();
            let detail = format!("{word} · {part} · dictionaryapi.dev");
            for definition in meaning["definitions"].as_array().into_iter().flatten() {
                if let Some(text) = definition["definition"].as_str() {
                    entries.push(Entry::new(text, &detail, BOOK, Action::Copy));
                    if entries.len() == LIMIT {
                        return Ok(entries);
                    }
                }
            }
        }
    }
    ensure!(!entries.is_empty(), "No definition found");
    Ok(entries)
}

fn valid_word(word: &str) -> bool {
    word.len() <= 64
        && word.bytes().any(|b| b.is_ascii_alphabetic())
        && word
            .bytes()
            .all(|b| b.is_ascii_alphabetic() || matches!(b, b'-' | b'\''))
}

pub(super) fn data_dirs(home: &Path) -> Vec<PathBuf> {
    let mut dirs = vec![
        env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".local/share")),
        home.join(".local/share/flatpak/exports/share"),
    ];
    let system = env::var_os("XDG_DATA_DIRS")
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    dirs.extend(env::split_paths(&system).filter(|path| path.is_absolute()));
    dirs.push("/var/lib/flatpak/exports/share".into());
    let mut seen = HashSet::new();
    dirs.retain(|dir| seen.insert(dir.clone()));
    dirs
}

#[derive(Default)]
struct Icons {
    roots: Vec<PathBuf>,
    cache: RefCell<HashMap<String, Image>>,
}

impl Icons {
    fn get(&self, name: &str) -> Image {
        if name.is_empty() {
            return Image::default();
        }
        let mut cache = self.cache.borrow_mut();
        if let Some(image) = cache.get(name) {
            return image.clone();
        }
        let image = find_icon(name, &self.roots);
        cache.insert(name.into(), image.clone());
        image
    }
}

pub(super) fn find_icon(name: &str, roots: &[PathBuf]) -> Image {
    if Path::new(name).is_absolute() {
        return Image::load_from_path(Path::new(name)).unwrap_or_default();
    }
    let name = name.strip_suffix(".png").unwrap_or(name);
    for root in roots {
        for size in [48, 32, 64, 128, 96, 256] {
            let path = root.join(format!("icons/hicolor/{size}x{size}/apps/{name}.png"));
            if path.is_file()
                && let Ok(image) = Image::load_from_path(&path)
            {
                return image;
            }
        }
        let path = root.join(format!("pixmaps/{name}.png"));
        if path.is_file()
            && let Ok(image) = Image::load_from_path(&path)
        {
            return image;
        }
    }
    Image::default()
}

fn application(path: PathBuf, id: &str, file: &str, desktops: &[&str]) -> Option<Entry> {
    let mut exec = "";
    let mut title = "";
    let mut icon = "";
    let mut generic = "";
    let mut keywords = "";
    let mut runnable = false;
    let mut app = false;
    let lines = file
        .lines()
        .map(str::trim)
        .skip_while(|s| *s != "[Desktop Entry]")
        .skip(1);
    for line in lines.take_while(|s| !s.starts_with('[')) {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "Name" => title = value,
            "Type" => app = value == "Application",
            "Exec" => {
                exec = value;
                runnable |= !value.is_empty();
            }
            "DBusActivatable" => runnable |= value == "true",
            "Hidden" | "NoDisplay" if value == "true" => return None,
            "OnlyShowIn" | "NotShowIn" => {
                let matches = value.split_terminator(';').any(|v| desktops.contains(&v));
                if matches != (key.trim() == "OnlyShowIn") {
                    return None;
                }
            }
            "Icon" => icon = value,
            "GenericName" => generic = value,
            "Keywords" => keywords = value,
            _ => (),
        }
    }
    if !app || !runnable || title.is_empty() {
        return None;
    }
    let executable = exec
        .split_whitespace()
        .next()
        .unwrap_or("")
        .trim_matches('"')
        .rsplit('/')
        .next()
        .unwrap_or("");
    let stem = id.strip_suffix(".desktop")?;
    let aliases = format!("{stem} {executable} {generic} {keywords}").to_lowercase();
    if stem == "org.gnome.Calendar" {
        title = "GNOME Calendar";
    }
    let mut entry = Entry::new(
        title,
        if generic.is_empty() || title == generic {
            "Application"
        } else {
            generic
        },
        APP,
        Action::Launch(path, id.into()),
    );
    entry.keywords = aliases;
    entry.identity = stem.rsplit('.').next()?.to_lowercase();
    entry.executable = executable.to_lowercase();
    entry.icon = icon.into();
    Some(entry)
}

fn catalog(roots: &[PathBuf]) -> Vec<Entry> {
    let mut entries = Vec::new();
    let actions: &[(&str, &str, &str, &[&str])] = &[
        (
            "Control Center",
            "Wi-Fi, sound and brightness",
            "M3 7H9M13 7H21M3 17H13M17 17H21M9 4H13V10H9ZM13 14H17V20H13Z",
            &["arch-control"],
        ),
        (
            "Calendar",
            "Events and agenda",
            "M4 5H20V21H4ZM4 10H20M8 3V7M16 3V7M8 14H10M14 14H16M8 17H10",
            &["arch-calendar"],
        ),
        (
            "System Settings",
            "Desktop and appearance",
            "M4 4H20V17H4ZM12 17V21M8 21H16M4 13H20",
            &["arch-settings"],
        ),
        (
            "Notification Center",
            "Recent notifications",
            "M4 18H20L18 15V10C18 1 6 1 6 10V15ZM10 21H14",
            &["arch-settings", "--notifications"],
        ),
        (
            "Lock Screen",
            "Lock this session",
            "M5 10H19V21H5ZM8 10V7C8 1 16 1 16 7V10M12 14V17",
            &["loginctl", "lock-session"],
        ),
    ];
    for &(name, detail, symbol, args) in actions {
        let mut action = Entry::new(name, detail, symbol, Action::Run(args));
        action.keywords = detail.to_lowercase();
        entries.push(action);
    }
    let start = entries.len();
    let counts = usage_dir().map(|dir| usage(&dir)).unwrap_or_default();
    let current = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let desktops: Vec<_> = current.split(':').collect();
    // Built-in actions already provide these apps. Keep the upstream editor
    // searchable under its full name without competing for "Calendar".
    let mut seen: HashSet<String> = ["Calendar", "Control", "Settings", "Spotlight"]
        .map(|app| format!("org.archdots.{app}.desktop"))
        .into_iter()
        .collect();
    for root in roots {
        let base = root.join("applications");
        let mut dirs = vec![base.clone()];
        while let Some(dir) = dirs.pop() {
            let Ok(files) = fs::read_dir(dir) else {
                continue;
            };
            for file in files.flatten() {
                let path = file.path();
                if file.file_type().is_ok_and(|kind| kind.is_dir()) {
                    dirs.push(path);
                    continue;
                }
                if !path.extension().is_some_and(|s| s == "desktop") {
                    continue;
                }
                // The first XDG directory wins, even for a Hidden override.
                let id = path
                    .strip_prefix(&base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('/', "-");
                if seen.insert(id.clone())
                    && let Ok(file) = fs::read_to_string(&path)
                    && let Some(mut app) = application(path, &id, &file, &desktops)
                {
                    app.uses = counts.get(&id).copied().unwrap_or_default();
                    entries.push(app);
                }
            }
        }
    }
    entries[start..].sort_by(|a, b| a.name.cmp(&b.name));
    entries
}

fn rank(entry: &Entry, text: &str) -> Option<(u8, bool, std::cmp::Reverse<u64>, usize)> {
    let (tier, distance) = relevance(entry, text)?;
    // A shared title prefix is weaker than the actual program name. A helper
    // may even run the primary executable with a settings flag.
    let brand = entry.name.split_whitespace().next().unwrap_or("");
    let helper = !brand.is_empty()
        && brand.starts_with(text)
        && entry
            .identity
            .strip_prefix(brand)
            .is_some_and(|suffix| suffix.starts_with(['-', '_']));
    let primary = !text.is_empty()
        && brand.starts_with(text)
        && (entry.identity == brand || entry.executable == brand && !helper);
    Some((
        tier + u8::from(helper),
        !primary,
        std::cmp::Reverse(entry.uses),
        distance,
    ))
}

fn relevance(entry: &Entry, text: &str) -> Option<(u8, usize)> {
    let name = &entry.name;
    if text.is_empty() {
        return Some((0, 0));
    }
    if name == text || entry.identity == text {
        return Some((0, 0));
    }
    if name.starts_with(text) {
        return Some((1, name.len()));
    }
    if let Some(pos) = name.find(text) {
        return Some((
            if name[..pos].ends_with(char::is_whitespace) {
                2
            } else {
                3
            },
            pos,
        ));
    }
    if let Some(pos) = entry.keywords.find(text) {
        return Some((4, pos));
    }
    let mut left = name.as_str();
    for ch in text.chars() {
        let pos = left.find(ch)?;
        left = &left[pos + ch.len_utf8()..];
    }
    Some((5, name.len() - left.len()))
}

fn files(home: &Path, query: &str) -> Result<Vec<Entry>> {
    let output = Command::new("timeout")
        .args([
            "4s",
            "fd",
            "-0",
            "-i",
            "-F",
            "--max-results",
            "80",
            "--",
            query,
        ])
        .arg(home)
        .output()?;
    ensure!(output.status.success(), "File search failed or timed out");
    Ok(output
        .stdout
        .split(|&b| b == 0)
        .filter_map(|bytes| {
            let path = Path::new(std::ffi::OsStr::from_bytes(bytes));
            let title = path.file_name()?.to_string_lossy();
            let detail = path.parent()?.to_string_lossy();
            Some(Entry::new(&title, &detail, FILE, Action::Open(path.into())))
        })
        .collect())
}

fn expression(text: &str) -> bool {
    text.len() <= 160
        && text.bytes().any(|b| b.is_ascii_digit())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " +-*/^%().,×÷".contains(c))
        && text.split(|c: char| !c.is_ascii_alphabetic()).all(|word| {
            matches!(
                word,
                "" | "pi"
                    | "e"
                    | "sqrt"
                    | "sin"
                    | "cos"
                    | "tan"
                    | "log"
                    | "ln"
                    | "abs"
                    | "round"
                    | "floor"
                    | "ceil"
            )
        })
}

fn unit(name: &str) -> Option<&str> {
    Some(match name {
        "c" | "C" | "°C" | "degC" | "celsius" => "°C",
        "f" | "F" | "°F" | "degF" | "fahrenheit" => "°F",
        "lbs" | "pounds" => "lb",
        "feet" => "ft",
        "inches" => "in",
        "miles" => "mi",
        "km" | "m" | "cm" | "mm" | "um" | "nm" | "ft" | "in" | "yd" | "mi" | "km/h" | "m/s"
        | "mph" | "kg" | "g" | "mg" | "lb" | "oz" | "t" | "L" | "l" | "ml" | "mL" | "gal"
        | "cup" | "floz" | "K" | "s" | "ms" | "min" | "h" | "day" | "days" | "week" | "weeks"
        | "B" | "kB" | "MB" | "GB" | "TB" | "KiB" | "MiB" | "GiB" | "TiB" | "bit" | "byte"
        | "J" | "kJ" | "kcal" | "Wh" | "kWh" | "Pa" | "bar" | "psi" | "rad" | "deg" => name,
        _ => return None,
    })
}

fn conversion(text: &str) -> Option<String> {
    if text.len() > 160 {
        return None;
    }
    let (left, target) = text
        .split_once(" to ")
        .or_else(|| text.rsplit_once(" in "))?;
    let pos = left.find(|c: char| !c.is_ascii_digit() && !".+-".contains(c))?;
    let value = &left[..pos];
    if !value.parse::<f64>().ok()?.is_finite() {
        return None;
    }
    let source = unit(left[pos..].trim())?;
    let target = unit(target.trim())?;
    // Qalculate's minus prefix keeps the result in the requested unit.
    Some(format!("({value} {source}) to -{target}"))
}

fn calculate(query: &str) -> Result<Vec<Entry>> {
    let mut cmd = Command::new("timeout");
    cmd.args([
        "2s",
        "qalc",
        "-defaults",
        "-t",
        "-m",
        "500",
        "-nocurrencies",
        "-nodatasets",
    ]);
    if let Some(expr) = conversion(query) {
        cmd.arg(expr);
    } else {
        ensure!(expression(query), "Try 24 * 7 or 10 km to mi");
        cmd.arg("-nounits").arg(format!("({query})"));
    }
    let output = cmd
        .stdin(Stdio::null())
        .output()
        .context("Could not start qalc")?;
    let answer = std::str::from_utf8(&output.stdout)?.trim();
    ensure!(
        output.status.success() && !answer.is_empty() && !answer.contains('\n'),
        "Could not calculate this expression"
    );
    Ok(vec![Entry::new(answer, query, MATH, Action::Copy)])
}

fn show(ui: &Spotlight, entries: Rc<Vec<Entry>>, icons: &Icons, text: &str) {
    let mut order: Vec<_> = entries
        .iter()
        .enumerate()
        .filter_map(|(i, entry)| rank(entry, text).map(|score| (score, i)))
        .collect();
    order.sort_unstable();
    order.truncate(LIMIT);
    let hits: Vec<_> = order.iter().map(|&(_, i)| entries[i].hit(icons)).collect();
    ui.set_status(if hits.is_empty() { "No matches" } else { "" }.into());
    ui.set_results(ModelRc::new(VecModel::from(hits)));
    let weak = ui.as_weak();
    ui.on_activate(move |index, copy| {
        let Some(&(_, i)) = order.get(index as usize) else {
            return;
        };
        let ui = weak.unwrap();
        match entries[i].activate(copy) {
            Ok(()) => {
                let _ = ui.hide();
            }
            Err(err) => ui.set_status(err.to_string().into()),
        }
    });
}

#[derive(Clone, Copy)]
enum Search {
    Files,
    Math,
    Windows,
    Define,
}

fn worker(
    ui: &Spotlight,
    current: Arc<AtomicUsize>,
    home: PathBuf,
) -> mpsc::Sender<(usize, Search, String)> {
    let (tx, rx) = mpsc::channel::<(usize, Search, String)>();
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        for (id, kind, query) in rx {
            if current.load(Ordering::Relaxed) != id {
                continue;
            }
            let result = match kind {
                Search::Files => files(&home, &query),
                Search::Math => calculate(&query),
                Search::Windows => windows(),
                Search::Define => dictionary(&query),
            };
            let current = current.clone();
            let _ = weak.upgrade_in_event_loop(move |ui| {
                if current.load(Ordering::Relaxed) != id {
                    return;
                }
                match result {
                    Ok(entries) => {
                        let filter = if matches!(kind, Search::Files | Search::Windows) {
                            query.to_lowercase()
                        } else {
                            String::new()
                        };
                        show(&ui, Rc::new(entries), &Icons::default(), &filter);
                    }
                    Err(err) => ui.set_status(err.to_string().into()),
                }
            });
        }
    });
    tx
}

pub fn run() -> Result<()> {
    let ui = Spotlight::new()?;
    let _theme = crate::watch_palette(&ui, |ui, p| {
        let s = ui.global::<Skin>();
        crate::set_palette!(s, p);
    })?;
    let home = PathBuf::from(env::var_os("HOME").context("Missing home directory")?);
    let icons = Icons {
        roots: data_dirs(&home),
        ..Default::default()
    };
    let apps = OnceCell::new();
    let delay = Timer::default();
    let current = Arc::new(AtomicUsize::new(0));
    let local = worker(&ui, current.clone(), home.clone());
    let remote = worker(&ui, current.clone(), home);
    let weak = ui.as_weak();
    ui.on_clipboard(move || {
        let ui = weak.unwrap();
        match Command::new("arch-clipboard").spawn() {
            Ok(_) => {
                let _ = ui.hide();
            }
            Err(err) => ui.set_status(err.to_string().into()),
        }
    });
    let weak = ui.as_weak();
    ui.on_search(move |submit| {
        delay.stop();
        let ui = weak.unwrap();
        let input = ui.get_search_text();
        let text = input.trim();
        let mode = ui.get_mode();
        let define = mode == 0 && text.starts_with("define ");
        ui.set_definitions(define);
        if submit && (!define || ui.get_status().as_str() == "Looking up…") {
            return;
        }
        let id = current.fetch_add(1, Ordering::Relaxed) + 1;
        let (kind, query, status) = if mode == 2 {
            (Search::Windows, text, "Finding windows…")
        } else if mode == 1 || text.starts_with('/') {
            (
                Search::Files,
                text.trim_start_matches('/').trim(),
                "Searching Home…",
            )
        } else if text == "define" || text.starts_with("define ") {
            let word = text["define".len()..].trim();
            ui.set_results(ModelRc::default());
            if !valid_word(word) || !submit {
                ui.set_status(
                    if valid_word(word) {
                        "Press Enter to send this word to dictionaryapi.dev"
                    } else {
                        "Type define followed by one English word"
                    }
                    .into(),
                );
                return;
            }
            (Search::Define, word, "Looking up…")
        } else if text.starts_with('=') || expression(text) || conversion(text).is_some() {
            (
                Search::Math,
                text.trim_start_matches('=').trim(),
                "Calculating…",
            )
        } else {
            let entries = apps.get_or_init(|| Rc::new(catalog(&icons.roots)));
            show(&ui, entries.clone(), &icons, &text.to_lowercase());
            return;
        };
        ui.set_results(ModelRc::default());
        if query.is_empty() && mode != 2 {
            ui.set_status(
                if matches!(kind, Search::Files) {
                    "Type a file or folder name to search Home"
                } else {
                    "Try 12 * 8 or 10 km to mi"
                }
                .into(),
            );
            return;
        }
        ui.set_status(status.into());
        let query = query.to_owned();
        if submit {
            let _ = remote.send((id, kind, query));
        } else {
            let tx = local.clone();
            delay.start(
                TimerMode::SingleShot,
                Duration::from_millis(100),
                move || {
                    let _ = tx.send((id, kind, query.clone()));
                },
            );
        }
    });
    ui.invoke_search(false);
    ui.run()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app(id: &str, name: &str, exec: &str, uses: u64) -> Entry {
        let mut e = application(
            id.into(),
            id,
            &format!("[Desktop Entry]\nType=Application\nName={name}\nExec={exec}\n"),
            &[],
        )
        .unwrap();
        e.uses = uses;
        e
    }

    #[test]
    fn primary_beats_popular_helper_unless_requested() {
        let main = app("thunar.desktop", "Thunar File Manager", "thunar %U", 0);
        let helper = app(
            "thunar-settings.desktop",
            "Thunar Preferences",
            "thunar --preferences",
            u64::MAX,
        );
        for query in ["", "t", "thu", "thunar"] {
            assert!(rank(&main, query).unwrap() < rank(&helper, query).unwrap());
        }
        assert!(rank(&helper, "preferences").is_some());
        assert!(rank(&main, "preferences").is_none());
    }

    #[test]
    fn popularity_only_breaks_comparable_matches() {
        let spotify = app(
            "com.spotify.Client.desktop",
            "Spotify",
            "/usr/bin/spotify %U",
            0,
        );
        let telegram = app(
            "org.telegram.desktop.desktop",
            "Telegram Desktop",
            "telegram-desktop",
            999,
        );
        assert!(rank(&spotify, "sp").unwrap() < rank(&telegram, "sp").unwrap());
        assert!(rank(&telegram, "").unwrap() < rank(&spotify, "").unwrap());
        let space = app("space.desktop", "Space", "space", 4);
        assert!(rank(&space, "sp").unwrap() < rank(&spotify, "sp").unwrap());
    }

    #[test]
    fn only_numeric_conversions_and_single_dictionary_words() {
        assert!(
            calculate("10km in mi").unwrap()[0]
                .title
                .replace(',', ".")
                .starts_with("6.2137")
        );
        assert_eq!(
            calculate("-4 C to F").unwrap()[0].title.replace(',', "."),
            "24.8 °F"
        );
        for input in [
            "1 km to save",
            "1 km to m; quit",
            "1 file(x) to m",
            "1 kg to g\nquit",
        ] {
            assert!(conversion(input).is_none() && !expression(input));
        }
        assert!(!valid_word("secret/path?query"));
        assert!(!valid_word("two words"));
    }
}
