use anyhow::{Context, Result, ensure};
use slint::{ComponentHandle, Image, SharedPixelBuffer, Timer, TimerMode, VecModel};
use std::{env, path::PathBuf, process::Command, rc::Rc, thread, time::Duration};

slint::slint! {
    #[edition = "1.19"]
    export { ClipboardHistory, Clip } from "clipboard.slint";
    export { Skin } from "skin.slint";
}

type Rows = Vec<(String, String, bool)>;

fn helper(action: &str, key: &str) -> Result<Vec<u8>> {
    let mut cmd = Command::new("clipboard-history");
    cmd.arg(action);
    if !key.is_empty() {
        cmd.arg(key);
    }
    let out = cmd.output()?;
    ensure!(out.status.success(), "Clipboard operation failed");
    Ok(out.stdout)
}

fn show(ui: &ClipboardHistory, entries: &[Clip], keep: &str) {
    let filter = ui.get_filter().to_lowercase();
    let matches: Vec<_> = entries
        .iter()
        .filter(|clip| filter.is_empty() || clip.title.to_lowercase().contains(&filter))
        .cloned()
        .collect();
    let current = matches
        .iter()
        .position(|clip| clip.token.split(':').next() == Some(keep))
        .unwrap_or(0);
    ui.set_clips(Rc::new(VecModel::from(matches)).into());
    ui.invoke_select(current as i32);
}

fn update(ui: &ClipboardHistory, action: String) {
    let key = ui.get_selected().token.to_string();
    let weak = ui.as_weak();
    ui.set_busy(true);
    thread::spawn(move || {
        let result = (|| -> Result<Rows> {
            let data = helper(&action, if action == "list" { "" } else { &key })?;
            if action == "copy" {
                return Ok(vec![]);
            }
            Ok(serde_json::from_slice(&data)?)
        })();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.set_busy(false);
            match result {
                Ok(_) if action == "copy" => {
                    let _ = ui.hide();
                }
                Ok(rows) => {
                    let mut clips: Vec<_> = rows
                        .into_iter()
                        .map(|(token, title, pinned)| {
                            let image = title
                                .strip_prefix("[[ binary data ")
                                .and_then(|s| s.strip_suffix(" ]]"));
                            Clip {
                                token: token.into(),
                                title: image.unwrap_or(&title).into(),
                                pinned,
                                picture: image.is_some(),
                            }
                        })
                        .collect();
                    clips.sort_by_key(|clip| !clip.pinned);
                    show(&ui, &clips, key.split(':').next().unwrap_or_default());
                    ui.set_status("".into());
                    let weak = ui.as_weak();
                    ui.on_search(move || {
                        if let Some(ui) = weak.upgrade() {
                            show(&ui, &clips, "");
                        }
                    });
                }
                Err(_) => ui.set_status(format!("Could not {action} clipboard entries").into()),
            }
        });
    });
}

pub fn run() -> Result<()> {
    let ui = ClipboardHistory::new()?;
    let _theme = crate::watch_palette(&ui, |ui, p| {
        let s = ui.global::<Skin>();
        crate::set_palette!(s, p);
    })?;
    let weak = ui.as_weak();
    ui.on_perform(move |action| {
        if let Some(ui) = weak.upgrade() {
            update(&ui, action.to_string());
        }
    });
    let weak = ui.as_weak();
    let delay = Timer::default();
    ui.on_load_preview(move || {
        let Some(ui) = weak.upgrade() else { return };
        delay.stop();
        ui.set_preview(Image::default());
        let selected = ui.get_selected();
        if !selected.picture {
            return;
        }
        let key = selected.token.to_string();
        let weak = ui.as_weak();
        delay.start(
            TimerMode::SingleShot,
            Duration::from_millis(80),
            move || {
                let key = key.clone();
                let weak = weak.clone();
                thread::spawn(move || {
                    let Ok(data) = helper("preview", &key) else {
                        return;
                    };
                    if data.len() < 8 {
                        return;
                    }
                    let w = u32::from_le_bytes(data[..4].try_into().unwrap());
                    let h = u32::from_le_bytes(data[4..8].try_into().unwrap());
                    if w > 480 || h > 560 || data.len() != 8 + (w * h * 4) as usize {
                        return;
                    }
                    let _ =
                        weak.upgrade_in_event_loop(move |ui| {
                            if ui.get_selected().token.as_str() == key {
                                ui.set_preview(Image::from_rgba8(
                                    SharedPixelBuffer::clone_from_slice(&data[8..], w, h),
                                ));
                            }
                        });
                });
            },
        );
    });
    let index = PathBuf::from(env::var_os("XDG_RUNTIME_DIR").context("Missing runtime directory")?)
        .join("desktop-clipboard/entries.json");
    let modified = move || index.metadata().and_then(|m| m.modified()).ok();
    let last = std::cell::Cell::new(modified());
    let refresh = Timer::default();
    let weak = ui.as_weak();
    refresh.start(TimerMode::Repeated, Duration::from_secs(1), move || {
        let stamp = modified();
        if let Some(ui) = weak.upgrade()
            && !ui.get_busy()
            && last.replace(stamp) != stamp
        {
            update(&ui, "list".into());
        }
    });
    ui.set_status("Loading history…".into());
    update(&ui, "list".into());
    ui.run()?;
    Ok(())
}
