use anyhow::{Context, Result, ensure};
use chrono::{DateTime, Local};
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc,
    thread,
};

slint::slint! {
    #[edition = "1.19"]
    export { QuickLook } from "preview.slint";
    export { Skin } from "skin.slint";
}

fn helper(program: &str) -> Command {
    let mut cmd = Command::new("timeout");
    cmd.args(["-k", "1", "8", program]).env("LC_ALL", "C");
    cmd
}

fn output(cmd: &mut Command) -> Result<Vec<u8>> {
    let result = cmd.output()?;
    ensure!(result.status.success(), "Preview unavailable");
    Ok(result.stdout)
}

fn size(bytes: u64) -> String {
    for (unit, factor) in [("GiB", 1 << 30), ("MiB", 1 << 20), ("KiB", 1 << 10)] {
        if bytes >= factor {
            return format!("{:.1} {unit}", bytes as f64 / factor as f64);
        }
    }
    format!("{bytes} B")
}

#[derive(Clone, Copy)]
enum Media {
    Image,
    Pdf,
    Video,
}

// Both filters write a single bounded raster to stdout; no preview files or caches.
fn raster(bytes: &[u8]) -> Result<SharedPixelBuffer<Rgba8Pixel>> {
    let mut pixels = bytes;
    let mut line = || {
        let end = pixels
            .iter()
            .position(|&b| b == b'\n')
            .context("Missing image header")?;
        let (header, rest) = pixels.split_at(end);
        pixels = &rest[1..];
        std::str::from_utf8(header).context("Invalid header")
    };
    let (w, h, channels) = match line()? {
        "P6" => {
            let (w, h) = line()?.split_once(' ').context("Missing PDF dimensions")?;
            ensure!(line()? == "255");
            (w.parse::<u32>()?, h.parse::<u32>()?, 3)
        }
        "P7" => {
            let w = line()?
                .strip_prefix("WIDTH ")
                .context("Missing width")?
                .parse::<u32>()?;
            let h = line()?
                .strip_prefix("HEIGHT ")
                .context("Missing height")?
                .parse::<u32>()?;
            ensure!(
                line()? == "DEPTH 4"
                    && line()? == "MAXVAL 255"
                    && line()? == "TUPLTYPE RGB_ALPHA"
                    && line()? == "ENDHDR"
            );
            (w, h, 4)
        }
        _ => anyhow::bail!("Invalid raster"),
    };
    ensure!(w > 0 && h > 0 && w <= 1800 && h <= 1800);
    ensure!(
        pixels.len() == (w * h) as usize * channels,
        "Incomplete frame"
    );
    if channels == 4 {
        return Ok(SharedPixelBuffer::clone_from_slice(pixels, w, h));
    }
    let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
    for (rgba, rgb) in buffer
        .make_mut_slice()
        .iter_mut()
        .zip(pixels.chunks_exact(3))
    {
        *rgba = Rgba8Pixel::new(rgb[0], rgb[1], rgb[2], 255);
    }
    Ok(buffer)
}

fn render(path: &Path, media: Media, position: i32) -> Result<SharedPixelBuffer<Rgba8Pixel>> {
    let mut cmd = match media {
        Media::Pdf => {
            let page = (position + 1).to_string();
            let mut cmd = helper("pdftoppm");
            cmd.args(["-f", &page, "-l", &page, "-scale-to", "1800", "-singlefile"])
                .arg(path);
            cmd
        }
        Media::Image | Media::Video => {
            let mut cmd = helper("ffmpeg");
            cmd.args([
                "-nostdin",
                "-v",
                "error",
                "-protocol_whitelist",
                "file",
                "-threads",
                "2",
            ]);
            if position > 0 {
                cmd.args(["-ss", &format!("{}.{:01}", position / 10, position % 10)]);
            }
            cmd.arg("-i").arg(path).args([
                "-map", "0:v:0", "-an", "-sn", "-dn", "-frames:v", "1",
                "-vf", "scale=w='min(1800,iw)':h='min(1400,ih)':force_original_aspect_ratio=decrease:reset_sar=1",
                "-pix_fmt", "rgba", "-c:v", "pam", "-f", "image2pipe", "pipe:1",
            ]);
            cmd
        }
    };
    raster(&output(&mut cmd)?)
}

fn inspect(path: &Path, ui: &slint::Weak<QuickLook>) -> Result<Option<Media>> {
    let stat = path.metadata().context("File unavailable")?;
    let modified = stat
        .modified()
        .map(|t| {
            DateTime::<Local>::from(t)
                .format("Modified %e %b %Y at %H:%M")
                .to_string()
        })
        .unwrap_or_default();
    let mime = if stat.is_file() {
        String::from_utf8(output(
            helper("file").args(["-Lb", "--mime-type", "--"]).arg(path),
        )?)?
        .trim()
        .to_owned()
    } else if stat.is_dir() {
        "Folder".into()
    } else {
        "Special file".into()
    };
    let info = if stat.is_file() {
        format!("{mime}   ·   {}", size(stat.len()))
    } else {
        mime.clone()
    };
    ui.upgrade_in_event_loop(move |ui| {
        ui.set_info(info.into());
        ui.set_modified(modified.into());
    })?;
    if !stat.is_file() {
        return Ok(None);
    }
    if mime == "application/pdf" {
        let info = output(helper("pdfinfo").arg(path))?;
        let pages = String::from_utf8_lossy(&info)
            .lines()
            .find_map(|s| s.strip_prefix("Pages:")?.trim().parse::<i32>().ok())
            .context("Unknown page count")?;
        ensure!(pages > 0);
        ui.upgrade_in_event_loop(move |ui| {
            ui.set_pdf(true);
            ui.set_last(pages - 1);
        })?;
        return Ok(Some(Media::Pdf));
    }
    if mime.starts_with("image/") {
        return Ok(Some(Media::Image));
    }
    if mime.starts_with("video/") || mime == "application/ogg" {
        let probe = output(
            helper("ffprobe")
                .args([
                    "-v",
                    "error",
                    "-protocol_whitelist",
                    "file",
                    "-select_streams",
                    "v:0",
                    "-show_entries",
                    "stream=duration:format=duration",
                    "-of",
                    "json",
                ])
                .arg(path),
        )?;
        let data: serde_json::Value = serde_json::from_slice(&probe)?;
        let duration = [&data["streams"][0], &data["format"]]
            .into_iter()
            .find_map(|v| v["duration"].as_str()?.parse::<f64>().ok())
            .unwrap_or_default();
        // Tenths of a second keep even short clips seekable.
        let last = ((duration * 10.).ceil() as i32 - 1).max(0);
        ui.upgrade_in_event_loop(move |ui| {
            ui.set_video(true);
            ui.set_last(last);
        })?;
        return Ok(Some(Media::Video));
    }
    if mime.starts_with("audio/") {
        return Ok(None);
    }
    if stat.len() == 0 {
        anyhow::bail!("Empty file");
    }
    const LIMIT: u64 = 64 * 1024;
    let mut sample = Vec::with_capacity(stat.len().min(LIMIT) as usize);
    fs::File::open(path)?.take(LIMIT).read_to_end(&mut sample)?;
    let truncated = stat.len() > LIMIT;
    if let Err(e) = std::str::from_utf8(&sample) {
        if !truncated || e.error_len().is_some() {
            return Ok(None);
        }
        sample.truncate(e.valid_up_to());
    }
    let text = String::from_utf8(sample)?;
    if text.chars().any(|c| c.is_control() && !c.is_whitespace()) {
        return Ok(None);
    }
    ui.upgrade_in_event_loop(move |ui| {
        ui.set_document(text.replace('\t', "    ").into());
        ui.set_truncated(truncated);
        ui.set_busy(false);
    })?;
    Ok(None)
}

fn worker(path: PathBuf, ui: slint::Weak<QuickLook>, rx: mpsc::Receiver<i32>) {
    let media = match inspect(&path, &ui) {
        Ok(Some(media)) => media,
        result => {
            let reason = result
                .err()
                .map(|err| err.to_string())
                .unwrap_or_else(|| "No visual preview".into());
            let _ = ui.upgrade_in_event_loop(move |ui| {
                if ui.get_document().is_empty() {
                    ui.set_notice(reason.into());
                }
                ui.set_busy(false);
            });
            return;
        }
    };
    while let Ok(first) = rx.recv() {
        let position = rx.try_iter().last().unwrap_or(first);
        let result = render(&path, media, position);
        if ui
            .upgrade_in_event_loop(move |ui| {
                if ui.get_position() != position {
                    return;
                }
                ui.set_busy(false);
                match result {
                    Ok(pixels) => {
                        ui.set_notice("".into());
                        ui.set_frame(Image::from_rgba8(pixels));
                        ui.set_visible_frame(true);
                    }
                    Err(_) => {
                        ui.set_visible_frame(false);
                        ui.set_notice("Cannot render this preview".into());
                    }
                }
            })
            .is_err()
            || matches!(media, Media::Image)
        {
            break;
        }
    }
}

pub fn run() -> Result<()> {
    let path = std::path::absolute(
        std::env::args_os()
            .nth(2)
            .context("Usage: arch-slint --preview PATH")?,
    )?;
    let ui = QuickLook::new()?;
    let _theme = crate::watch_palette(&ui, |ui, p| {
        let s = ui.global::<Skin>();
        crate::set_palette!(s, p);
    })?;
    ui.set_filename(
        path.file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy()
            .as_ref()
            .into(),
    );
    ui.set_location(path.display().to_string().into());
    let (tx, rx) = mpsc::channel();
    tx.send(0)?;
    ui.on_seek(move |pos| {
        let _ = tx.send(pos);
    });
    let weak = ui.as_weak();
    thread::spawn(move || worker(path, weak, rx));
    ui.run()?;
    Ok(())
}
