use gdtk_gvm::VersionManager;

use crate::cli::{
    godot::symlink_default_version,
    utils::{ParserExt, prompt_local_version, resolve_local_version},
};

pub struct GodotDefaultCommand {
    version: Option<String>,
}

impl tapcli::Command for GodotDefaultCommand {
    type Error = anyhow::Error;

    fn parse(parser: &mut tapcli::Parser) -> Result<Self, Self::Error> {
        Ok(Self {
            version: parser.next_value_maybe()?,
        })
    }

    fn run(self) -> Result<Self::Output, Self::Error> {
        let manager = VersionManager::load()?;

        if manager.is_empty() {
            eprintln!("No versions installed. Install one by running `gdtk godot install`.");
            return Ok(());
        }

        let version = match &self.version {
            Some(spec) => resolve_local_version(&manager, spec)?,
            None => prompt_local_version(&manager)?,
        };

        symlink_default_version(&version.path())?;

        eprintln!("Version {} set as default!", version);

        Ok(())
    }
}
