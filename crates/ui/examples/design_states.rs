//! Renders every Figma design state of the wizard to `<out-dir>/<frame>-<renderer>.png`.
//!
//! `cargo run -p migration-ui --example design_states -- <out-dir>`

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use iced::{Settings, Size};
use iced_test::Simulator;
use migration_theme::spacing::{WINDOW_HEIGHT, WINDOW_WIDTH};
use migration_theme::{FONT, INTER, theme};
use migration_ui::{AppState, scenarios, view};

const RENDERERS: [&str; 2] = ["wgpu", "tiny-skia"];

fn main() -> Result<()> {
    let directory: PathBuf = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .context("usage: design_states <out-dir>")?;
    std::fs::create_dir_all(&directory)
        .with_context(|| format!("could not create {}", directory.display()))?;
    for (name, state) in scenarios::all::<()>() {
        let written = render(&directory, name, &state)?;
        println!("{}", written.display());
    }
    Ok(())
}

fn rendered_paths<'a>(directory: &'a Path, name: &'a str) -> impl Iterator<Item = PathBuf> + 'a {
    RENDERERS
        .into_iter()
        .map(move |renderer| directory.join(format!("{name}-{renderer}.png")))
}

fn render(directory: &Path, name: &str, state: &AppState<()>) -> Result<PathBuf> {
    for stale in rendered_paths(directory, name) {
        let _ = std::fs::remove_file(stale);
    }
    let settings = Settings {
        fonts: vec![Cow::Borrowed(INTER)],
        default_font: FONT,
        ..Settings::default()
    };
    let mut simulator = Simulator::with_size(
        settings,
        Size::new(WINDOW_WIDTH, WINDOW_HEIGHT),
        view(state),
    );
    simulator
        .snapshot(&theme())
        .with_context(|| format!("{name} did not render"))?
        .matches_image(directory.join(name))
        .with_context(|| format!("{name} could not be written"))?;
    rendered_paths(directory, name)
        .find(|path| path.is_file())
        .with_context(|| format!("{name} produced no image"))
}
