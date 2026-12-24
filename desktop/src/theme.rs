use super::*;
use dbus::{
    arg::{PropMap, prop_cast},
    blocking::Connection,
    message::MatchRule,
};
use std::sync::mpsc;

#[derive(Clone, Copy, Default)]
pub struct Palette {
    pub bg: u32,
    pub fg: u32,
    pub panel: u32,
    pub accent: u32,
    pub muted: u32,
    pub selected: u32,
    pub secondary: u32,
}
pub struct Wallpaper {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub fn stamp() -> Option<SystemTime> {
    fs::metadata(state().join("desktop.json"))
        .ok()?
        .modified()
        .ok()
}
fn rgb(s: &str) -> Result<u32> {
    Ok(u32::from_str_radix(s.trim_start_matches('#'), 16)?)
}

impl Palette {
    pub fn load() -> Result<Self> {
        let data: Value = serde_json::from_str(&read(state().join("desktop.json"))?)?;
        let color = |k: &str| rgb(data[k].as_str().context("Missing theme color")?);
        Ok(Self {
            bg: color("background")?,
            fg: color("foreground")?,
            panel: color("panel")?,
            accent: color("accent")?,
            muted: color("muted")?,
            selected: color("selected")?,
            secondary: color("secondary")?,
        })
    }
}

impl Desktop {
    pub(super) fn update_theme(&mut self) -> Result<()> {
        let modified = stamp();
        if self.modified != modified || modified.is_none() {
            self.palette = Palette::load()?;
            self.modified = modified;
            self.wallpaper = None;
        }
        if self.center || self.page != 0 {
            self.wallpaper = None;
        }
        Ok(())
    }
    pub(super) fn appearance(&mut self) -> Result<()> {
        let name = read(state().join("name"))?;
        if self.wallpaper.is_none() {
            let rgba = fs::read(state().join("preview.rgba"))?;
            ensure!(
                rgba.len() == 1080 * 270 * 4,
                "Invalid wallpaper preview; reapply the theme"
            );
            self.wallpaper = Some(Wallpaper {
                width: 1080,
                height: 270,
                rgba,
            });
        }
        self.add(title(&name), "Current theme", Kind::Preview, Action::None);
        self.group("Color palette");
        let mut themes = fs::read_dir(home().join(".config/themes"))?
            .filter_map(Result::ok)
            .map(|d| d.path())
            .filter(|p| p.join("colors.toml").is_file())
            .collect::<Vec<_>>();
        themes.sort();
        for path in themes {
            let id = path.file_name().unwrap().to_string_lossy().into_owned();
            let colors = read(path.join("colors.toml"))?.parse::<toml::Table>()?;
            let dots = ["accent", "color4", "color5", "color2", "color3"].map(|key| {
                colors
                    .get(key)
                    .and_then(toml::Value::as_str)
                    .and_then(|x| rgb(x).ok())
                    .unwrap_or(self.palette.accent)
            });
            self.add(
                title(&id),
                "",
                Kind::Palette {
                    dots,
                    selected: name == id,
                },
                Action::Theme(id, false),
            );
        }
        self.group("Personalization");
        let path = state().join("background").canonicalize()?;
        self.add(
            "Wallpaper",
            path.file_name().unwrap().to_string_lossy(),
            Kind::Action,
            Action::Wallpaper(name.clone()),
        );
        if state().join("../wallpapers").join(&name).is_symlink() {
            self.add(
                "Use default wallpaper",
                "",
                Kind::Action,
                Action::Theme(name, true),
            );
        }
        self.link("Fonts", &["font-manager"]);
        Ok(())
    }
    pub(super) fn start_theme(&mut self, name: String, default: bool, pick: bool) -> Result<()> {
        ensure!(
            self.theme_job.is_none(),
            "A theme change is already in progress"
        );
        let (tx, rx) = mpsc::channel();
        self.theme_job = Some(rx);
        self.message = if pick {
            "Choose a wallpaper…"
        } else {
            "Applying theme…"
        }
        .into();
        std::thread::spawn(move || {
            let apply = || -> Result<()> {
                let mut args = vec![name.as_str()];
                let path;
                if pick {
                    let Some(file) = choose_wallpaper()? else {
                        return Ok(());
                    };
                    path = file;
                    args.extend(["--wallpaper", &path]);
                } else if default {
                    args.push("--default-wallpaper");
                }
                run("theme-set", &args)?;
                Ok(())
            };
            let _ = tx.send(apply());
        });
        Ok(())
    }
}

fn choose_wallpaper() -> Result<Option<String>> {
    let bus = Connection::new_session()?;
    let portal = "org.freedesktop.portal.Desktop";
    let rule =
        MatchRule::new_signal("org.freedesktop.portal.Request", "Response").with_sender(portal);
    let (tx, rx) = mpsc::channel();
    bus.add_match(rule, move |(code, props): (u32, PropMap), _, msg| {
        let result = prop_cast::<Vec<String>>(&props, "uris")
            .and_then(|u| u.first())
            .cloned();
        let _ = tx.send((msg.path().map(|p| p.to_string()), code, result));
        true
    })?;
    let proxy = bus.with_proxy(
        portal,
        "/org/freedesktop/portal/desktop",
        Duration::from_secs(5),
    );
    let (request,): (dbus::Path<'static>,) = proxy.method_call(
        "org.freedesktop.portal.FileChooser",
        "OpenFile",
        ("", "Choose wallpaper", PropMap::new()),
    )?;
    loop {
        bus.process(Duration::from_secs(30))?;
        if let Ok((path, code, uri)) = rx.try_recv() {
            if path.as_deref() != Some(&*request) {
                continue;
            }
            if code == 1 {
                return Ok(None);
            }
            let uri = uri.context("No wallpaper selected")?;
            let path = uri
                .strip_prefix("file://")
                .context("Choose a local image")?;
            return Ok(Some(
                percent_encoding::percent_decode_str(path)
                    .decode_utf8()?
                    .into_owned(),
            ));
        }
    }
}
