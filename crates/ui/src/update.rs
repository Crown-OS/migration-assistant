use iced::Task;
use migration_platform::Platform;

use crate::effect::Effect;
use crate::install;
use crate::message::Message;
use crate::state::AppState;

pub fn update<P: Platform + 'static>(state: &mut AppState<P>, message: Message) -> Task<Message> {
    match transition(state, message) {
        Effect::None => Task::none(),
        Effect::StartInstall => install::start(state),
        Effect::Restart => {
            if let Err(error) = P::restart() {
                state.progress.log(format!("could not restart: {error:#}"));
            }
            iced::exit()
        }
        Effect::Close => iced::exit(),
    }
}

/// Applies `message` to the state and says what, if anything, the host must do next.
pub fn transition<P>(state: &mut AppState<P>, message: Message) -> Effect {
    match message {
        Message::Advance => return state.advance(),
        Message::Retreat => return state.retreat(),
        Message::SetAllocation(bytes) => state.set_allocation(bytes),
        Message::StepAllocation(steps) => state.step_allocation(steps),
        Message::ApplyPreset(preset) => state.apply_preset(preset),
        Message::EditAllocationEntry(text) => state.edit_allocation_entry(text),
        Message::CommitAllocationEntry => state.commit_allocation_entry(),
        Message::Install(update) => state.apply(update),
    }
    Effect::None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Screen;
    use migration_app::fixtures::machine;
    use migration_util::bytes::{GIB, MIB};
    use std::borrow::Cow;

    fn at_review() -> AppState<()> {
        let mut state = AppState::blank(Cow::Borrowed("Windows"));
        let machine = machine(60 * MIB, 500 * GIB, 200 * GIB);
        let allocation = machine.default_allocation();
        state.machine = Some(machine);
        state.set_allocation(allocation);
        state.go(Screen::Review);
        state
    }

    #[test]
    fn the_install_starts_once_from_review_and_never_again() {
        let mut state = at_review();
        assert_eq!(
            transition(&mut state, Message::Advance),
            Effect::StartInstall
        );
        assert_eq!(state.screen, Screen::Working);
        for message in [Message::Advance, Message::Retreat, Message::Advance] {
            assert_eq!(transition(&mut state, message), Effect::None);
            assert_eq!(state.screen, Screen::Working);
        }
    }

    #[test]
    fn install_updates_reach_the_state() {
        let mut state = at_review();
        state.screen = Screen::Working;
        let update = migration_app::Update::Log("hello".to_owned());
        assert_eq!(
            transition(&mut state, Message::Install(update)),
            Effect::None
        );
        assert_eq!(state.progress.log.back().map(String::as_str), Some("hello"));
    }
}
