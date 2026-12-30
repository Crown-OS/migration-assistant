//! Wizard state and the transitions between screens.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::marker::PhantomData;
use std::sync::Arc;

use anyhow::anyhow;
use migration_app::{ALLOCATION_STEP_BYTES, Machine, Plan, Preset, Stage, Success, Update};
use migration_disk::MIN_LINUX_BYTES;
use migration_oobe::Locale;
use migration_payload::Source;
use migration_platform::Platform;
use migration_util::bytes::{format_bytes, gib_text, parse_gib};
use migration_widgets::WizardStep;

use crate::effect::Effect;
use crate::install::InstallThread;

/// The log is a diagnostic behind a progress bar that runs for minutes, so it is bounded.
const LOG_CAPACITY: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Welcome,
    Checks,
    DiskSpace,
    Review,
    Working,
    Done,
    Failed,
}

impl Screen {
    pub const STEPS: [&'static str; 5] = ["Welcome", "This PC", "Disk space", "Review", "Install"];

    /// `Working`, `Done` and `Failed` are phases of the last step: the rail never moves back.
    pub const fn rail_index(self) -> usize {
        match self {
            Self::Welcome => 0,
            Self::Checks => 1,
            Self::DiskSpace => 2,
            Self::Review => 3,
            Self::Working | Self::Done | Self::Failed => 4,
        }
    }

    pub const fn wizard_step(self) -> WizardStep {
        match self {
            Self::Welcome => WizardStep::Welcome,
            Self::Checks => WizardStep::ThisPc,
            Self::DiskSpace => WizardStep::DiskSpace,
            Self::Review => WizardStep::Review,
            Self::Working | Self::Done | Self::Failed => WizardStep::Install,
        }
    }

    pub const fn next(self) -> Option<Self> {
        match self {
            Self::Welcome => Some(Self::Checks),
            Self::Checks => Some(Self::DiskSpace),
            Self::DiskSpace => Some(Self::Review),
            Self::Review => Some(Self::Working),
            Self::Working | Self::Done | Self::Failed => None,
        }
    }

    /// There is deliberately no way back out of a running install.
    pub const fn previous(self) -> Option<Self> {
        match self {
            Self::Checks => Some(Self::Welcome),
            Self::DiskSpace => Some(Self::Checks),
            Self::Review => Some(Self::DiskSpace),
            Self::Welcome | Self::Working | Self::Done | Self::Failed => None,
        }
    }

    pub const fn is_finished(self) -> bool {
        matches!(self, Self::Done | Self::Failed)
    }
}

#[derive(Debug, Default)]
pub struct InstallProgress {
    pub stage: Option<Stage>,
    pub fraction: f64,
    pub detail: String,
    pub log: VecDeque<String>,
}

impl InstallProgress {
    pub(crate) fn log(&mut self, line: String) {
        if self.log.len() == LOG_CAPACITY {
            self.log.pop_front();
        }
        self.log.push_back(line);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub message: String,
    pub rolled_back: Vec<String>,
}

pub struct AppState<P> {
    pub os_name: Cow<'static, str>,
    pub screen: Screen,
    pub machine: Option<Machine>,
    pub survey_error: Option<String>,
    pub payload: Option<Arc<Source>>,
    /// Where the payload was found, in words for the first screen.
    pub payload_origin: Option<String>,
    /// CrownOS's share in bytes, always snapped into the offered range.
    pub allocation: u64,
    /// The size field's text, which may be mid-edit and differ from `allocation`.
    pub allocation_entry: String,
    /// Built on entering Review, so what the user consents to is exactly what runs.
    pub plan: Option<Arc<Plan>>,
    pub plan_error: Option<String>,
    pub progress: InstallProgress,
    pub success: Option<Success>,
    pub failure: Option<Failure>,
    pub(crate) install: Option<InstallThread>,
    platform: PhantomData<fn() -> P>,
}

impl<P: Platform> AppState<P> {
    /// Surveys the machine before the window opens, so the first screen is populated.
    pub fn surveyed(payload: Result<Source, String>) -> Self {
        let survey = match &payload {
            Ok(source) => source.size().and_then(migration_app::survey::<P>),
            Err(error) => Err(anyhow!("{error}")),
        };
        let mut state = Self::blank(P::os_name());
        state.payload_origin = payload.as_ref().ok().map(Source::describe);
        state.payload = payload.ok().map(Arc::new);
        match survey {
            Ok(machine) => {
                let allocation = machine.default_allocation();
                state.machine = Some(machine);
                state.set_allocation(allocation);
            }
            Err(error) => state.survey_error = Some(format!("{error:#}")),
        }
        state
    }
}

impl<P> AppState<P> {
    pub(crate) fn blank(os_name: Cow<'static, str>) -> Self {
        Self {
            os_name,
            screen: Screen::Welcome,
            machine: None,
            survey_error: None,
            payload: None,
            payload_origin: None,
            allocation: MIN_LINUX_BYTES,
            allocation_entry: gib_text(MIN_LINUX_BYTES),
            plan: None,
            plan_error: None,
            progress: InstallProgress::default(),
            success: None,
            failure: None,
            install: None,
            platform: PhantomData,
        }
    }

    pub fn go(&mut self, screen: Screen) {
        if screen == Screen::Review {
            self.build_plan();
        }
        self.screen = screen;
    }

    /// The install starts only from Review, and only once: nothing leads back to Review.
    pub fn advance(&mut self) -> Effect {
        if !self.can_advance() {
            return Effect::None;
        }
        match (self.screen.next(), self.screen) {
            (Some(next), _) => {
                self.go(next);
                if next == Screen::Working {
                    Effect::StartInstall
                } else {
                    Effect::None
                }
            }
            (None, Screen::Done) => Effect::Restart,
            (None, Screen::Failed) => Effect::Close,
            (None, _) => Effect::None,
        }
    }

    pub fn retreat(&mut self) -> Effect {
        match self.screen.previous() {
            Some(previous) => {
                self.go(previous);
                Effect::None
            }
            None if self.screen.is_finished() => Effect::Close,
            None => Effect::None,
        }
    }

    /// Snaps `bytes` into range and rewrites the size field to match.
    pub fn set_allocation(&mut self, bytes: u64) {
        if let Some(machine) = &self.machine {
            self.allocation = machine.snap_allocation(bytes);
            self.allocation_entry = gib_text(self.allocation);
        }
    }

    pub fn step_allocation(&mut self, steps: i64) {
        let delta = ALLOCATION_STEP_BYTES.saturating_mul(steps.unsigned_abs());
        let bytes = if steps >= 0 {
            self.allocation.saturating_add(delta)
        } else {
            self.allocation.saturating_sub(delta)
        };
        self.set_allocation(bytes);
    }

    pub fn apply_preset(&mut self, preset: Preset) {
        if let Some(bytes) = self.machine.as_ref().map(|machine| machine.preset(preset)) {
            self.set_allocation(bytes);
        }
    }

    pub fn active_preset(&self) -> Option<Preset> {
        let machine = self.machine.as_ref()?;
        Preset::ALL
            .into_iter()
            .find(|preset| machine.preset(*preset) == self.allocation)
    }

    /// Typing moves the divider as soon as the text is a size in range; the text itself is
    /// left alone so the user can keep typing.
    pub fn edit_allocation_entry(&mut self, text: String) {
        if let Some(bytes) = self.entry_in_range(&text) {
            self.allocation = bytes;
        }
        self.allocation_entry = text;
    }

    /// Enter: clamps whatever was typed into range, or restores the current size.
    pub fn commit_allocation_entry(&mut self) {
        let bytes = parse_gib(&self.allocation_entry).unwrap_or(self.allocation);
        self.set_allocation(bytes);
    }

    pub fn allocation_entry_error(&self) -> Option<String> {
        let machine = self.machine.as_ref()?;
        self.entry_in_range(&self.allocation_entry)
            .is_none()
            .then(|| {
                format!(
                    "Enter a size from {} to {}.",
                    format_bytes(machine.min_allocation()),
                    format_bytes(machine.max_allocation())
                )
            })
    }

    /// A range end shown as `25.3` must read back as that end, not as 25.3 GiB just past it.
    fn entry_in_range(&self, text: &str) -> Option<u64> {
        let machine = self.machine.as_ref()?;
        let bytes = parse_gib(text)?;
        if machine.max_allocation() < machine.min_allocation() {
            return None;
        }
        let clamped = bytes.clamp(machine.min_allocation(), machine.max_allocation());
        (gib_text(clamped) == gib_text(bytes)).then_some(clamped)
    }

    pub fn can_advance(&self) -> bool {
        match self.screen {
            Screen::Welcome => self.machine.is_some(),
            Screen::Checks => self.machine.as_ref().is_some_and(Machine::can_install),
            Screen::DiskSpace => self.machine.as_ref().is_some_and(|machine| {
                (machine.min_allocation()..=machine.max_allocation()).contains(&self.allocation)
            }),
            Screen::Review => self.plan.is_some(),
            Screen::Working => false,
            Screen::Done | Screen::Failed => true,
        }
    }

    pub fn apply(&mut self, update: Update) {
        match update {
            Update::Stage(stage) => {
                self.progress.stage = Some(stage);
                self.progress.fraction = stage.overall_fraction(0.0);
                self.progress.detail = stage.label().to_owned();
                self.progress.log(stage.label().to_owned());
            }
            Update::Progress {
                stage,
                within,
                detail,
            } => {
                self.progress.stage = Some(stage);
                self.progress.fraction = stage.overall_fraction(within);
                self.progress.detail = detail;
            }
            Update::Log(line) => self.progress.log(line),
            Update::Finished(success) => {
                self.progress.fraction = 1.0;
                self.success = Some(success);
                self.screen = Screen::Done;
            }
            Update::Failed {
                message,
                rolled_back,
            } => {
                self.failure = Some(Failure {
                    message,
                    rolled_back,
                });
                self.screen = Screen::Failed;
            }
        }
    }

    fn build_plan(&mut self) {
        let result = match &self.machine {
            Some(machine) => Plan::build(machine, self.allocation, Locale::default()),
            None => Err(anyhow!("this PC has not been surveyed")),
        };
        (self.plan, self.plan_error) = match result {
            Ok(plan) => (Some(Arc::new(plan)), None),
            Err(error) => (None, Some(format!("{error:#}"))),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use migration_app::fixtures::machine;
    use migration_util::bytes::{GIB, MIB};

    const ALL_SCREENS: [Screen; 7] = [
        Screen::Welcome,
        Screen::Checks,
        Screen::DiskSpace,
        Screen::Review,
        Screen::Working,
        Screen::Done,
        Screen::Failed,
    ];

    fn blank() -> AppState<()> {
        AppState::blank(Cow::Borrowed("Windows"))
    }

    #[test]
    fn the_rail_only_moves_forward_and_stays_in_range() {
        let mut screen = Screen::Welcome;
        while let Some(next) = screen.next() {
            assert!(
                next.rail_index() > screen.rail_index(),
                "{screen:?} -> {next:?}"
            );
            screen = next;
        }
        assert_eq!(Screen::Done.rail_index(), Screen::Working.rail_index());
        assert_eq!(Screen::Failed.rail_index(), Screen::Working.rail_index());
        assert!(
            ALL_SCREENS
                .iter()
                .all(|screen| screen.rail_index() < Screen::STEPS.len())
        );
    }

    #[test]
    fn a_running_install_cannot_be_navigated_away_from() {
        let mut state = blank();
        state.screen = Screen::Working;
        assert!(!state.can_advance());
        assert_eq!(Screen::Working.previous(), None);
        state.retreat();
        assert_eq!(state.screen, Screen::Working);
    }

    #[test]
    fn updates_drive_progress_forward_to_completion() {
        let mut state = blank();
        state.screen = Screen::Working;
        let mut last = 0.0;
        for stage in Stage::ALL {
            state.apply(Update::Stage(stage));
            assert!(state.progress.fraction >= last);
            state.apply(Update::Progress {
                stage,
                within: 1.0,
                detail: "x".to_owned(),
            });
            assert!(state.progress.fraction >= last);
            last = state.progress.fraction;
        }
        state.apply(Update::Finished(Success {
            allocated_bytes: 100,
            staged_to: "x".to_owned(),
        }));
        assert_eq!(state.progress.fraction, 1.0);
        assert_eq!(state.screen, Screen::Done);
    }

    #[test]
    fn a_failure_is_shown_with_what_was_undone() {
        let mut state = blank();
        state.apply(Update::Failed {
            message: "the disk said no".to_owned(),
            rolled_back: vec!["removed the temporary partition 5".to_owned()],
        });
        assert_eq!(state.screen, Screen::Failed);
        assert_eq!(
            state.failure.map(|failure| failure.rolled_back.len()),
            Some(1)
        );
    }

    #[test]
    fn the_log_is_bounded_and_keeps_the_newest_lines() {
        let mut state = blank();
        for line in 0..500 {
            state.apply(Update::Log(format!("line {line}")));
        }
        assert_eq!(state.progress.log.len(), LOG_CAPACITY);
        assert_eq!(
            state.progress.log.back().map(String::as_str),
            Some("line 499")
        );
    }

    #[test]
    fn an_unsurveyed_machine_cannot_advance_or_plan() {
        let mut state = blank();
        assert!(!state.can_advance());
        state.go(Screen::Review);
        assert!(state.plan.is_none() && state.plan_error.is_some());
    }

    fn surveyed() -> AppState<()> {
        let mut state = blank();
        let machine = machine(60 * MIB, 500 * GIB, 200 * GIB);
        let allocation = machine.default_allocation();
        state.machine = Some(machine);
        state.set_allocation(allocation);
        state
    }

    #[test]
    fn the_allocation_is_snapped_into_the_offered_range() {
        let mut state = surveyed();
        let machine = state.machine.clone().expect("surveyed");
        state.set_allocation(0);
        assert_eq!(state.allocation, machine.min_allocation());
        state.set_allocation(u64::MAX);
        assert_eq!(state.allocation, machine.max_allocation());
        assert_eq!(state.allocation_entry, gib_text(machine.max_allocation()));
    }

    #[test]
    fn steps_and_presets_move_the_allocation() {
        let mut state = surveyed();
        state.set_allocation(100 * GIB);
        state.step_allocation(1);
        assert_eq!(state.allocation, 101 * GIB);
        state.step_allocation(-10);
        assert_eq!(state.allocation, 91 * GIB);
        state.apply_preset(Preset::Maximum);
        assert_eq!(state.active_preset(), Some(Preset::Maximum));
        state.step_allocation(-1);
        assert_eq!(state.active_preset(), None);
    }

    #[test]
    fn typing_a_valid_size_moves_the_divider_without_rewriting_the_text() {
        let mut state = surveyed();
        state.edit_allocation_entry("120 GB".to_owned());
        assert_eq!(state.allocation, 120 * GIB);
        assert_eq!(state.allocation_entry, "120 GB");
        assert_eq!(state.allocation_entry_error(), None);
    }

    #[test]
    fn typing_an_out_of_range_size_explains_and_enter_clamps_it() {
        let mut state = surveyed();
        let before = state.allocation;
        state.edit_allocation_entry("9000".to_owned());
        assert_eq!(state.allocation, before);
        assert!(state.allocation_entry_error().is_some());
        state.commit_allocation_entry();
        assert_eq!(
            state.allocation,
            state.machine.as_ref().map_or(0, Machine::max_allocation)
        );
        assert_eq!(state.allocation_entry_error(), None);

        state.edit_allocation_entry("lots".to_owned());
        state.commit_allocation_entry();
        assert_eq!(state.allocation_entry, gib_text(state.allocation));
    }

    #[test]
    fn a_fractional_range_end_reads_back_as_that_end() {
        let mut state = surveyed();
        let minimum = state.machine.as_ref().map_or(0, Machine::min_allocation);
        assert_ne!(minimum % GIB, 0);
        state.apply_preset(Preset::Minimum);
        assert_eq!(state.allocation, minimum);
        assert_eq!(state.allocation_entry_error(), None);

        state.set_allocation(100 * GIB);
        state.edit_allocation_entry(gib_text(minimum));
        assert_eq!(state.allocation, minimum);
        assert_eq!(state.allocation_entry_error(), None);

        state.edit_allocation_entry("24".to_owned());
        assert_eq!(state.allocation, minimum);
        assert!(state.allocation_entry_error().is_some());
    }

    #[test]
    fn a_missing_plan_cannot_advance_from_review() {
        let mut state = blank();
        state.screen = Screen::Review;
        assert_eq!(state.advance(), Effect::None);
        assert_eq!(state.screen, Screen::Review);
    }

    #[test]
    fn reaching_review_builds_the_plan_that_will_run() {
        let mut state = surveyed();
        state.screen = Screen::DiskSpace;
        state.advance();
        assert_eq!(state.screen, Screen::Review);
        assert!(state.plan.is_some() && state.can_advance());
    }

    #[test]
    fn finished_screens_close_or_restart_instead_of_moving() {
        let mut state = blank();
        state.screen = Screen::Done;
        assert_eq!(state.advance(), Effect::Restart);
        assert_eq!(state.retreat(), Effect::Close);
        state.screen = Screen::Failed;
        assert_eq!(state.advance(), Effect::Close);
        assert_eq!(state.screen, Screen::Failed);
    }
}
