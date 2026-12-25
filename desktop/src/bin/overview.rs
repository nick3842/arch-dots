use super::spotlight::{data_dirs, find_icon};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use slint::{ComponentHandle, Image, ModelRc, Rgb8Pixel, SharedPixelBuffer, VecModel};
use std::{collections::HashMap, env, path::Path, process::Command};

slint::slint! {
    #[edition = "1.19"]
    export { Overview, Desk, Card } from "overview.slint";
    export { Skin } from "skin.slint";
}

fn query(what: &str) -> Result<Vec<Value>> {
    let output = Command::new("hyprctl").args(["-j", what]).output()?;
    ensure!(output.status.success(), "Could not read Hyprland {what}");
    Ok(serde_json::from_slice(&output.stdout)?)
}

fn number(v: &Value) -> f32 {
    v.as_f64().unwrap_or_default() as f32
}

#[derive(Clone, Copy)]
struct Bounds {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Bounds {
    fn monitor(m: &Value) -> Self {
        let scale = number(&m["scale"]).max(0.1);
        let mut w = number(&m["width"]) / scale;
        let mut h = number(&m["height"]) / scale;
        if m["transform"].as_i64().unwrap_or_default() % 2 != 0 {
            std::mem::swap(&mut w, &mut h);
        }
        Self {
            x: number(&m["x"]),
            y: number(&m["y"]),
            w,
            h,
        }
    }

    fn relative(self, c: &Value) -> Self {
        Self {
            x: (number(&c["at"][0]) - self.x) / self.w,
            y: (number(&c["at"][1]) - self.y) / self.h,
            w: number(&c["size"][0]) / self.w,
            h: number(&c["size"][1]) / self.h,
        }
    }

    fn overlaps(self, other: Self) -> bool {
        self.x < other.x + other.w
            && other.x < self.x + self.w
            && self.y < other.y + other.h
            && other.y < self.y + self.h
    }
}

// One downscaled, in-memory frame per visible output, before mapping the overview.
// Never change workspaces or request an off-screen surface from the compositor.
struct Frame {
    width: usize,
    height: usize,
    offset: usize,
    data: Vec<u8>,
}

impl Frame {
    fn capture(output: &str) -> Option<Self> {
        let result = Command::new("timeout")
            .args(["0.6s", "grim", "-o", output, "-s", "0.42", "-t", "ppm", "-"])
            .output()
            .ok()?;
        if !result.status.success() {
            return None;
        }
        let data = result.stdout;
        let mut lines = data.splitn(4, |&ch| ch == b'\n');
        if lines.next()? != b"P6" {
            return None;
        }
        let mut size = std::str::from_utf8(lines.next()?).ok()?.split_whitespace();
        let width: usize = size.next()?.parse().ok()?;
        let height: usize = size.next()?.parse().ok()?;
        if lines.next()? != b"255" {
            return None;
        }
        let bytes = lines.next()?.len();
        if width.checked_mul(height)?.checked_mul(3)? != bytes {
            return None;
        }
        Some(Self {
            width,
            height,
            offset: data.len() - bytes,
            data,
        })
    }

    fn crop(&self, b: Bounds) -> Option<Image> {
        let x = (b.x * self.width as f32).round() as usize;
        let y = (b.y * self.height as f32).round() as usize;
        let right = ((b.x + b.w) * self.width as f32).round() as usize;
        let bottom = ((b.y + b.h) * self.height as f32).round() as usize;
        if b.x < 0.
            || b.y < 0.
            || right > self.width
            || bottom > self.height
            || x >= right
            || y >= bottom
        {
            return None;
        }
        let width = right - x;
        let mut rgb = SharedPixelBuffer::<Rgb8Pixel>::new(width as u32, (bottom - y) as u32);
        for (row, dest) in rgb.make_mut_bytes().chunks_exact_mut(width * 3).enumerate() {
            let start = self.offset + ((y + row) * self.width + x) * 3;
            dest.copy_from_slice(&self.data[start..start + dest.len()]);
        }
        Some(Image::from_rgb8(rgb))
    }
}

fn load(ui: &Overview) -> Result<Vec<String>> {
    let monitors = query("monitors")?;
    let mut spaces = query("workspaces")?;
    let mut clients = query("clients")?;
    clients
        .retain(|c| c["mapped"] == true && c["hidden"] != true && c["pid"] != std::process::id());
    spaces.sort_by_key(|ws| {
        (
            ws["name"]
                .as_str()
                .is_some_and(|s| s.starts_with("special")),
            ws["id"].as_i64(),
        )
    });
    clients.sort_by_key(|c| {
        (
            c["floating"] == true,
            c["at"][1].as_i64(),
            c["at"][0].as_i64(),
        )
    });
    let roots = data_dirs(Path::new(
        &env::var_os("HOME").context("Missing home directory")?,
    ));
    let mut icons = HashMap::new();
    let mut desks = Vec::new();
    let mut cards = Vec::with_capacity(clients.len());
    let mut addresses = Vec::with_capacity(clients.len());
    let mut selected = 0;
    for ws in spaces {
        let Some(m) = monitors.iter().find(|m| m["name"] == ws["monitor"]) else {
            continue;
        };
        let display = Bounds::monitor(m);
        let special = &m["specialWorkspace"]["id"];
        let visible = if special.as_i64().unwrap_or_default() != 0 {
            special == &ws["id"]
        } else {
            m["activeWorkspace"]["id"] == ws["id"]
        };
        let name = ws["name"].as_str().unwrap_or_default();
        let label = if name.parse::<u32>().is_ok() {
            format!("Workspace {name}")
        } else {
            name.to_owned()
        };
        let output = ws["monitor"].as_str().unwrap_or_default();
        let members: Vec<_> = clients
            .iter()
            .filter(|c| c["workspace"]["id"] == ws["id"])
            .collect();
        let frame = (visible && !members.is_empty())
            .then(|| Frame::capture(output))
            .flatten();
        let first = cards.len();
        for c in &members {
            let Some(address) = c["address"].as_str().filter(|a| {
                a.strip_prefix("0x")
                    .is_some_and(|hex| u64::from_str_radix(hex, 16).is_ok())
            }) else {
                continue;
            };
            let class = c["class"]
                .as_str()
                .filter(|s| !s.is_empty())
                .or_else(|| c["initialClass"].as_str())
                .unwrap_or("Window");
            let icon = icons.entry(class).or_insert_with(|| {
                if class.contains('/') {
                    return Image::default();
                }
                let image = find_icon(class, &roots);
                if image.size().width == 0 {
                    find_icon(&class.to_lowercase(), &roots)
                } else {
                    image
                }
            });
            let bounds = display.relative(c);
            let preview = frame
                .as_ref()
                .and_then(|frame| {
                    // A cropped output is not a window export: avoid mislabelling occluded pixels.
                    if members.iter().any(|other| {
                        other["address"] != c["address"]
                            && (other["floating"] == true || c["floating"] != true)
                            && bounds.overlaps(display.relative(other))
                    }) {
                        return None;
                    }
                    frame.crop(bounds)
                })
                .unwrap_or_default();
            if c["focusHistoryID"] == 0 {
                selected = cards.len() as i32;
            }
            cards.push(Card {
                index: cards.len() as i32,
                desk: desks.len() as i32,
                label: label.as_str().into(),
                title: c["title"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(class)
                    .into(),
                app: class.into(),
                initial: class
                    .chars()
                    .next()
                    .unwrap_or('?')
                    .to_uppercase()
                    .to_string()
                    .into(),
                icon: icon.clone(),
                preview,
                left: bounds.x,
                top: bounds.y,
                span: bounds.w,
                depth: bounds.h,
            });
            addresses.push(address.to_owned());
        }
        desks.push(Desk {
            label: label.into(),
            monitor: output.into(),
            visible,
            ratio: display.w / display.h,
            cards: ModelRc::from(&cards[first..]),
        });
    }
    ui.set_desks(ModelRc::new(VecModel::from(desks)));
    ui.set_cards(ModelRc::new(VecModel::from(cards)));
    ui.invoke_select(selected);
    Ok(addresses)
}

pub fn run() -> Result<()> {
    let ui = Overview::new()?;
    let _theme = crate::watch_palette(&ui, |ui, p| {
        let s = ui.global::<Skin>();
        crate::set_palette!(s, p);
    })?;
    let addresses = load(&ui)?;
    ui.run()?;
    if let Some(address) = addresses.get(ui.get_target() as usize) {
        let result = Command::new("hyprctl")
            .args([
                "dispatch",
                &format!("hl.dsp.focus({{window='address:{address}'}})"),
            ])
            .output()?;
        ensure!(
            result.status.success(),
            "Could not focus the selected window"
        );
    }
    Ok(())
}
