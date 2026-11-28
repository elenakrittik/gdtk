//! Good-looking prompts and whatnot for your command-line applications.

#![feature(type_changing_struct_update, min_specialization)]

pub use crate::display::StateDisplay;
pub use crate::error::{Error, Result};
pub use crate::prompt::{Action, Key, Prompt};

mod display;
mod error;
mod prompt;
