use anyhow::{Context, Result, ensure};
use chrono::NaiveDate;
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde_json::{Value, json};
use std::{
    env, fs, io::Write, os::unix::fs::OpenOptionsExt, path::PathBuf, process::Command,
    time::Duration,
};

fn config() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::home().join(".config"))
        .join("arch-desktop/weather.json")
}
fn cache() -> PathBuf {
    env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate::home().join(".cache"))
        .join("arch-desktop/weather.json")
}
fn save(path: PathBuf, value: Value) -> Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)?;
    file.write_all(&serde_json::to_vec(&value)?)?;
    fs::rename(tmp, path)?;
    Ok(())
}
fn fetch(url: &str) -> Result<Value> {
    let output = Command::new("curl")
        .args([
            "-q",
            "-fsS",
            "--connect-timeout",
            "4",
            "--max-time",
            "10",
            "--max-filesize",
            "524288",
            url,
        ])
        .output()?;
    ensure!(output.status.success(), "Open-Meteo unavailable");
    Ok(serde_json::from_slice(&output.stdout)?)
}

#[derive(Clone)]
pub struct City {
    pub name: String,
    pub label: String,
    lat: f64,
    lon: f64,
}
impl City {
    fn parse(v: &Value) -> Option<Self> {
        let name = v["name"].as_str()?;
        let mut label = name.to_owned();
        for key in ["admin1", "country"] {
            if let Some(region) = v[key].as_str().filter(|s| *s != name) {
                label.push_str(", ");
                label.push_str(region);
            }
        }
        Some(Self {
            name: name.into(),
            label: v["label"].as_str().unwrap_or(&label).into(),
            lat: v["latitude"].as_f64()?,
            lon: v["longitude"].as_f64()?,
        })
    }
    pub fn forecast(&self) -> Result<Forecast> {
        let data = fetch(&format!(
            concat!(
                "https://api.open-meteo.com/v1/forecast?latitude={}&longitude={}&timezone=auto&forecast_days=6",
                "&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day",
                "&daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,sunrise,sunset",
                "&hourly=temperature_2m,precipitation_probability,weather_code,is_day"
            ),
            self.lat, self.lon
        ))?;
        let forecast = Forecast::parse(&data).context("Incomplete forecast")?;
        if let Err(error) = save(
            cache(),
            json!({"latitude":self.lat,"longitude":self.lon,"data":data}),
        ) {
            eprintln!("Could not cache weather: {error}");
        }
        Ok(forecast)
    }
    pub fn cached(&self) -> Option<Forecast> {
        let file = fs::File::open(cache()).ok()?;
        let age = file.metadata().ok()?.modified().ok()?.elapsed().ok()?;
        let v: Value = serde_json::from_reader(file).ok()?;
        if v["latitude"].as_f64()? != self.lat || v["longitude"].as_f64()? != self.lon {
            return None;
        }
        let mut forecast = Forecast::parse(&v["data"])?;
        forecast.stale = age >= Duration::from_secs(1800) || forecast.hours.is_empty();
        Some(forecast)
    }
}
pub fn search(query: &str) -> Result<Vec<City>> {
    let q = utf8_percent_encode(query, NON_ALPHANUMERIC);
    let data = fetch(&format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={q}&count=5&language=en"
    ))?;
    Ok(data["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(City::parse)
        .collect())
}

#[derive(Default)]
pub struct Preferences {
    pub city: Option<City>,
    pub imperial: bool,
}
impl Preferences {
    pub fn load() -> Self {
        let data: Value = fs::read(config())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            city: City::parse(&data["city"]),
            imperial: data["imperial"] == true,
        }
    }
    pub fn save(&self) -> Result<()> {
        let city = self
            .city
            .as_ref()
            .map(|c| json!({"name":c.name,"label":c.label,"latitude":c.lat,"longitude":c.lon}));
        save(config(), json!({"city":city,"imperial":self.imperial}))?;
        if self.city.is_none() {
            let _ = fs::remove_file(cache());
        }
        Ok(())
    }
    pub fn temperature(&self, c: f64) -> String {
        if self.imperial {
            format!("{}°F", (c * 1.8 + 32.).round() as i32)
        } else {
            format!("{}°C", c.round() as i32)
        }
    }
}
fn condition(code: &Value) -> Option<&'static str> {
    Some(match code.as_i64()? {
        0 => "Clear",
        1 => "Mostly clear",
        2 => "Partly cloudy",
        3 => "Overcast",
        45 | 48 => "Fog",
        51..=55 => "Drizzle",
        56 | 57 => "Freezing drizzle",
        61..=65 => "Rain",
        66 | 67 => "Freezing rain",
        71..=77 => "Snow",
        80..=82 => "Showers",
        85 | 86 => "Snow showers",
        95..=99 => "Thunderstorms",
        _ => "Unknown",
    })
}
pub struct Day {
    pub date: NaiveDate,
    pub condition: &'static str,
    pub low: f64,
    pub high: f64,
    pub rain: Option<u64>,
}
pub struct Hour {
    pub time: chrono::NaiveDateTime,
    pub temperature: f64,
    pub condition: &'static str,
    pub night: bool,
    pub rain: Option<u64>,
}
pub struct Forecast {
    pub stale: bool,
    pub time: chrono::NaiveDateTime,
    pub temperature: f64,
    pub condition: &'static str,
    pub feels: f64,
    pub humidity: u64,
    pub wind: f64,
    pub days: Vec<Day>,
    pub hours: Vec<Hour>,
    pub night: bool,
    pub sunrise: Option<String>,
    pub sunset: Option<String>,
}
impl Forecast {
    fn parse(data: &Value) -> Option<Self> {
        let c = &data["current"];
        let d = &data["daily"];
        let h = &data["hourly"];
        let hours = h["time"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .filter_map(|(i, t)| {
                Some(Hour {
                    time: chrono::NaiveDateTime::parse_from_str(t.as_str()?, "%Y-%m-%dT%H:%M")
                        .ok()?,
                    temperature: h["temperature_2m"][i].as_f64()?,
                    condition: condition(&h["weather_code"][i])?,
                    night: h["is_day"][i] == 0,
                    rain: h["precipitation_probability"][i].as_u64(),
                })
            })
            .collect();
        let clock = |key: &str| Some(d[key][0].as_str()?.split_once('T')?.1.to_owned());
        let days = (0..6)
            .map(|i: usize| {
                Some(Day {
                    date: d["time"][i].as_str()?.parse().ok()?,
                    condition: condition(&d["weather_code"][i])?,
                    low: d["temperature_2m_min"][i].as_f64()?,
                    high: d["temperature_2m_max"][i].as_f64()?,
                    rain: d["precipitation_probability_max"][i].as_u64(),
                })
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Self {
            stale: false,
            hours,
            night: c["is_day"] == 0,
            sunrise: clock("sunrise"),
            sunset: clock("sunset"),
            time: chrono::NaiveDateTime::parse_from_str(c["time"].as_str()?, "%Y-%m-%dT%H:%M")
                .ok()?,
            temperature: c["temperature_2m"].as_f64()?,
            condition: condition(&c["weather_code"])?,
            feels: c["apparent_temperature"].as_f64()?,
            humidity: c["relative_humidity_2m"].as_u64()?,
            wind: c["wind_speed_10m"].as_f64()?,
            days,
        })
    }
}

// Call on a worker thread so the two launch surfaces can paint stale data first.
pub fn summary(send: impl Fn(String)) {
    let prefs = Preferences::load();
    let Some(city) = &prefs.city else {
        return send("Set up weather".into());
    };
    let describe = |f: &Forecast, prefix: &str| {
        format!(
            "{prefix}{} · {} · {}",
            prefs.temperature(f.temperature),
            f.condition,
            city.name
        )
    };
    let cached = city.cached();
    if let Some(f) = &cached {
        if !f.stale {
            return send(describe(f, ""));
        }
        send(describe(f, "Saved · "));
    }
    match city.forecast() {
        Ok(f) => send(describe(&f, "")),
        Err(_) if cached.is_none() => send("Weather unavailable · Retry".into()),
        Err(_) => (),
    }
}
