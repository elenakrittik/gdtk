use std::{
    env::consts::EXE_SUFFIX,
    fs::File,
    io::{Read, Seek},
};

use cliui::{Action, Prompt, StateDisplay};
use gdtk_gvm::{
    online::{fetch_version_assets, fetch_versions},
    types::LocalVersion,
    utils::pick_asset,
    version::OnlineVersion,
};
use gdtk_paths::camino::{Utf8Path, Utf8PathBuf};

use super::symlink_default_version;
use crate::cli::{unknown, utils::resolve_online_version};

pub struct GodotInstallCommand {
    version: Option<String>,
    mono: bool,
}

impl tapcli::Command for GodotInstallCommand {
    type Error = anyhow::Error;

    fn parse(parser: &mut tapcli::Parser) -> Result<Self, Self::Error> {
        let mut version = None;
        let mut mono = false;

        for arg in parser {
            match arg {
                tapcli::Arg::Value(value) if version.is_none() => version = Some(value),
                tapcli::Arg::Long(ref name) if name == "mono" => mono = true,
                tapcli::Arg::Short('m') => mono = true,
                tapcli::Arg::EndOfOptions => {}
                other => unknown!(other),
            }
        }

        Ok(Self { version, mono })
    }

    fn run(self) -> Result<Self::Output, Self::Error> {
        let mut manager = gdtk_gvm::VersionManager::load()?;

        let (version, mono) = match &self.version {
            Some(spec) => (resolve_online_version(spec)?, self.mono),
            None => prompt_for_version(self.mono)?,
        };

        let target_dir = format!("{}{}", version.name(), if mono { "-mono" } else { "" });
        let target_dir = gdtk_paths::godots_path()?.join(&target_dir);

        if manager.get_version(version.name(), mono).is_some() {
            anyhow::bail!("Godot {} is already installed.", version.name());
        }

        let assets = fetch_version_assets(version.name())?;
        let asset = pick_asset(&assets, mono)
            .expect("Couldn't find a Godot build for current OS/arch pair.");

        let mut status = spinoff::Spinner::new(
            spinoff::spinners::Dots2,
            "Preparing..",
            spinoff::Color::Cyan,
        );

        let resp = ureq::get(&asset.download_url.0).call()?;

        let content = download(resp, &mut status)?;

        let mut source = std::io::Cursor::new(content);

        status.update_text("Extracting..");

        extract_godot(&mut source, &target_dir, mono)?;

        status.update_text("Setting up..");

        // Enable self-contained mode.
        std::fs::File::create(target_dir.join("._sc_"))?;

        if manager.is_empty() {
            symlink_default_version(&target_dir)?;
        }

        manager.add_version(LocalVersion {
            name: version.name().to_owned(),
            path: target_dir.into_string(),
            mono,
        });

        manager.save()?;

        status.success(&format!("Installed Godot {}!", version.display(&mono)));

        Ok(())
    }
}

// 16KB at a time
const BYTES_AT_A_TIME: usize = 1024 * 16;
// most godot version don't exceed 100MB, so
// this should help avoid spontaneous allocations
const PREALLOCATION_SIZE: usize = 1024 * 1024 * 100;

fn download(
    resp: ureq::http::Response<ureq::Body>,
    status: &mut spinoff::Spinner,
) -> anyhow::Result<Vec<u8>> {
    let total = resp
        .headers()
        .get(ureq::http::header::CONTENT_LENGTH)
        .map(|v| v.to_str())
        .unwrap()?
        .parse::<usize>()? as f64;

    let mut percentage = 0;
    let mut reader = resp.into_body().into_reader();
    let mut chunk = [0u8; BYTES_AT_A_TIME];
    let mut output = Vec::with_capacity(PREALLOCATION_SIZE);

    while let Ok(bytes_read) = reader.read(&mut chunk) {
        let new_percentage = ((output.len() as f64 / total) * 100.) as usize;

        if new_percentage != percentage {
            percentage = new_percentage;
            status.update_text(format!("Downloading.. {}%", percentage));
        }

        if bytes_read == 0 {
            break;
        }

        output.extend_from_slice(&chunk[..bytes_read]);
    }

    status.update_text("Download complete!");

    Ok(output)
}

fn extract_godot(
    source: impl Read + Seek,
    target_dir: &Utf8Path,
    unwrap_top_dir: bool,
) -> anyhow::Result<()> {
    let _ = gdtk_paths::ensure_dir_exists(target_dir)?;

    let mut archive = zip::ZipArchive::new(source)?;

    for n in 0..archive.len() {
        let mut entry = archive.by_index(n)?;

        let entry_path = entry.enclosed_name().map(Utf8PathBuf::try_from).unwrap()?;
        let entry_path = normalize_entry_path(entry_path, unwrap_top_dir);

        // "hey PathBuf can you join "./somepath/" and "hello\world"" - "sure thing, tho slashes are your problem, sucks to suck"
        // explanation: PathBuf apparently does not even normalize slashes when joining. therefore we do the stupid thing.
        let mut full = target_dir.to_owned();

        full.extend(entry_path.components());

        if entry.is_dir() {
            std::fs::create_dir_all(&full)?;
            continue;
        }

        let mut entry_target = File::create(&full)?;

        std::io::copy(&mut entry, &mut entry_target)?;
    }

    Ok(())
}

fn normalize_entry_path(path: Utf8PathBuf, unwrap_top_dir: bool) -> Utf8PathBuf {
    let path = if unwrap_top_dir {
        let mut c = path.components();
        c.next();
        c.as_path().to_owned()
    } else {
        path
    };

    // if it is a top-level entry
    if path.components().count() == 1 {
        let is_godot = path.as_str().contains("Godot_v");
        let is_console = path.as_str().contains("console");

        if is_godot && is_console {
            Utf8PathBuf::from(format!("godot_console{}", EXE_SUFFIX))
        } else if is_godot && !is_console {
            Utf8PathBuf::from(format!("godot{}", EXE_SUFFIX))
        } else {
            path
        }
    } else {
        path
    }
}

const TOGGLE_MONO_KEY: cliui::Key = cliui::Key::Char('m');
const TOGGLE_MONO_DESC: &str = "Install the mono variant?";

fn prompt_for_version(mono: bool) -> anyhow::Result<(OnlineVersion, bool)> {
    let available_versions = fetch_versions()?;

    let (version, mono) = Prompt::builder()
        .with_question("Select version")
        .with_state(mono)
        .with_items(available_versions)
        .with_action(
            TOGGLE_MONO_KEY,
            Action {
                description: TOGGLE_MONO_DESC,
                callback: |prompt| {
                    *prompt.state_mut() = !prompt.state();

                    Ok(())
                },
            },
        )
        .allow_esc(false)
        .build()
        .interact()?;

    Ok((version.unwrap(), mono))
}
