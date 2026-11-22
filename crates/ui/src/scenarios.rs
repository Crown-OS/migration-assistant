//! The nineteen Figma frames as wizard states, built from fixtures without touching the host.

use std::borrow::Cow;

use migration_app::fixtures::machine_with;
use migration_app::{Machine, Preset, Stage, Success, Update};
use migration_disk::HOST_HEADROOM_BYTES;
use migration_disk::fixtures::esp;
use migration_platform::HostOs;
use migration_preflight::{Encryption, Facts, SecureBoot};
use migration_util::bytes::{GIB, MIB};

use crate::state::{AppState, Screen};

const OS_NAME: &str = "Windows";
const PAYLOAD_ORIGIN: &str = r"CrownOS payload from C:\Users\Alex\Downloads\crownos-payload";
const MISSING_PAYLOAD: &str = r"no CrownOS installation payload was found. Looked in: C:\Program Files\Migration Assistant\payload, C:\Users\Alex\Downloads\crownos-payload. Put the CrownOS files next to this program, or start it with the path to them.";

const HOST_SIZE: u64 = 476 * GIB;
const HOST_USED: u64 = 182 * GIB;
const TIGHT_HOST_USED: u64 = HOST_SIZE - HOST_HEADROOM_BYTES - 84 * GIB / 10;
const ROOMY_ESP: u64 = 300 * MIB;
const SMALL_ESP: u64 = 100 * MIB;
const NEARLY_FULL_ESP_FREE: u64 = 60 * MIB;
const ROOMY_ESP_FREE: u64 = 2 * GIB;
const CUSTOM_ALLOCATION: u64 = 200 * GIB;
const OUT_OF_RANGE_ENTRY: &str = "9000";
const COPY_WITHIN: f64 = 0.372;
const COPY_DETAIL: &str = "airootfs.sfs · 512 MB of 942 MB";
const COPY_FAILURE: &str =
    r"could not write E:\arch\x86_64\airootfs.sfs (the device is not ready).";
const RESIZE_FAILURE: &str = "Resize-Partition: The partition could not be resized because the volume has unmovable files near its end.";
const ROLLED_BACK: &str = "removed the temporary partition 5";

/// Every design state, named after its Figma frame in kebab-case.
pub fn all<P>() -> Vec<(&'static str, AppState<P>)> {
    vec![
        ("welcome-ready", surveyed(healthy(), Screen::Welcome)),
        ("welcome-no-installer-files", without_payload()),
        ("thispc-ready", surveyed(healthy(), Screen::Checks)),
        (
            "thispc-ready-with-notes",
            surveyed(with_notes(), Screen::Checks),
        ),
        ("thispc-blocked", surveyed(blocked(), Screen::Checks)),
        (
            "thispc-not-enough-space",
            surveyed(cramped(), Screen::Checks),
        ),
        ("diskspace-recommended", disk_space(healthy(), |_| {})),
        (
            "diskspace-custom-size",
            disk_space(healthy(), |state| state.set_allocation(CUSTOM_ALLOCATION)),
        ),
        (
            "diskspace-minimum",
            disk_space(healthy(), |state| state.apply_preset(Preset::Minimum)),
        ),
        (
            "diskspace-maximum-roomy-efi",
            disk_space(roomy_efi(), |state| state.apply_preset(Preset::Maximum)),
        ),
        (
            "diskspace-invalid-size",
            disk_space(healthy(), |state| {
                state.edit_allocation_entry(OUT_OF_RANGE_ENTRY.to_owned())
            }),
        ),
        ("review-temporary-partition", review(healthy(), None)),
        (
            "review-efi-partition",
            review(roomy_efi(), Some(Preset::Maximum)),
        ),
        ("review-plan-refused", review(unresizable(), None)),
        ("install-starting", working(&[])),
        ("install-copying", working(&copying())),
        ("install-done", done()),
        (
            "install-failed-undone",
            working(&failed(Stage::CopyingPayload, COPY_FAILURE, &[ROLLED_BACK])),
        ),
        (
            "install-failed",
            working(&failed(Stage::Shrinking, RESIZE_FAILURE, &[])),
        ),
    ]
}

fn windows<P>() -> AppState<P> {
    AppState::blank(Cow::Borrowed(OS_NAME))
}

fn without_payload<P>() -> AppState<P> {
    let mut state = windows();
    state.survey_error = Some(MISSING_PAYLOAD.to_owned());
    state
}

fn host(esp_size: u64, esp_free: u64, host_used: u64, facts: Facts) -> Machine {
    let mut machine = machine_with(esp_free, HOST_SIZE, host_used, facts);
    machine.esp = esp(esp_size);
    machine.partitions = vec![machine.esp, machine.host];
    machine.report = migration_preflight::evaluate(
        &machine.disk,
        &machine.host,
        Some(&machine.esp),
        &machine.report.facts,
    );
    machine
}

fn windows_facts() -> Facts {
    Facts::healthy(HostOs::Windows)
}

fn healthy() -> Machine {
    host(ROOMY_ESP, NEARLY_FULL_ESP_FREE, HOST_USED, windows_facts())
}

fn with_notes() -> Machine {
    let facts = Facts {
        encryption: Encryption::Available,
        ..windows_facts()
    };
    host(SMALL_ESP, NEARLY_FULL_ESP_FREE, HOST_USED, facts)
}

fn blocked() -> Machine {
    let facts = Facts {
        secure_boot: SecureBoot::Enabled,
        encryption: Encryption::Active,
        ..windows_facts()
    };
    host(ROOMY_ESP, NEARLY_FULL_ESP_FREE, HOST_USED, facts)
}

fn cramped() -> Machine {
    host(
        ROOMY_ESP,
        NEARLY_FULL_ESP_FREE,
        TIGHT_HOST_USED,
        windows_facts(),
    )
}

fn roomy_efi() -> Machine {
    host(ROOMY_ESP, ROOMY_ESP_FREE, HOST_USED, windows_facts())
}

fn unresizable() -> Machine {
    let mut machine = healthy();
    machine.supported.max = 0;
    machine
}

fn surveyed<P>(machine: Machine, screen: Screen) -> AppState<P> {
    let mut state = windows();
    state.payload_origin = Some(PAYLOAD_ORIGIN.to_owned());
    let allocation = machine.default_allocation();
    state.machine = Some(machine);
    state.set_allocation(allocation);
    state.go(screen);
    state
}

fn disk_space<P>(machine: Machine, adjust: impl FnOnce(&mut AppState<P>)) -> AppState<P> {
    let mut state = surveyed(machine, Screen::DiskSpace);
    adjust(&mut state);
    state
}

fn review<P>(machine: Machine, preset: Option<Preset>) -> AppState<P> {
    let mut state = disk_space(machine, |state| {
        if let Some(preset) = preset {
            state.apply_preset(preset);
        }
    });
    state.go(Screen::Review);
    state
}

fn working<P>(updates: &[Update]) -> AppState<P> {
    let mut state = review(healthy(), None);
    state.screen = Screen::Working;
    for update in updates {
        state.apply(update.clone());
    }
    state
}

fn copying() -> Vec<Update> {
    vec![
        Update::Log("checking the CrownOS files".to_owned()),
        Update::Stage(Stage::Shrinking),
        Update::Stage(Stage::CreatingStaging),
        Update::Stage(Stage::CopyingPayload),
        Update::Progress {
            stage: Stage::CopyingPayload,
            within: COPY_WITHIN,
            detail: COPY_DETAIL.to_owned(),
        },
    ]
}

fn failed(stage: Stage, message: &str, rolled_back: &[&str]) -> Vec<Update> {
    vec![
        Update::Stage(stage),
        Update::Failed {
            message: message.to_owned(),
            rolled_back: rolled_back.iter().map(|line| (*line).to_owned()).collect(),
        },
    ]
}

fn done<P>() -> AppState<P> {
    let mut state = working(&copying());
    let success = state.plan.as_ref().map(|plan| Success {
        allocated_bytes: plan.shrink.freed_bytes,
        staged_to: plan.staging_description(),
    });
    if let Some(success) = success {
        state.apply(Update::Finished(success));
    }
    state
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::view;
    use iced::{Settings, Size};
    use iced_test::Simulator;
    use migration_theme::spacing::{WINDOW_HEIGHT, WINDOW_WIDTH};
    use migration_theme::{FONT, INTER, theme};

    #[test]
    fn there_are_nineteen_uniquely_named_design_states() {
        let names: std::collections::BTreeSet<_> =
            all::<()>().into_iter().map(|(name, _)| name).collect();
        assert_eq!(names.len(), 19);
    }

    #[test]
    fn each_frame_shows_the_screen_it_was_drawn_for() {
        let screens: Vec<_> = all::<()>()
            .into_iter()
            .map(|(name, state)| (name, state.screen))
            .collect();
        for (name, screen) in screens {
            let expected = match name.split('-').next() {
                Some("welcome") => vec![Screen::Welcome],
                Some("thispc") => vec![Screen::Checks],
                Some("diskspace") => vec![Screen::DiskSpace],
                Some("review") => vec![Screen::Review],
                _ => vec![Screen::Working, Screen::Done, Screen::Failed],
            };
            assert!(expected.contains(&screen), "{name} is on {screen:?}");
        }
    }

    #[test]
    fn the_design_numbers_come_out_of_the_fixtures() {
        let states = all::<()>();
        let state = |wanted: &str| {
            states
                .iter()
                .find(|(name, _)| *name == wanted)
                .map(|(_, state)| state)
                .expect("scenario exists")
        };
        assert_eq!(state("diskspace-recommended").allocation_entry, "137");
        assert_eq!(state("diskspace-minimum").allocation_entry, "25.3");
        assert_eq!(state("diskspace-maximum-roomy-efi").allocation_entry, "274");
        assert!(
            state("diskspace-minimum")
                .allocation_entry_error()
                .is_none()
        );
        assert!(
            state("diskspace-maximum-roomy-efi")
                .allocation_entry_error()
                .is_none()
        );
        assert!(
            state("diskspace-invalid-size")
                .allocation_entry_error()
                .is_some()
        );
        assert!(state("review-plan-refused").plan_error.is_some());
        assert!(!state("thispc-blocked").can_advance());
        assert!(!state("thispc-not-enough-space").can_advance());
        assert!(state("thispc-ready").can_advance());
        assert_eq!(state("install-done").screen, Screen::Done);
    }

    #[test]
    fn every_scenario_renders_without_panicking() {
        let theme = theme();
        for (name, state) in all::<()>() {
            let settings = Settings {
                fonts: vec![Cow::Borrowed(INTER)],
                default_font: FONT,
                ..Settings::default()
            };
            let mut simulator = Simulator::with_size(
                settings,
                Size::new(WINDOW_WIDTH, WINDOW_HEIGHT),
                view(&state),
            );
            assert!(simulator.snapshot(&theme).is_ok(), "{name} did not render");
        }
    }
}
