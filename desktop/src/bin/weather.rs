use anyhow::Result;
use arch_desktop::weather::{self, City, Forecast, Preferences};
use slint::{ComponentHandle, ModelRc, Timer, TimerMode, VecModel};
use std::{
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

slint::slint! {
    #[edition = "1.19"]
    export { WeatherWindow, Outlook, Slot } from "weather.slint";
    export { Skin } from "skin.slint";
}

// Waybar runs this without a display backend. Reuse the app's cache and units.
pub(super) fn bar() {
    let prefs = Preferences::load();
    let Some(city) = &prefs.city else {
        println!("{}", serde_json::json!({"text":""}));
        return;
    };
    let cached = city.cached();
    let forecast = if cached.as_ref().is_some_and(|f| !f.stale) {
        cached
    } else {
        city.forecast().ok().or(cached)
    };
    let Some(f) = forecast else {
        println!(
            "{}",
            serde_json::json!({"text":"—","tooltip":"Forecast unavailable","class":"stale"})
        );
        return;
    };
    let prefix = if f.stale { "Saved · " } else { "" };
    println!(
        "{}",
        serde_json::json!({
            "text": prefs.temperature(f.temperature),
            "tooltip": format!("{prefix}{} · {}\nFeels like {} · {}", city.name, f.condition,
                prefs.temperature(f.feels), f.time.format("%b %-d, %H:%M")),
            "class": if f.stale { "stale" } else { "current" }
        })
    );
}

fn update_bar() {
    let _ = std::process::Command::new("pkill")
        .args(["--signal", "RTMIN+8", "-x", "waybar"])
        .status();
}

#[derive(Default)]
struct State {
    prefs: Preferences,
    cities: Vec<City>,
    forecast: Option<Forecast>,
    generation: usize,
    loading: bool,
}

impl State {
    fn render(&self, ui: &WeatherWindow) {
        let p = &self.prefs;
        ui.set_imperial(p.imperial);
        ui.set_location(
            p.city
                .as_ref()
                .map(|c| c.label.as_str())
                .unwrap_or_default()
                .into(),
        );
        ui.set_ready(self.forecast.is_some());
        let Some(f) = &self.forecast else { return };
        ui.set_temperature(p.temperature(f.temperature).into());
        ui.set_condition(f.condition.into());
        let wind = if p.imperial {
            format!("{:.0} mph", f.wind / 1.609344)
        } else {
            format!("{:.0} km/h", f.wind)
        };
        ui.set_wind(wind.into());
        ui.set_humidity(format!("{}%", f.humidity).into());
        ui.set_feels(p.temperature(f.feels).into());
        ui.set_night(f.night);
        ui.set_sunrise(f.sunrise.as_deref().unwrap_or("—").into());
        ui.set_sunset(f.sunset.as_deref().unwrap_or("—").into());
        ui.set_observed(f.time.format("%b %-d, %H:%M").to_string().into());
        let short = |t| slint::SharedString::from(p.temperature(t).trim_end_matches(['C', 'F']));
        let min = f.days.iter().map(|d| d.low).fold(f64::INFINITY, f64::min);
        let max = f
            .days
            .iter()
            .map(|d| d.high)
            .fold(f64::NEG_INFINITY, f64::max);
        let span = (max - min).max(1.);
        let current_hour =
            f.time - chrono::Duration::minutes(chrono::Timelike::minute(&f.time) as i64);
        let days = f
            .days
            .iter()
            .enumerate()
            .map(|(index, d)| Outlook {
                date: d.date.format("%a %-d").to_string().into(),
                condition: d.condition.into(),
                low: short(d.low),
                high: short(d.high),
                left: ((d.low - min) / span) as f32,
                right: ((d.high - min) / span) as f32,
                slots: ModelRc::new(VecModel::from(
                    f.hours
                        .iter()
                        .filter(|h| {
                            if index == 0 {
                                h.time >= current_hour
                            } else {
                                h.time.date() == d.date
                            }
                        })
                        .take(24)
                        .map(|h| Slot {
                            clock: h.time.format("%H:%M").to_string().into(),
                            temp: short(h.temperature),
                            condition: h.condition.into(),
                            night: h.night,
                            rain: h
                                .rain
                                .map(|r| format!("{r}%"))
                                .unwrap_or_else(|| "—".into())
                                .into(),
                        })
                        .collect::<Vec<_>>(),
                )),
                rain: d
                    .rain
                    .map(|r| format!("{r}%"))
                    .unwrap_or_else(|| "—".into())
                    .into(),
            })
            .collect::<Vec<_>>();
        ui.set_days(ModelRc::new(VecModel::from(days)));
    }
    fn save(&self, ui: &WeatherWindow) {
        ui.set_unsaved(self.prefs.save().is_err());
    }
}

type Shared = Arc<Mutex<State>>;
fn refresh(ui: &WeatherWindow, shared: &Shared, force: bool) {
    let mut state = shared.lock().unwrap();
    let Some(city) = state.prefs.city.clone() else {
        return;
    };
    if state.loading {
        return;
    }
    state.forecast = city.cached().or_else(|| state.forecast.take());
    state.render(ui);
    if !force && state.forecast.as_ref().is_some_and(|f| !f.stale) {
        ui.set_status("Saved forecast".into());
        return;
    }
    state.loading = true;
    ui.set_status(
        if state.forecast.is_some() {
            "Updating saved forecast…"
        } else {
            "Getting forecast…"
        }
        .into(),
    );
    let generation = state.generation;
    let shared = shared.clone();
    let weak = ui.as_weak();
    thread::spawn(move || {
        let result = city.forecast();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let mut state = shared.lock().unwrap();
            if state.generation != generation {
                return;
            }
            state.loading = false;
            let status = match result {
                Ok(f) => {
                    state.forecast = Some(f);
                    state.render(&ui);
                    update_bar();
                    "Updated"
                }
                Err(_) if state.forecast.is_some() => "Offline or unavailable · Saved forecast",
                Err(_) => "Forecast unavailable · Check connection and retry",
            };
            ui.set_status(status.into());
        });
    });
}

pub fn run() -> Result<()> {
    let ui = WeatherWindow::new()?;
    let _theme = crate::watch_palette(&ui, |ui, p| {
        let s = ui.global::<Skin>();
        crate::set_palette!(s, p);
    })?;
    let state = Arc::new(Mutex::new(State {
        prefs: Preferences::load(),
        ..Default::default()
    }));
    state.lock().unwrap().render(&ui);
    ui.set_searching(ui.get_location().is_empty());
    let weak = ui.as_weak();
    let data = state.clone();
    ui.on_search(move |query| {
        let ui = weak.unwrap();
        let query = query.trim().to_owned();
        if query.chars().count() < 2 || query.len() > 200 {
            ui.set_message("Enter a city name (at least 2 letters)".into());
            return;
        }
        if ui.get_busy() {
            return;
        }
        ui.set_busy(true);
        ui.set_message("Finding cities…".into());
        let weak = ui.as_weak();
        let data = data.clone();
        thread::spawn(move || {
            let result = weather::search(&query);
            let _ = weak.upgrade_in_event_loop(move |ui| {
                ui.set_busy(false);
                if ui.get_query().trim() != query {
                    return;
                }
                let message = match result {
                    Ok(cities) if cities.is_empty() => "No cities found · Try another spelling",
                    Ok(cities) => {
                        ui.set_results(ModelRc::new(VecModel::from(
                            cities
                                .iter()
                                .map(|c| c.label.as_str().into())
                                .collect::<Vec<_>>(),
                        )));
                        data.lock().unwrap().cities = cities;
                        "Choose a city"
                    }
                    Err(_) => "Search unavailable · Check connection and retry",
                };
                ui.set_message(message.into());
            });
        });
    });
    let weak = ui.as_weak();
    let data = state.clone();
    ui.on_choose(move |index| {
        let ui = weak.unwrap();
        let mut state = data.lock().unwrap();
        state.prefs.city = state.cities.get(index as usize).cloned();
        state.forecast = None;
        state.loading = false;
        state.generation += 1;
        state.save(&ui);
        state.render(&ui);
        drop(state);
        if index < 0 {
            update_bar();
        }
        ui.set_searching(index < 0);
        ui.set_query("".into());
        ui.set_results(ModelRc::default());
        ui.set_message("".into());
        refresh(&ui, &data, false);
    });
    let weak = ui.as_weak();
    let data = state.clone();
    ui.on_units(move || {
        let ui = weak.unwrap();
        let mut state = data.lock().unwrap();
        state.prefs.imperial = !state.prefs.imperial;
        state.save(&ui);
        state.render(&ui);
        update_bar();
    });
    let weak = ui.as_weak();
    let data = state.clone();
    ui.on_reload(move || refresh(&weak.unwrap(), &data, true));
    refresh(&ui, &state, false);
    let timer = Timer::default();
    let weak = ui.as_weak();
    timer.start(TimerMode::Repeated, Duration::from_secs(1800), move || {
        if let Some(ui) = weak.upgrade() {
            refresh(&ui, &state, true);
        }
    });
    ui.run()?;
    Ok(())
}
