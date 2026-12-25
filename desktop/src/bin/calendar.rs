use anyhow::{Context, Result};
use chrono::{Datelike, Days, Local, Months, NaiveDate};
use serde_json::Value;
use slint::{ComponentHandle, ModelRc, VecModel};
use std::{process::Command, sync::mpsc, thread};

slint::slint! {
    #[edition = "1.19"]
    export { CalendarWindow, CalendarDay, Appointment } from "calendar.slint";
    export { Skin } from "skin.slint";
}

fn provider() -> Command {
    let mut cmd = Command::new("python3");
    cmd.args([
        "-B",
        "-c",
        include_str!("../../../config/settings/agenda.py"),
    ]);
    cmd
}

fn query(first: NaiveDate, count: u64) -> Result<Value> {
    let output = provider()
        .arg("--range")
        .arg(first.to_string())
        .arg((first + Days::new(count)).to_string())
        .output()?;
    anyhow::ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(serde_json::from_slice(&output.stdout)?)
}

fn render(ui: &CalendarWindow, data: &Value) {
    let today = Local::now().date_naive();
    let first = NaiveDate::from_num_days_from_ce_opt(ui.get_first()).unwrap();
    let days = (0..ui.get_count())
        .map(|index| {
            let date = first + Days::new(index as u64);
            let mut day = CalendarDay {
                number: date.day().to_string().into(),
                month: date.month() as i32,
                label: date.format("%A, %B %-d").to_string().into(),
                today: date == today,
                ..Default::default()
            };
            if let Some(entries) = data["events"][date.to_string()].as_array() {
                day.events = ModelRc::new(VecModel::from(
                    entries
                        .iter()
                        .map(|entry| {
                            let field = |key: &str| {
                                slint::SharedString::from(entry[key].as_str().unwrap_or_default())
                            };
                            Appointment {
                                title: field("title"),
                                time: field("time"),
                                source: field("source"),
                                uid: field("uid"),
                            }
                        })
                        .collect::<Vec<_>>(),
                ));
            }
            day
        })
        .collect::<Vec<_>>();
    ui.set_days(ModelRc::new(VecModel::from(days)));
}

fn navigate(
    ui: &CalendarWindow,
    date: NaiveDate,
    refresh: bool,
    tx: &mpsc::Sender<(NaiveDate, i32, i32)>,
) {
    let week = ui.get_week();
    let anchor = if week {
        date
    } else {
        date.with_day(1).unwrap()
    };
    let first = anchor - Days::new(anchor.weekday().num_days_from_monday().into());
    let count = if week { 7 } else { 42 };
    let reload = first.num_days_from_ce() != ui.get_first() || count != ui.get_count();
    let last = first + Days::new(6);
    let heading = if !week {
        date.format("%B %Y").to_string()
    } else if first.month() == last.month() {
        format!("{} – {}", first.format("%b %-d"), last.format("%-d, %Y"))
    } else {
        format!("{} – {}", first.format("%b %-d"), last.format("%b %-d, %Y"))
    };
    ui.set_heading(heading.into());
    ui.set_month(date.month() as i32);
    ui.set_first(first.num_days_from_ce());
    ui.set_count(count);
    ui.set_index(date.signed_duration_since(first).num_days() as i32);
    if reload {
        render(ui, &Value::Null);
    }
    if reload || refresh {
        ui.set_status("Loading calendars…".into());
        let generation = ui.get_generation() + 1;
        ui.set_generation(generation);
        let _ = tx.send((first, count, generation));
    }
}

fn selected(ui: &CalendarWindow) -> NaiveDate {
    NaiveDate::from_num_days_from_ce_opt(ui.get_first() + ui.get_index()).unwrap()
}

fn schedule_midnight(ui: &CalendarWindow) {
    use chrono::TimeZone;

    let now = Local::now();
    let midnight = now
        .date_naive()
        .succ_opt()
        .unwrap()
        .and_time(chrono::NaiveTime::MIN);
    // Some time zones skip midnight on a DST transition.
    let delay = Local
        .from_local_datetime(&midnight)
        .earliest()
        .and_then(|next| (next - now).to_std().ok())
        .unwrap_or(std::time::Duration::from_secs(3600));
    let weak = ui.as_weak();
    slint::Timer::single_shot(delay, move || {
        if let Some(ui) = weak.upgrade() {
            ui.invoke_navigate(0, 0, false, true);
            schedule_midnight(&ui);
        }
    });
}

fn weather(ui: &CalendarWindow) {
    let weak = ui.as_weak();
    thread::spawn(move || {
        arch_desktop::weather::summary(|label| {
            let _ = weak.upgrade_in_event_loop(move |ui| ui.set_forecast(label.into()));
        });
    });
}

pub fn run() -> Result<()> {
    let date = std::env::args()
        .nth(2)
        .map(|arg| NaiveDate::parse_from_str(&arg, "%Y-%m-%d"))
        .transpose()
        .context("Expected --calendar [YYYY-MM-DD]")?
        .unwrap_or_else(|| Local::now().date_naive());
    anyhow::ensure!((1..=9999).contains(&date.year()), "Invalid calendar year");
    let ui = CalendarWindow::new()?;
    let _theme = crate::watch_palette(&ui, |ui, p| {
        let s = ui.global::<Skin>();
        crate::set_palette!(s, p);
    })?;
    weather(&ui);
    let timer = slint::Timer::default();
    let weak = ui.as_weak();
    timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_secs(300),
        move || {
            if let Some(ui) = weak.upgrade() {
                weather(&ui);
            }
        },
    );
    let weak = ui.as_weak();
    ui.on_weather(move || {
        let weak = weak.clone();
        thread::spawn(move || {
            let launched = Command::new("arch-weather")
                .status()
                .is_ok_and(|s| s.success());
            let _ = weak.upgrade_in_event_loop(move |ui| {
                if launched {
                    weather(&ui);
                } else {
                    ui.set_forecast("Could not open Weather".into());
                }
            });
        });
    });
    let (tx, rx) = mpsc::channel::<(NaiveDate, i32, i32)>();
    let weak = ui.as_weak();
    thread::spawn(move || {
        while let Ok(request) = rx.recv() {
            // Collapse rapid page changes while the previous EDS query finishes.
            let (first, count, generation) = rx.try_iter().last().unwrap_or(request);
            let result = query(first, count as u64);
            if weak
                .upgrade_in_event_loop(move |ui| {
                    if generation != ui.get_generation() {
                        return;
                    }
                    let message = match result {
                        Ok(data) => {
                            render(&ui, &data);
                            ui.set_google(data["google"] == true);
                            if data["errors"] == true {
                                "Some calendars unavailable"
                            } else {
                                ""
                            }
                        }
                        Err(error) => {
                            eprintln!("Calendar: {error}");
                            "Calendars unavailable · F5 to retry"
                        }
                    };
                    ui.set_status(message.into());
                })
                .is_err()
            {
                break;
            }
        }
    });
    navigate(&ui, date, false, &tx);
    let weak = ui.as_weak();
    ui.on_navigate(move |days, pages, today, refresh| {
        let ui = weak.unwrap();
        let mut date = if today {
            Local::now().date_naive()
        } else {
            selected(&ui)
        };
        if ui.get_week() {
            date += chrono::Duration::weeks(pages.into());
        } else if pages > 0 {
            date = date + Months::new(1);
        } else if pages < 0 {
            date = date - Months::new(1);
        }
        date += chrono::Duration::days(days.into());
        if (1..=9999).contains(&date.year()) {
            navigate(&ui, date, refresh, &tx);
        }
    });
    let weak = ui.as_weak();
    ui.on_open(move |action| {
        let ui = weak.unwrap();
        let date = selected(&ui);
        let weak = ui.as_weak();
        let action = action.to_string();
        thread::spawn(move || {
            let result = if action == "accounts" {
                Command::new("gnome-online-accounts-gtk").status()
            } else {
                provider()
                    .args(["--open", &date.to_string(), &action])
                    .status()
            };
            if !result.is_ok_and(|status| status.success()) {
                let _ = weak.upgrade_in_event_loop(|ui| {
                    ui.set_status("Could not open GNOME editor".into())
                });
            }
        });
    });
    schedule_midnight(&ui);
    ui.run()?;
    Ok(())
}
