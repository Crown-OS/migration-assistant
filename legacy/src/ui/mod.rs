//! The wizard: five steps rendered through `crownuikit`'s wizard chrome. The only question
//! asked is how much room CrownOS gets; account details are collected on the Linux side.

mod footer;
mod screens;
mod state;
mod style;
mod task;
mod widgets;

use crownuikit::config::{load_appearance, themed};
use crownuikit::layouts::wizard::wizard;
use crownuikit::util::inter_font;
use xilem::core::fork;
use xilem::dpi::LogicalSize;
use xilem::{EventLoop, WindowView, Xilem};

use crate::APP_NAME;
use state::{AppState, Screen};

const MIN_WINDOW_SIZE: LogicalSize<f64> = LogicalSize::new(760.0, 580.0);

pub fn run() -> Result<(), winit::error::EventLoopError> {
    load_appearance();
    Xilem::new(AppState::new(), app_logic)
        .with_font(inter_font())
        .run_in(EventLoop::with_user_event())
}

fn app_logic(state: &mut AppState) -> impl Iterator<Item = WindowView<AppState>> + use<> {
    let frame = wizard(
        Screen::STEPS,
        state.screen.rail_index(),
        screens::body(state),
        footer::footer(state),
    );
    let install = state
        .plan
        .clone()
        .zip(state.payload.clone())
        .filter(|_| state.screen == Screen::Working)
        .map(|(plan, payload)| task::install(plan, payload));

    std::iter::once(
        xilem::window(state.window_id, APP_NAME, themed(fork(frame, install)))
            .with_options(|options| options.with_min_inner_size(MIN_WINDOW_SIZE)),
    )
}
