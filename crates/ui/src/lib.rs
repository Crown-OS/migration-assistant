//! The wizard: five steps in an Iced window. The only question asked is how much room
//! CrownOS gets; account details are collected on the Linux side.

mod effect;
mod footer;
mod install;
mod layout;
mod message;
mod payload;
mod screens;
mod state;
mod update;
mod view;

#[doc(hidden)]
pub mod scenarios;

use std::path::Path;

use iced::{Size, Task, window};
use migration_platform::Platform;
use migration_theme::spacing::{WINDOW_HEIGHT, WINDOW_MIN_HEIGHT, WINDOW_MIN_WIDTH, WINDOW_WIDTH};
use migration_theme::{FONT, INTER, theme};
use migration_util::APP_NAME;

pub use effect::Effect;
pub use message::Message;
pub use state::{AppState, Failure, InstallProgress, Screen};
pub use update::{transition, update};
pub use view::view;

/// Surveys the machine, then runs the wizard until its window closes. `payload` is an
/// extracted CrownOS tree or `.iso`; without it the default locations are searched.
pub fn run<P: Platform + 'static>(payload: Option<&Path>) -> iced::Result {
    let (_mounted_image, source) = payload::locate::<P>(payload);
    let source = source.map_err(|error| format!("{error:#}"));
    let boot = move || (AppState::<P>::surveyed(source.clone()), Task::none());
    iced::application(boot, update::<P>, view::<P>)
        .theme(|_: &AppState<P>| theme())
        .font(INTER)
        .default_font(FONT)
        .window(window::Settings {
            size: Size::new(WINDOW_WIDTH, WINDOW_HEIGHT),
            min_size: Some(Size::new(WINDOW_MIN_WIDTH, WINDOW_MIN_HEIGHT)),
            ..window::Settings::default()
        })
        .title(APP_NAME)
        .run()
}
