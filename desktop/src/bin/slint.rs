mod calendar;
mod clipboard;
mod control;
mod osd;
mod overview;
mod power;
mod preferences;
mod preview;
mod spotlight;
mod updates;
mod weather;

use arch_desktop::{Desktop, Kind, PAGES, Palette, Row};
use slint::{
    Color, ComponentHandle, Image, Model, ModelRc, SharedPixelBuffer, Timer, TimerMode, VecModel,
};
use std::{cell::RefCell, rc::Rc};

slint::slint! {
    #[edition = "1.19"]
    export { Shell, Item, Control, Page } from "ui.slint";
    export { Skin } from "skin.slint";
}

fn color(rgb: u32) -> Color {
    Color::from_argb_encoded(0xff00_0000 | rgb)
}

// Each slint! compilation generates its own Rust type for the shared global.
macro_rules! set_palette {
    ($skin:expr, $palette:expr) => {{
        let skin = $skin;
        let palette = $palette;
        skin.set_bg(crate::color(palette.bg));
        skin.set_fg(crate::color(palette.fg));
        skin.set_panel(crate::color(palette.panel));
        skin.set_accent(crate::color(palette.accent));
        skin.set_selected(crate::color(palette.selected));
        skin.set_secondary(crate::color(palette.secondary));
        skin.set_muted(crate::color(palette.muted));
    }};
}
pub(crate) use set_palette;

fn watch_palette<T: ComponentHandle + 'static>(
    ui: &T,
    apply: impl Fn(&T, Palette) + 'static,
) -> anyhow::Result<Timer> {
    let mut last = arch_desktop::palette_stamp();
    apply(ui, Palette::load()?);
    let weak = ui.as_weak();
    let timer = Timer::default();
    timer.start(
        TimerMode::Repeated,
        std::time::Duration::from_secs(1),
        move || {
            let stamp = arch_desktop::palette_stamp();
            if stamp != last
                && let Some(ui) = weak.upgrade()
                && let Ok(palette) = Palette::load()
            {
                apply(&ui, palette);
                last = stamp;
            }
        },
    );
    Ok(timer)
}

fn item(index: usize, row: &Row) -> Item {
    let mut out = Item {
        index: index as i32,
        subtitle: row.subtitle.as_str().into(),
        clear_index: -1,
        ..Default::default()
    };
    let mut title = row.title.as_str();
    out.control = match &row.kind {
        Kind::Group => Control::Group,
        Kind::Preview => Control::Preview,
        Kind::Info(value) => {
            out.readout = value.as_str().into();
            Control::Info
        }
        Kind::Action => Control::Action,
        Kind::Palette { dots, selected } => {
            out.dots = ModelRc::from(dots.map(color).as_slice());
            out.checked = *selected;
            Control::Palette
        }
        Kind::Toggle(checked) => {
            out.checked = *checked;
            Control::Toggle
        }
        Kind::Slider {
            value,
            min,
            max,
            step,
            unit,
        } => {
            out.value = *value;
            out.low = *min;
            out.high = *max;
            out.step = *step;
            out.readout = unit.as_str().into();
            Control::Slider
        }
        Kind::Choice { options, selected } => {
            out.options = ModelRc::new(VecModel::from(
                options
                    .iter()
                    .map(|s| s.as_str().into())
                    .collect::<Vec<_>>(),
            ));
            out.value = *selected as f32;
            Control::Choice
        }
        Kind::Entry => Control::Entry,
        Kind::Level(value) => {
            out.value = *value;
            Control::Level
        }
        Kind::Notice {
            live,
            actionable,
            expanded,
        } => {
            if let Some((app, summary)) = title.split_once('\n') {
                out.readout = app.into();
                title = summary;
            }
            out.live = *live;
            out.actionable = *actionable;
            out.expanded = *expanded;
            Control::Notice
        }
    };
    out.title = title.into();
    out
}

struct View {
    desktop: RefCell<Desktop>,
    ui: slint::Weak<Shell>,
    rows: Rc<VecModel<Item>>,
    timer: Timer,
}

impl View {
    fn filter(&self) {
        let desktop = self.desktop.borrow();
        let pages = PAGES
            .iter()
            .enumerate()
            .filter(|(i, _)| desktop.matches(*i))
            .map(|(i, (title, _))| Page {
                index: i as i32,
                title: (*title).into(),
            })
            .collect::<Vec<_>>();
        self.ui
            .unwrap()
            .set_pages(ModelRc::new(VecModel::from(pages)));
    }

    fn render(&self) {
        let ui = self.ui.unwrap();
        let d = self.desktop.borrow();
        set_palette!(ui.global::<Skin>(), d.palette);
        ui.set_message(d.message.as_str().into());
        if d.center {
            let quiet = d
                .rows
                .first()
                .filter(|row| matches!(row.kind, Kind::Toggle(_)));
            ui.set_has_header(quiet.is_some());
            ui.set_quiet(quiet.is_some_and(|row| matches!(row.kind, Kind::Toggle(true))));
            ui.set_date(
                quiet.map_or_else(Default::default, |row| row.subtitle.to_uppercase().into()),
            );
        } else {
            ui.set_page(d.page as i32);
            ui.set_heading(PAGES[d.page].0.into());
            // The allocator can reuse the old Vec's address on theme changes.
            // The Slint RGBA buffer is shared, so comparison needs no image copy.
            let skin = ui.global::<Skin>();
            let old = skin.get_wallpaper().to_rgba8();
            if let Some(wall) = &d.wallpaper {
                if old
                    .as_ref()
                    .is_none_or(|image| image.as_bytes() != wall.rgba)
                {
                    skin.set_wallpaper(Image::from_rgba8(SharedPixelBuffer::clone_from_slice(
                        &wall.rgba,
                        wall.width,
                        wall.height,
                    )));
                }
            } else if old.is_some() {
                skin.set_wallpaper(Image::default());
            }
        }

        // Fold the center's header actions into the appropriate toolbars, retaining
        // the source row number for every event sent back to Desktop.
        let mut source = d.rows.iter().enumerate().peekable();
        if d.center && ui.get_has_header() {
            source.nth(2);
        }
        let mut agenda = false;
        let mut first = true;
        let mut count = 0;
        while let Some((index, row)) = source.next() {
            let mut next = item(index, row);
            if d.center && matches!(row.kind, Kind::Group) {
                agenda = row.title == "Up next";
                if let Some(&(i, candidate)) = source.peek()
                    && matches!(candidate.kind, Kind::Action)
                    && candidate.title == "Clear history"
                {
                    next.clear_index = i as i32;
                    source.next();
                }
            }
            if d.center && row.title == "No notifications" && matches!(row.kind, Kind::Info(_)) {
                agenda = false;
                next.control = Control::Empty;
            } else if agenda && matches!(row.kind, Kind::Info(_)) && !row.subtitle.is_empty() {
                // Dated calendar entries are launchable despite using the Info presentation.
                next.control = Control::Action;
            }
            next.agenda = agenda;
            next.first = first;
            next.last = source.peek().is_none_or(|(_, following)| {
                matches!(following.kind, Kind::Group | Kind::Notice { .. })
            });
            first = matches!(row.kind, Kind::Group | Kind::Preview);
            // Preserve controls and keyboard focus across live status changes.
            if count == self.rows.row_count() {
                self.rows.push(next);
            } else if self.rows.row_data(count).as_ref() != Some(&next) {
                self.rows.set_row_data(count, next);
            }
            count += 1;
        }
        while self.rows.row_count() > count {
            self.rows.remove(self.rows.row_count() - 1);
        }
    }

    fn sync_timer(&self) {
        let delay = self.desktop.borrow().delay();
        if delay != self.timer.interval() {
            self.timer.set_interval(delay);
        }
    }

    fn update(&self, operation: impl FnOnce(&mut Desktop)) {
        operation(&mut self.desktop.borrow_mut());
        self.render();
        self.sync_timer();
    }
}

fn main() -> anyhow::Result<()> {
    let command = std::env::args_os().nth(1);
    let mode = command.as_deref().and_then(|s| s.to_str());
    if mode == Some("--weather-bar") {
        weather::bar();
        return Ok(());
    }
    if mode == Some("--osd") {
        return osd::run();
    }
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .select()?;
    let (id, run): (&str, fn() -> anyhow::Result<()>) = match mode {
        Some("--calendar") => ("org.archdots.Calendar", calendar::run),
        Some("--control") => ("org.archdots.Control", control::run),
        Some("--spotlight") => ("org.archdots.Spotlight", spotlight::run),
        Some("--clipboard") => ("org.archdots.Clipboard", clipboard::run),
        Some("--preview") => ("org.archdots.Preview", preview::run),
        Some("--overview") => ("org.archdots.Overview", overview::run),
        Some("--power") => ("org.archdots.Power", power::run),
        Some("--weather") => ("org.archdots.Weather", weather::run),
        Some("--preferences") => ("org.archdots.Preferences", preferences::run),
        Some("--updates") => ("org.archdots.Updates", updates::run),
        None | Some("--notifications" | "--page") => ("org.archdots.Settings", settings),
        Some(arg) => anyhow::bail!("Unknown desktop command: {arg}"),
    };
    slint::set_xdg_app_id(id)?;
    run()
}

fn settings() -> anyhow::Result<()> {
    let desktop = Desktop::new();
    let ui = Shell::new()?;
    ui.set_center(desktop.center);
    let view = Rc::new(View {
        desktop: RefCell::new(desktop),
        ui: ui.as_weak(),
        rows: Rc::new(VecModel::default()),
        timer: Timer::default(),
    });
    ui.set_rows(view.rows.clone().into());
    if !ui.get_center() {
        view.filter();
    }
    view.render();
    ui.on_search({
        let view = view.clone();
        move |query| {
            view.desktop.borrow_mut().search = query.to_string();
            view.filter();
        }
    });
    ui.on_navigate({
        let view = view.clone();
        move |page| view.update(|d| d.navigate(page as usize))
    });
    ui.on_refresh({
        let view = view.clone();
        move || view.update(Desktop::refresh)
    });
    if ui.get_center() {
        let weak = ui.as_weak();
        ui.global::<Skin>().on_lost_activation(move || {
            let _ = weak.unwrap().hide();
        });
    }
    ui.on_activate({
        let view = view.clone();
        move |index, value| {
            let index = index as usize;
            view.update(|d| {
                let launch = d.center
                    && match &d.rows[index].kind {
                        Kind::Notice { actionable, .. } => *actionable && value == 2.,
                        Kind::Action => d.rows[index].title != "Clear history",
                        Kind::Info(_) => !d.rows[index].subtitle.is_empty(),
                        _ => false,
                    };
                d.activate(index, value);
                if launch && d.message.is_empty() {
                    let _ = view.ui.unwrap().hide();
                }
            });
        }
    });
    let weak = Rc::downgrade(&view);
    view.timer.start(
        TimerMode::Repeated,
        view.desktop.borrow().delay(),
        move || {
            if let Some(view) = weak.upgrade() {
                if view.desktop.borrow_mut().tick() {
                    view.render();
                }
                view.sync_timer();
            }
        },
    );
    let result = ui.run();
    view.desktop.borrow_mut().flush();
    Ok(result?)
}
