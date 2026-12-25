use anyhow::{Context, Result, bail, ensure};
use slint::{ComponentHandle, Model, VecModel};
use std::{
    collections::BTreeMap,
    env, fs,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::Command,
    thread,
};

slint::slint! {
    #[edition = "1.19"]
    export { Preferences, PrefRow } from "preferences.slint";
    export { Skin } from "skin.slint";
}

struct Row {
    id: String,
    title: String,
    detail: String,
    action: String,
    extra: String,
    value: String,
}
impl Row {
    fn new(id: &str, title: &str, detail: &str, action: &str, extra: &str, value: &str) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            detail: detail.into(),
            action: action.into(),
            extra: extra.into(),
            value: value.into(),
        }
    }
}

fn command(program: &str, args: &[&str]) -> Result<String> {
    let out = Command::new("timeout")
        .args(["10s", program])
        .args(args)
        .output()?;
    ensure!(
        out.status.success(),
        "{program}: {}",
        String::from_utf8_lossy(&out.stderr)
            .lines()
            .next()
            .unwrap_or("command failed or timed out")
    );
    Ok(String::from_utf8(out.stdout)?)
}
fn home(var: &str, default: &str) -> Result<PathBuf> {
    if let Some(path) = env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        return Ok(path);
    }
    Ok(PathBuf::from(env::var_os("HOME").context("Missing HOME")?).join(default))
}
fn optional(path: &Path) -> Result<String> {
    match fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        result => Ok(result?),
    }
}
fn save(path: &Path, contents: &str) -> Result<()> {
    let dir = path.parent().context("Invalid path")?;
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(".preferences-{}", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    if let Err(e) = file
        .write_all(contents.as_bytes())
        .and_then(|_| fs::rename(&tmp, path))
    {
        let _ = fs::remove_file(tmp);
        return Err(e.into());
    }
    Ok(())
}

// Flatpak has no per-token reset switch. Remove only the chosen Context token,
// preserving unrelated overrides, including other sections and conditional rules.
fn context(text: &str, key: &str, token: &str, reset: bool) -> (String, &'static str) {
    let mut section = false;
    let mut status = "Default";
    let mut result = String::new();
    for line in text.split_inclusive('\n') {
        if line.starts_with('[') {
            section = line.trim() == "[Context]";
        }
        if section
            && let Some((field, list)) = line.trim_end().split_once('=')
            && field == key
        {
            let keep: Vec<_> = list
                .split(';')
                .filter(|s| {
                    if *s == token || s.strip_prefix('!') == Some(token) {
                        status = if s.starts_with('!') { "Deny" } else { "Allow" };
                        false
                    } else {
                        !s.is_empty()
                    }
                })
                .collect();
            if reset && status != "Default" {
                if !keep.is_empty() {
                    result.push_str(&format!("{field}={};\n", keep.join(";")));
                }
                continue;
            }
        }
        if reset {
            result.push_str(line);
        }
    }
    (result, status)
}

const RULES: [(&str, &str, &str, &str, &str, &str); 4] = [
    (
        "network",
        "Network",
        "Internet and host network access",
        "shared",
        "share",
        "unshare",
    ),
    (
        "pulseaudio",
        "Audio",
        "Playback and microphone access together",
        "sockets",
        "socket",
        "nosocket",
    ),
    (
        "wayland",
        "Wayland",
        "Native display access; denying may prevent launch",
        "sockets",
        "socket",
        "nosocket",
    ),
    (
        "dri",
        "Graphics acceleration",
        "Direct GPU rendering",
        "devices",
        "device",
        "nodevice",
    ),
];
fn permissions(app: &str, id: &str, action: &str) -> Result<Vec<Row>> {
    if app.is_empty() {
        let list = command("flatpak", &["list", "--app", "--columns=application,name"])?;
        let apps: BTreeMap<_, _> = list.lines().filter_map(|l| l.split_once('\t')).collect();
        let mut rows: Vec<_> = apps
            .into_iter()
            .map(|(id, title)| Row::new(id, title, id, "Manage", "", ""))
            .collect();
        rows.sort_by(|a, b| a.title.cmp(&b.title));
        return Ok(rows);
    }
    ensure!(
        app.contains('.')
            && !app.starts_with(['.', '-'])
            && app
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c)),
        "Invalid app ID"
    );
    if !action.is_empty() {
        let &(_, _, _, key, allow, deny) = RULES
            .iter()
            .find(|r| r.0 == id)
            .context("Unknown permission")?;
        if action == "Default" {
            let path = home("XDG_DATA_HOME", ".local/share")?
                .join("flatpak/overrides")
                .join(app);
            let old = fs::read_to_string(&path)?;
            let (updated, state) = context(&old, key, id, true);
            ensure!(
                state != "Default",
                "Override changed. Refresh and try again."
            );
            save(&path, &updated)?;
        } else {
            let flag = match action {
                "Allow" => allow,
                "Deny" => deny,
                _ => bail!("Unknown action"),
            };
            command(
                "flatpak",
                &["override", "--user", &format!("--{flag}={id}"), app],
            )?;
        }
    }
    let text = command("flatpak", &["override", "--user", "--show", app])?;
    Ok(RULES
        .iter()
        .map(|&(token, title, detail, key, _, _)| {
            let (_, state) = context(&text, key, token, false);
            Row::new(
                token,
                title,
                &format!("{state}  ·  {detail}"),
                "Allow",
                if state == "Default" { "" } else { "Default" },
                state,
            )
        })
        .collect())
}

fn chord(input: &str) -> Result<String> {
    let mut parts = input.split('+').map(|s| s.trim().to_ascii_uppercase());
    let key = parts.next_back().context("Missing key")?;
    let mut mods = [false; 3];
    let names = ["CTRL", "ALT", "SHIFT"];
    for part in parts {
        let i = names
            .iter()
            .position(|&name| name == part)
            .context("Use Ctrl, Alt or Shift before the key. Super is automatic.")?;
        ensure!(!mods[i], "Repeated modifier");
        mods[i] = true;
    }
    let key = match key.as_str() {
        "LEFT" => "left",
        "RIGHT" => "right",
        "UP" => "up",
        "DOWN" => "down",
        "SPACE" => "Space",
        "RETURN" | "ENTER" => "Return",
        "ESCAPE" | "ESC" => "Escape",
        "COMMA" | "," => "comma",
        s if s.len() == 1 && s.as_bytes()[0].is_ascii_alphanumeric() => s,
        s if s
            .strip_prefix('F')
            .is_some_and(|v| !v.starts_with('0') && matches!(v.parse::<u8>(), Ok(1..=12))) =>
        {
            s
        }
        _ => bail!("Unsupported key. Try Shift + G."),
    };
    Ok(names
        .into_iter()
        .zip(mods)
        .filter_map(|(name, on)| on.then_some(name))
        .chain([key])
        .collect::<Vec<_>>()
        .join(" + "))
}
fn shortcuts(id: &str, action: &str) -> Result<Vec<Row>> {
    let catalog =
        PathBuf::from(env::var_os("XDG_RUNTIME_DIR").context("Missing runtime directory")?)
            .join("arch-shortcuts.tsv");
    let text = fs::read_to_string(catalog)
        .context("Reload the Hyprland configuration to load shortcuts.")?;
    let path = home("XDG_CONFIG_HOME", ".config")?.join("hypr/shortcuts.conf");
    let raw = optional(&path)?;
    let mut overrides = BTreeMap::new();
    for line in raw.lines().filter(|s| !s.is_empty()) {
        let (key, value) = line
            .split_once('=')
            .context("Invalid shortcuts.conf entry")?;
        overrides.insert(key, chord(value)?);
    }
    if action == "Reset" {
        overrides.remove(id);
    } else if let Some(value) = action.strip_prefix("set:") {
        let new = chord(value)?;
        if new == chord(id)? {
            overrides.remove(id);
        } else {
            overrides.insert(id, new);
        }
    }
    let mut rows = Vec::new();
    let mut assigned = BTreeMap::new();
    for (key, description) in text.lines().filter_map(|l| l.split_once('\t')) {
        let value = overrides.get(key).map(String::as_str).unwrap_or(key);
        let combo = chord(value)?;
        if let Some(other) = assigned.insert(combo.clone(), description)
            && !action.is_empty()
        {
            bail!("Super + {combo} conflicts: {other} / {description}")
        }
        let changed = overrides.contains_key(key);
        rows.push(Row::new(
            key,
            description,
            &format!("Default: Super + {key}"),
            &format!("Super + {value}"),
            if changed { "Reset" } else { "" },
            value,
        ));
    }
    ensure!(!rows.is_empty(), "No shortcuts published. Reload Hyprland.");
    if !action.is_empty() {
        ensure!(rows.iter().any(|r| r.id == id), "Shortcut no longer exists");
        let contents: String = overrides
            .into_iter()
            .map(|(key, value)| format!("{key}={value}\n"))
            .collect();
        save(&path, &contents)?;
        command("hyprctl", &["reload"])
            .context("Saved, but Hyprland reload failed. Refresh after reloading manually.")?;
    }
    Ok(rows)
}
fn load(page: i32, app: &str, id: &str, action: &str) -> Result<Vec<Row>> {
    match page {
        0 => permissions(app, id, action),
        2 => shortcuts(id, action),
        _ => {
            let json = command(
                "desktop-startup",
                &[if page == 3 { "add" } else { "list" }, id, action],
            )?;
            let items: Vec<[String; 5]> = serde_json::from_str(&json)?;
            Ok(items
                .into_iter()
                .map(|[id, title, detail, action, extra]| Row {
                    id,
                    title,
                    detail,
                    action,
                    extra,
                    value: String::new(),
                })
                .collect())
        }
    }
}
fn filter(ui: &Preferences) {
    let query = ui.get_query().to_lowercase();
    let all = ui.get_all_rows();
    if query.is_empty() {
        ui.set_rows(all);
        return;
    }
    let matches = all
        .iter()
        .filter(|r| {
            [&r.title, &r.detail, &r.action]
                .iter()
                .any(|s| s.to_lowercase().contains(&query))
        })
        .collect::<Vec<_>>();
    ui.set_rows(std::rc::Rc::new(VecModel::from(matches)).into());
}

pub fn run() -> Result<()> {
    let page = match env::args().nth(2).as_deref() {
        None | Some("permissions") => 0,
        Some("startup") => 1,
        Some("shortcuts") => 2,
        _ => bail!("Expected permissions, startup or shortcuts"),
    };
    let ui = Preferences::new()?;
    let _theme = crate::watch_palette(&ui, |ui, p| {
        let s = ui.global::<Skin>();
        crate::set_palette!(s, p);
    })?;
    ui.on_quit(|| {
        let _ = slint::quit_event_loop();
    });
    let weak = ui.as_weak();
    ui.on_filter(move |query| {
        if let Some(ui) = weak.upgrade() {
            ui.set_query(query);
            filter(&ui);
        }
    });
    let weak = ui.as_weak();
    ui.on_request(move |page,app,id,action|{
        let Some(ui)=weak.upgrade() else{return};
        if ui.get_busy(){return}
        ui.set_busy(true);
        if id.is_empty(){ui.set_query(Default::default());ui.set_all_rows(Default::default());ui.set_rows(Default::default());ui.set_page(page);ui.set_app(app.clone());}
        let weak=weak.clone();
        let (app,id,action)=(app.to_string(),id.to_string(),action.to_string());
        thread::spawn(move ||{
            let result=load(page,&app,&id,&action);
            let _=weak.upgrade_in_event_loop(move |ui|{
                ui.set_busy(false);
                match result{
                    Err(err)=>ui.set_status(err.to_string().into()),
                    Ok(rows)=>{
                        if action=="Add"{ui.set_page(1);ui.set_query(Default::default());}
                        ui.set_editing(Default::default());
                        let note=if !action.is_empty(){"Saved"}else if page==0 && rows.is_empty(){"No installed Flatpak applications"}else if page==2{"Select a shortcut to edit it. Changes reload Hyprland."}else if page==1{"Reset removes your managed copy. System entries are off unless enabled here."}else{""};
                        ui.set_status(note.into());
                        let model:Vec<_>=rows.into_iter().map(|r|PrefRow{id:r.id.into(),title:r.title.into(),detail:r.detail.into(),action:r.action.into(),extra:r.extra.into(),value:r.value.into()}).collect();
                        ui.set_all_rows(std::rc::Rc::new(VecModel::from(model)).into());filter(&ui);
                    }
                }
            });
        });
    });
    ui.invoke_request(
        page,
        Default::default(),
        Default::default(),
        Default::default(),
    );
    ui.run()?;
    Ok(())
}
