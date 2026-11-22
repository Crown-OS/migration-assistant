use iced::advanced::clipboard;
use iced::advanced::renderer::{Headless, Style};
use iced::mouse::Cursor;
use iced::time::Instant;
use iced::{Element, Event, Font, Pixels, Renderer, Settings, Size, window};
use iced_test::Simulator;
use iced_test::futures::futures::executor::block_on;
use iced_test::runtime::{UserInterface, user_interface};
use migration_theme::{FONT, INTER, theme, window_background};
use migration_util::bytes::GIB;
use std::borrow::Cow;
use std::path::Path;

use crate::geometry::ResizeBounds;
use crate::layout::HEIGHT;
use crate::partition_editor;

pub const WIDTH: f32 = 928.0;

pub const DESIGN: ResizeBounds = ResizeBounds {
    total: 476 * GIB,
    used: 182 * GIB,
    min: 253 * GIB / 10,
    max: 274 * GIB,
    borrowed: 2 * GIB,
    step: GIB,
};

const ON_THE_ESP: ResizeBounds = ResizeBounds {
    borrowed: 0,
    ..DESIGN
};

fn editor<'a>(bounds: ResizeBounds, allocation: u64) -> Element<'a, ()> {
    partition_editor(bounds, allocation, |_| ())
}

/// The frame as raw RGBA at one pixel per logical pixel.
pub fn render_rgba(bounds: ResizeBounds, allocation: u64) -> Vec<u8> {
    let size = Size::new(WIDTH, HEIGHT);
    let mut renderer = block_on(<Renderer as Headless>::new(
        Font::DEFAULT,
        Pixels(16.0),
        None,
    ))
    .expect("headless renderer");
    let mut interface = UserInterface::build(
        editor(bounds, allocation),
        size,
        user_interface::Cache::default(),
        &mut renderer,
    );
    let _ = interface.update(
        &[Event::Window(
            window::Event::RedrawRequested(Instant::now()),
        )],
        Cursor::Unavailable,
        &mut renderer,
        &mut clipboard::Null,
        &mut Vec::new(),
    );
    let theme = theme();
    interface.draw(
        &mut renderer,
        &theme,
        &Style {
            text_color: theme.palette().text,
        },
        Cursor::Unavailable,
    );
    renderer.screenshot(
        Size::new(WIDTH as u32, HEIGHT as u32),
        1.0,
        window_background(),
    )
}

/// Renders the editor to `<directory>/<name>-<renderer>.png`, replacing any earlier frame.
pub fn save_png(directory: &Path, name: &str, bounds: ResizeBounds, allocation: u64) {
    for renderer in ["wgpu", "tiny-skia"] {
        let _ = std::fs::remove_file(directory.join(format!("{name}-{renderer}.png")));
    }
    let settings = Settings {
        fonts: vec![Cow::Borrowed(INTER)],
        default_font: FONT,
        ..Settings::default()
    };
    let mut simulator = Simulator::with_size(
        settings,
        Size::new(WIDTH, HEIGHT),
        editor(bounds, allocation),
    );
    let snapshot = simulator.snapshot(&theme()).expect("snapshot renders");
    assert!(
        snapshot
            .matches_image(directory.join(name))
            .expect("snapshot PNG is written")
    );
}

fn render_to_png(variant: &str, bounds: ResizeBounds, allocation: u64) {
    let directory =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/snapshots/partition-editor");
    save_png(&directory, variant, bounds, allocation);
}

#[test]
fn recommended_renders() {
    render_to_png("recommended", DESIGN, 137 * GIB);
}

#[test]
fn custom_renders() {
    render_to_png("custom", DESIGN, 200 * GIB);
}

#[test]
fn minimum_renders() {
    render_to_png("minimum", DESIGN, DESIGN.min);
}

#[test]
fn maximum_renders() {
    render_to_png("maximum", ON_THE_ESP, ON_THE_ESP.max);
}
