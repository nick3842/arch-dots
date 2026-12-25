use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use slint::{ComponentHandle, Model, VecModel};
use std::{collections::BTreeMap, process::Command, rc::Rc, thread};

slint::slint! {
    #[edition = "1.19"]
    export { Updates, Source, Upgrade } from "updates.slint";
    export { Skin } from "skin.slint";
}

// Like checkupdates, refresh a private sync database, never the system one.
const ARCH: &str = r#"
if command -v checkupdates >/dev/null; then
    checkupdates && exit 0
    rc=$?
    [[ $rc == 2 ]] && exit 0
    exit "$rc"
fi
set -e
db=$(mktemp -d)
trap 'rm -rf -- "$db"' EXIT
system=$(pacman-conf DBPath)
ln -s -- "$system/local" "$db/local"
fakeroot -- pacman -Sy --dbpath "$db" --logfile /dev/null >/dev/null
pacman -Qu --dbpath "$db" --color never || [[ $? == 1 ]]
"#;

fn output(program: &str, args: &[&str]) -> Result<String> {
    let out = Command::new("timeout")
        .args(["90s", program])
        .args(args)
        .env("LC_ALL", "C")
        .output()?;
    let err = String::from_utf8_lossy(&out.stderr);
    if out.status.code() == Some(124) {
        bail!("{program} timed out. Check your connection and refresh.");
    }
    if !out.status.success()
        || err.lines().any(|l| {
            l.starts_with("error:") || l.starts_with("Warning:") || l.starts_with("warning: Failed")
        })
    {
        bail!(
            "{}",
            err.lines()
                .find(|l| !l.is_empty())
                .map(str::to_owned)
                .unwrap_or_else(|| format!("{program}: {}", out.status))
        );
    }
    Ok(String::from_utf8(out.stdout)?)
}

type Rows = Vec<(String, String)>;

fn check(index: usize) -> Result<Rows> {
    let mut rows = vec![];
    match index {
        0 => {
            for line in output("bash", &["-c", ARCH])?.lines() {
                let (name, versions) =
                    line.split_once(' ').context("Unexpected pacman response")?;
                rows.push((name.into(), versions.replace(" -> ", "  →  ")));
            }
        }
        1 => {
            // Only send foreign package names; local builds may not exist on the AUR.
            let local = output("bash", &["-c", "pacman -Qm --color never || [[ $? == 1 ]]"])?;
            let packages: BTreeMap<_, _> =
                local.lines().filter_map(|l| l.split_once(' ')).collect();
            for batch in packages.keys().collect::<Vec<_>>().chunks(50) {
                let mut args = vec![
                    "-q",
                    "-fsSG",
                    "--max-time",
                    "30",
                    "https://aur.archlinux.org/rpc/v5/info",
                ];
                let params: Vec<_> = batch
                    .iter()
                    .map(|name| format!("arg%5B%5D={name}"))
                    .collect();
                for param in &params {
                    args.extend(["--data-urlencode", param.as_str()]);
                }
                let response: Value = serde_json::from_str(&output("curl", &args)?)?;
                let results = response["results"]
                    .as_array()
                    .context("Invalid AUR response")?;
                ensure!(
                    response["type"] == "multiinfo",
                    "AUR: {}",
                    response["error"]
                );
                for item in results {
                    let name = item["Name"].as_str().context("Missing AUR name")?;
                    let new = item["Version"].as_str().context("Missing AUR version")?;
                    let old = packages.get(name).context("Unexpected AUR package")?;
                    if output("vercmp", &[new, old])?.trim().parse::<i32>()? > 0 {
                        rows.push((name.into(), format!("{old}  →  {new}")));
                    }
                }
            }
            rows.sort_unstable();
        }
        _ => {
            for line in output(
                "flatpak",
                &["remote-ls", "--updates", "--columns=ref:f,version,origin"],
            )?
            .lines()
            {
                let mut cols = line.split('\t');
                let name = cols.next().unwrap();
                let version = cols.next().unwrap_or_default();
                let origin = cols.next().unwrap_or_default();
                rows.push((name.into(), format!("{version}  {origin}").trim().into()));
            }
        }
    }
    Ok(rows)
}

// Static shell program; only the selected source index crosses into the terminal.
const INSTALL: &str = r#"
confirm() { read -r -p "$1 [y/N] " answer && [[ $answer == y || $answer == Y ]]; }
install() {
    case $1 in
        0) confirm 'Run a full Arch system upgrade?' && sudo pacman -Syu ;;
        1) echo 'AUR builds run community code as your user. Review changes before building.'
           if command -v paru >/dev/null; then
               confirm 'Upgrade Arch and AUR with paru?' && paru -Syu
           elif command -v yay >/dev/null; then
               confirm 'Upgrade Arch and AUR with yay?' && yay -Syu
           else
               confirm 'No helper found. Upgrade Arch, then review and build yay from the AUR?' || return 1
               sudo pacman -Syu --needed base-devel git || return 1
               dir=$(mktemp -d) || return 1
               trap 'rm -rf -- "$dir"' EXIT
               git clone --depth 1 https://aur.archlinux.org/yay.git "$dir/yay" && cd "$dir/yay" || return 1
               git --no-pager show --no-color HEAD | cat -v
               confirm 'Trust this build and install yay?' && makepkg -si && confirm 'Run yay -Syu?' && yay -Syu
           fi ;;
        2) confirm 'Update all Flatpak applications and runtimes?' && flatpak update ;;
    esac
}
install "$1"
rc=$?
if ((rc)); then echo 'Update cancelled or failed.'; else echo 'Update command finished.'; fi
read -r -p 'Press Enter to close and refresh.'
exit "$rc"
"#;

fn refresh(ui: &Updates, sources: &Rc<VecModel<Source>>) {
    ui.set_pending(if ui.get_include_aur() { 3 } else { 2 });
    for index in 0..3 {
        if index == 1 && !ui.get_include_aur() {
            continue;
        }
        sources.set_row_data(
            index,
            Source {
                checking: true,
                ..Default::default()
            },
        );
        let weak = ui.as_weak();
        thread::spawn(move || {
            let result = check(index);
            let _ = weak.upgrade_in_event_loop(move |ui| {
                let mut source = Source::default();
                match result {
                    Ok(rows) => {
                        source.rows = Rc::new(VecModel::from(
                            rows.into_iter()
                                .map(|(name, detail)| Upgrade {
                                    name: name.into(),
                                    detail: detail.into(),
                                })
                                .collect::<Vec<_>>(),
                        ))
                        .into()
                    }
                    Err(e) => source.error = format!("{e:#}").into(),
                }
                ui.get_sources().set_row_data(index, source);
                ui.set_pending(ui.get_pending() - 1);
            });
        });
    }
}

pub fn run() -> Result<()> {
    let ui = Updates::new()?;
    let _theme = crate::watch_palette(&ui, |ui, p| {
        let s = ui.global::<Skin>();
        crate::set_palette!(s, p);
    })?;
    let sources = Rc::new(VecModel::from(vec![Source::default(); 3]));
    ui.set_sources(sources.clone().into());
    refresh(&ui, &sources);
    let weak = ui.as_weak();
    ui.on_refresh(move || {
        let ui = weak.unwrap();
        ui.set_notice(Default::default());
        refresh(&ui, &sources);
    });
    let weak = ui.as_weak();
    ui.on_install(move |index| {
        let ui = weak.unwrap();
        ui.set_installing(true);
        let weak = ui.as_weak();
        thread::spawn(move || {
            let result = Command::new("foot")
                .args([
                    "-T",
                    "Update Manager",
                    "bash",
                    "-c",
                    INSTALL,
                    "updates",
                    &index.to_string(),
                ])
                .status();
            let _ = weak.upgrade_in_event_loop(move |ui| {
                ui.set_installing(false);
                ui.invoke_refresh();
                match result {
                    Err(e) => ui.set_notice(format!("Cannot launch foot: {e}").into()),
                    Ok(rc) if !rc.success() => ui.set_notice(
                        "Update cancelled or failed. Check terminal output on retry.".into(),
                    ),
                    _ => (),
                }
            });
        });
    });
    ui.run()?;
    Ok(())
}
