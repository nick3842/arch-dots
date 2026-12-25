//! Short-lived layer surface. Hardware repeats update the existing overlay,
//! never creating keyboard focus or a normally managed Hyprland window.
use anyhow::{Context, Result, ensure};
use slint::{
    ComponentHandle,
    platform::{
        self,
        software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType},
    },
};
use std::{
    env, fs,
    io::{ErrorKind, Write},
    os::{fd::AsFd, unix::net::UnixDatagram},
    path::PathBuf,
    process::Command,
    rc::Rc,
    time::Duration,
};
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_buffer, wl_compositor, wl_region, wl_registry, wl_shm, wl_shm_pool, wl_surface},
};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1 as shell, zwlr_layer_surface_v1 as layer,
};

slint::slint! {
    #[edition = "1.19"]
    export { Indicator } from "osd.slint";
    export { Skin } from "skin.slint";
}

const WIDTH: i32 = 316;
const HEIGHT: i32 = 66;
const DEVICES: [&str; 4] = ["volume", "mic", "display", "keyboard"];

fn reading(index: usize) -> Result<(i32, bool)> {
    if index < 2 {
        let device = ["@DEFAULT_AUDIO_SINK@", "@DEFAULT_AUDIO_SOURCE@"][index];
        let out = Command::new("wpctl")
            .env("LC_ALL", "C")
            .args(["get-volume", device])
            .output()?;
        ensure!(out.status.success(), "Cannot read {device}");
        let text = std::str::from_utf8(&out.stdout)?;
        let level = text
            .split_whitespace()
            .nth(1)
            .context("No audio level")?
            .parse::<f32>()?;
        return Ok(((level * 100.).round() as i32, text.contains("[MUTED]")));
    }
    let device = if index == 2 {
        "/sys/class/backlight/apple-panel-bl"
    } else {
        "/sys/class/leds/kbd_backlight"
    };
    let read = |field: &str| -> Result<f32> {
        Ok(fs::read_to_string(format!("{device}/{field}"))?
            .trim()
            .parse()?)
    };
    Ok((
        (100. * read("brightness")? / read("max_brightness")?).round() as i32,
        false,
    ))
}

struct Backend(Rc<MinimalSoftwareWindow>);
impl platform::Platform for Backend {
    fn create_window_adapter(
        &self,
    ) -> Result<Rc<dyn platform::WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

#[derive(Default)]
struct Surface {
    ready: bool,
    closed: bool,
}
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Surface {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
impl Dispatch<layer::ZwlrLayerSurfaceV1, ()> for Surface {
    fn event(
        state: &mut Self,
        layer: &layer::ZwlrLayerSurfaceV1,
        event: layer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            layer::Event::Configure { serial, .. } => {
                layer.ack_configure(serial);
                state.ready = true;
            }
            layer::Event::Closed => state.closed = true,
            _ => {}
        }
    }
}
delegate_noop!(Surface: ignore wl_compositor::WlCompositor);
delegate_noop!(Surface: ignore wl_region::WlRegion);
delegate_noop!(Surface: ignore wl_surface::WlSurface);
delegate_noop!(Surface: ignore wl_shm::WlShm);
delegate_noop!(Surface: ignore wl_shm_pool::WlShmPool);
delegate_noop!(Surface: ignore wl_buffer::WlBuffer);
delegate_noop!(Surface: ignore shell::ZwlrLayerShellV1);

pub fn run() -> Result<()> {
    let name = env::args()
        .nth(2)
        .context("Expected volume, mic, display or keyboard")?;
    let mut index = DEVICES
        .iter()
        .position(|s| *s == name)
        .context("Unknown indicator")?;
    let runtime =
        PathBuf::from(env::var_os("XDG_RUNTIME_DIR").context("Missing session directory")?);
    let path = runtime.join("arch-osd.sock");
    let lock = fs::File::create(runtime.join("arch-osd.lock"))?;
    // Serialize bind and shutdown, including recovery from a killed process.
    lock.lock()?;
    let sender = UnixDatagram::unbound()?;
    match sender.send_to(&[index as u8], &path) {
        Ok(_) => return Ok(()),
        Err(e) if e.kind() == ErrorKind::ConnectionRefused => fs::remove_file(&path)?,
        Err(e) if e.kind() == ErrorKind::NotFound => (),
        Err(e) => return Err(e.into()),
    }
    let events = UnixDatagram::bind(&path)?;
    lock.unlock()?;
    events.set_read_timeout(Some(Duration::from_millis(1250)))?;
    let connection = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<Surface>(&connection)?;
    let q = queue.handle();
    let compositor: wl_compositor::WlCompositor = globals.bind(&q, 3..=4, ())?;
    let shm: wl_shm::WlShm = globals.bind(&q, 1..=1, ())?;
    let shell: shell::ZwlrLayerShellV1 = globals.bind(&q, 1..=4, ())?;
    let surface = compositor.create_surface(&q, ());
    let empty = compositor.create_region(&q, ());
    surface.set_input_region(Some(&empty));
    empty.destroy();
    let layer = shell.get_layer_surface(
        &surface,
        None,
        shell::Layer::Overlay,
        "arch-osd".into(),
        &q,
        (),
    );
    layer.set_keyboard_interactivity(layer::KeyboardInteractivity::None);
    layer.set_anchor(layer::Anchor::Bottom);
    layer.set_margin(0, 0, 86, 0);
    layer.set_size(WIDTH as u32, HEIGHT as u32);
    // Render at Retina resolution even before the first output-enter event.
    surface.set_buffer_scale(2);
    surface.commit();
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    platform::set_platform(Box::new(Backend(window.clone())))?;
    let ui = Indicator::new()?;
    window.dispatch_event(platform::WindowEvent::ScaleFactorChanged { scale_factor: 2. });
    window.set_size(slint::PhysicalSize::new(
        (WIDTH * 2) as _,
        (HEIGHT * 2) as _,
    ));
    ui.show()?;
    let mut state = Surface::default();
    while !state.ready && !state.closed {
        queue.blocking_dispatch(&mut state)?;
    }
    let mut pixels = vec![PremultipliedRgbaColor::default(); (WIDTH * HEIGHT * 4) as usize];
    while !state.closed {
        let (level, muted) = reading(index)?;
        crate::set_palette!(ui.global::<Skin>(), arch_desktop::Palette::load()?);
        ui.set_device(index as _);
        ui.set_level(level);
        ui.set_muted(muted);
        window.request_redraw();
        window.draw_if_needed(|renderer| {
            renderer.render(&mut pixels, (WIDTH * 2) as usize);
        });
        for p in &mut pixels {
            std::mem::swap(&mut p.red, &mut p.blue);
        }
        let mut file = fs::File::from(rustix::fs::memfd_create(
            "arch-osd",
            rustix::fs::MemfdFlags::CLOEXEC,
        )?);
        file.write_all(bytemuck::cast_slice(&pixels))?;
        let pool = shm.create_pool(file.as_fd(), (pixels.len() * 4) as _, &q, ());
        let buffer = pool.create_buffer(
            0,
            WIDTH * 2,
            HEIGHT * 2,
            WIDTH * 8,
            wl_shm::Format::Argb8888,
            &q,
            (),
        );
        pool.destroy();
        surface.attach(Some(&buffer), 0, 0);
        surface.damage(0, 0, WIDTH, HEIGHT);
        surface.commit();
        buffer.destroy();
        queue.roundtrip(&mut state)?;
        let mut msg = [0];
        match events.recv(&mut msg) {
            Ok(_) => (),
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                lock.lock()?;
                events.set_nonblocking(true)?;
                match events.recv(&mut msg) {
                    Err(e) if e.kind() == ErrorKind::WouldBlock => {
                        fs::remove_file(&path)?;
                        break;
                    }
                    Err(e) => return Err(e.into()),
                    Ok(_) => {
                        events.set_nonblocking(false)?;
                        lock.unlock()?;
                    }
                }
            }
            Err(e) => return Err(e.into()),
        }
        index = usize::from(msg[0]).min(DEVICES.len() - 1);
    }
    Ok(())
}
