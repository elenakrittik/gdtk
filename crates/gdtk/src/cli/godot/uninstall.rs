use gdtk_gvm::VersionManager;

use crate::cli::utils::{ParserExt, prompt_local_version, resolve_local_version};

pub struct GodotUninstallCommand {
    version: Option<String>,
}

impl tapcli::Command for GodotUninstallCommand {
    type Error = anyhow::Error;

    fn parse(parser: &mut tapcli::Parser) -> Result<Self, Self::Error> {
        Ok(Self {
            version: parser.next_value_maybe()?,
        })
    }

    fn run(self) -> Result<Self::Output, Self::Error> {
        let mut manager = VersionManager::load()?;

        if manager.is_empty() {
            eprintln!("No versions installed.");
            return Ok(());
        }

        let version = match &self.version {
            Some(spec) => resolve_local_version(&manager, spec)?.clone(),
            None => prompt_local_version(&manager)?.clone(),
        };

        let Some(previous) = manager.remove_version(&version.name, version.mono) else {
            anyhow::bail!("Godot {} isn't installed.", &version)
        };

        std::fs::remove_dir_all(previous.path)?;

        manager.save()?;

        println!("Godot {} uninstalled!", &version);

        Ok(())
    }
}
