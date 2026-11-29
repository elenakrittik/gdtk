use std::process::{Command, Stdio};

use gdtk_gvm::VersionManager;

use crate::cli::utils::{prompt_local_version, resolve_local_version};

pub struct GodotRunCommand {
    version: Option<String>,
    extra_args: Vec<String>,
}

impl tapcli::Command for GodotRunCommand {
    type Error = anyhow::Error;

    fn parse(parser: &mut tapcli::Parser) -> Result<Self, Self::Error> {
        let mut version = None;
        let mut extra_args = Vec::new();
        let mut end_of_options = false;

        for arg in parser {
            match arg {
                tapcli::Arg::EndOfOptions => end_of_options = true,
                // Everything after `--` is forwarded to Godot untouched.
                tapcli::Arg::Value(value) if end_of_options => extra_args.push(value),
                tapcli::Arg::Value(value) if version.is_none() => version = Some(value),
                other => anyhow::bail!(
                    "Unexpected argument `{other}`. Arguments for Godot must be passed after `--`."
                ),
            }
        }

        Ok(Self {
            version,
            extra_args,
        })
    }

    fn run(self) -> Result<Self::Output, Self::Error> {
        let manager = VersionManager::load()?;
        let version = match &self.version {
            Some(spec) => resolve_local_version(&manager, spec)?,
            None => prompt_local_version(&manager)?,
        };

        let program = version.path().join("godot");

        eprintln!(
            "Running `{}{}`",
            program,
            self.extra_args.iter().fold(String::new(), |mut acc, arg| {
                acc.push(' ');
                acc.push_str(arg.as_str());
                acc
            })
        );

        let mut child = Command::new(program)
            .args(self.extra_args)
            .stdout(Stdio::null())
            .spawn()?;

        child.wait()?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use tapcli::Command;

    use super::*;

    fn parse(args: &[&str]) -> GodotRunCommand {
        let mut parser = tapcli::Parser::from_args(args.iter().map(|arg| (*arg).to_owned()));

        GodotRunCommand::parse(&mut parser).expect("failed to parse valid arguments")
    }

    #[test]
    fn version_is_taken_before_the_separator() {
        let command = parse(&["4.3", "--", "--headless", "res://scene.tscn"]);

        assert_eq!(command.version.as_deref(), Some("4.3"));
        assert_eq!(
            command.extra_args,
            ["--headless".to_owned(), "res://scene.tscn".to_owned()]
        );
    }

    #[test]
    fn godot_arguments_are_only_taken_after_the_separator() {
        let command = parse(&["--", "4.3", "res://scene.tscn"]);

        assert!(command.version.is_none());
        assert_eq!(
            command.extra_args,
            ["4.3".to_owned(), "res://scene.tscn".to_owned()]
        );
    }

    #[test]
    fn godot_arguments_without_the_separator_are_rejected() {
        let mut parser = tapcli::Parser::from_args(["4.3", "res://scene.tscn"].map(str::to_owned));
        assert!(GodotRunCommand::parse(&mut parser).is_err());

        let mut parser = tapcli::Parser::from_args(["--headless".to_owned()]);
        assert!(GodotRunCommand::parse(&mut parser).is_err());
    }
}
