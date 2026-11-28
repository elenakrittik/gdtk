#![deny(clippy::disallowed_types)]
#![feature(decl_macro)]

use tapcli::Command;

use crate::utils::setup_tracing;

pub mod cli;
pub mod utils;

fn main() -> anyhow::Result<()> {
    let cli = crate::cli::Cli::from_env()?;

    setup_tracing(&cli)?;

    cli.run()
}
