//! Renders every wizard state offscreen, in light and dark, to PNG plus a JSON layout dump.
//!
//! The binary crate has no library target, so its modules are compiled in here by path.
//! Nothing that touches the machine runs: states are built as plain values and the install
//! task is never mounted.
//!
//! `cargo run --example design_states -- <output-dir>`

#![allow(dead_code, unused_imports)]

#[path = "../../src/app/mod.rs"]
mod app;
#[path = "../../src/disk/mod.rs"]
mod disk;
#[path = "../../src/nvram/mod.rs"]
mod nvram;
#[path = "../../src/oobe.rs"]
mod oobe;
#[path = "../../src/payload/mod.rs"]
mod payload;
#[path = "../../src/platform/mod.rs"]
mod platform;
#[path = "../../src/preflight/mod.rs"]
mod preflight;
#[path = "../../src/staging/mod.rs"]
mod staging;
#[path = "../../src/util/mod.rs"]
mod util;

mod ui;

mod capture;
mod lines;
mod scenarios;

use std::path::PathBuf;

use anyhow::{Context as _, Result};
use crownuikit::config::{Theme, set_theme_immediately};

pub const APP_NAME: &str = "Migration Assistant";

fn main() -> Result<()> {
    let output = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .context("usage: design_states <output-dir>")?;
    std::fs::create_dir_all(&output)?;
    let payload = scenarios::stage_payload(&output)?;

    for (mode, theme) in [("light", Theme::light()), ("dark", Theme::dark())] {
        set_theme_immediately(theme);
        capture::write_palette(&output.join(format!("palette.{mode}.txt")), &theme)?;
        for scenario in scenarios::all(&payload)? {
            let stem = format!("{}.{mode}", scenario.slug);
            capture::capture(scenario.state, &output, &stem)
                .with_context(|| format!("capturing {stem}"))?;
            println!("{stem}");
        }
    }
    Ok(())
}
