use anyhow::{Context, Result, ensure};
use slint::{ComponentHandle, Image, ModelRc, Timer, TimerMode, VecModel};
use std::{
    cell::{OnceCell, RefCell},
    collections::{HashMap, HashSet},
    env, fs,
    io::Write,
    os::unix::ffi::OsStrExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    rc::Rc,
    time::Duration,
};

slint::slint! {
    #[edition = "1.19"]
    export { Spotlight, Hit } from "spotlight.slint";
    export { Skin } from "skin.slint";
}

const APP: &str = "M4 4H10V10H4ZM14 4H20V10H14ZM4 14H10V20H4ZM14 14H20V20H14Z";
const FILE: &str = "M5 3H14L19 8V21H5ZM14 3V8H19M9 13H15M9 17H14";
const CLIP: &str = "M8 5H5V21H19V5H16M8 3H16V8H8ZM9 12H15M9 16H13";
const MATH: &str = "M4 7H10M7 4V10M14 7H20M5 15L9 19M5 19L9 15M14 15H20M14 19H20";
const LIMIT: usize = 80;

enum Action {
    Launch(PathBuf),
    Open(PathBuf),
    Run(&'static [&'static str]),
    Decode(Vec<u8>),
    Copy,
}

struct Entry {
    title: String,
    detail: String,
    name: String,
    keywords: String,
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
                Action::Decode(_) | Action::Copy => "Copy",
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
            Action::Decode(line) => {
                let mut decode = history()?;
                decode
                    .arg("decode")
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped());
                let mut child = decode.spawn()?;
                child.stdin.take().unwrap().write_all(line)?;
                let output = child.wait_with_output()?;
                ensure!(
                    output.status.success(),
                    "Clipboard entry is no longer available"
                );
                return copy_bytes(&output.stdout);
            }
            Action::Open(path) if copy => return copy_bytes(path.as_os_str().as_bytes()),
            _ if copy => return copy_bytes(self.title.as_bytes()),
            Action::Copy => return copy_bytes(self.title.as_bytes()),
            Action::Launch(path) => {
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
        Ok(())
    }
}

fn copy_bytes(bytes: &[u8]) -> Result<()> {
    let mut copy = Command::new("wl-copy").stdin(Stdio::piped()).spawn()?;
    copy.stdin.take().unwrap().write_all(bytes)?;
    ensure!(copy.wait()?.success(), "Could not copy selection");
    Ok(())
}

fn history() -> Result<Command> {
    let runtime = env::var_os("XDG_RUNTIME_DIR").context("Missing runtime directory")?;
    let mut cmd = Command::new("cliphist");
    cmd.arg("-db-path")
        .arg(Path::new(&runtime).join("desktop-clipboard/history"));
    Ok(cmd)
}

fn clipboard() -> Result<Vec<Entry>> {
    let runtime = env::var_os("XDG_RUNTIME_DIR").context("Missing runtime directory")?;
    if !Path::new(&runtime)
        .join("desktop-clipboard/history")
        .try_exists()?
    {
        return Ok(Vec::new());
    }
    let data = history()?
        .arg("list")
        .output()
        .context("Could not start cliphist")?;
    ensure!(data.status.success(), "Could not read clipboard history");
    Ok(data
        .stdout
        .split(|&b| b == b'\n')
        .filter_map(|line| {
            let tab = line.iter().position(|&b| b == b'\t')?;
            let text = String::from_utf8_lossy(&line[tab + 1..]);
            Some(Entry::new(
                &text,
                "Clipboard history",
                CLIP,
                Action::Decode(line.into()),
            ))
        })
        .collect())
}

fn data_dirs(home: &Path) -> Vec<PathBuf> {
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

fn find_icon(name: &str, roots: &[PathBuf]) -> Image {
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

fn application(path: PathBuf, desktops: &[&str]) -> Option<Entry> {
    let file = fs::read_to_string(&path).ok()?;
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
            "Exec" => runnable |= !value.is_empty(),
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
    let id = path.file_stem()?.to_string_lossy();
    let aliases = format!("{id} {generic} {keywords}").to_lowercase();
    if id == "org.gnome.Calendar" {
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
        Action::Launch(path),
    );
    entry.keywords = aliases;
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
                if seen.insert(id)
                    && let Some(app) = application(path, &desktops)
                {
                    entries.push(app);
                }
            }
        }
    }
    entries[start..].sort_by(|a, b| a.name.cmp(&b.name));
    entries
}

fn rank(entry: &Entry, text: &str) -> Option<(u8, usize)> {
    let name = &entry.name;
    if text.is_empty() {
        return Some((0, 0));
    }
    if name == text {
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

fn calculate(query: &str) -> Result<Vec<Entry>> {
    ensure!(
        expression(query),
        "Enter a numeric expression, such as 24 * 7"
    );
    let output = Command::new("qalc")
        .args([
            "-defaults",
            "-t",
            "-m",
            "500",
            "-nocurrencies",
            "-nodatasets",
            "-nounits",
        ])
        .arg(format!("({query})"))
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
    if ui.get_mode() != 2 {
        order.truncate(LIMIT);
    }
    let hits: Vec<_> = order.iter().map(|&(_, i)| entries[i].hit(icons)).collect();
    ui.set_status(
        if hits.is_empty() {
            if ui.get_mode() == 2 && text.is_empty() {
                "Clipboard history is empty"
            } else {
                "No matches"
            }
        } else {
            ""
        }
        .into(),
    );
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
    let history = OnceCell::new();
    let delay = Timer::default();
    ui.set_mode(if env::args_os().any(|arg| arg == "--clipboard") {
        2
    } else {
        0
    });
    let weak = ui.as_weak();
    ui.on_search(move || {
        delay.stop();
        let ui = weak.unwrap();
        let input = ui.get_search_text();
        let text = input.trim();
        let mode = ui.get_mode();
        let file_mode = mode == 1 || mode == 0 && text.starts_with('/');
        let math = mode == 0 && (text.starts_with('=') || expression(text));
        if !file_mode && !math {
            let entries = if mode == 2 {
                match history.get_or_init(|| clipboard().map(Rc::new)) {
                    Ok(entries) => entries,
                    Err(err) => {
                        ui.set_results(ModelRc::default());
                        ui.set_status(err.to_string().into());
                        return;
                    }
                }
            } else {
                apps.get_or_init(|| Rc::new(catalog(&icons.roots)))
            };
            show(&ui, entries.clone(), &icons, &text.to_lowercase());
            return;
        }
        ui.set_results(ModelRc::default());
        let query = text
            .trim_start_matches(if file_mode { '/' } else { '=' })
            .trim();
        if query.is_empty() {
            ui.set_status(
                if file_mode {
                    "Type a file or folder name to search Home"
                } else {
                    "Enter a calculation, such as 12 * 8"
                }
                .into(),
            );
            return;
        }
        ui.set_status(
            if file_mode {
                "Searching Home…"
            } else {
                "Calculating…"
            }
            .into(),
        );
        let query = query.to_owned();
        let home = home.clone();
        let weak = weak.clone();
        delay.start(
            TimerMode::SingleShot,
            Duration::from_millis(120),
            move || {
                let (weak, home, query, input) =
                    (weak.clone(), home.clone(), query.clone(), input.to_string());
                std::thread::spawn(move || {
                    let result = if file_mode {
                        files(&home, &query)
                    } else {
                        calculate(&query)
                    };
                    let _ = weak.upgrade_in_event_loop(move |ui| {
                        if ui.get_mode() != mode || ui.get_search_text().as_str() != input {
                            return;
                        }
                        match result {
                            Ok(entries) => {
                                let filter = if file_mode {
                                    query.to_lowercase()
                                } else {
                                    String::new()
                                };
                                show(&ui, Rc::new(entries), &Icons::default(), &filter);
                            }
                            Err(err) => ui.set_status(err.to_string().into()),
                        }
                    });
                });
            },
        );
    });
    ui.invoke_search();
    ui.run()?;
    Ok(())
}
