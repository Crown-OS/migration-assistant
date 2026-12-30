use std::{path::PathBuf, sync::Arc};

use anyhow::{Result, ensure};
use crownui::{
    kit::{self, CalloutOptions, SliderOptions},
    prelude::*,
};
use migration_app::{Machine, Plan, Update, execute, survey};
use migration_distribution::{VerifiedTree, private_tree};
use migration_oobe::Locale;
use migration_payload::Source;
use migration_platform::Platform;
use migration_preflight::Severity;
use migration_util::bytes::{GIB, format_bytes};

use crate::{
    Host,
    wizard::{
        Page, Wizard,
        controls::{close, page, primary},
    },
};

pub struct Survey {
    tree: VerifiedTree,
    machine: Machine,
    source: Source,
}

pub struct Review {
    survey: Arc<Survey>,
    plan: Plan,
}

fn inspect(root: PathBuf, preview: bool) -> Result<Survey> {
    Host::require_elevation()?;
    let state = Host::journal_path()?.with_file_name("verified");
    let tree = private_tree(&root, &state, preview)?;
    let entry = &tree.entry;
    let files = entry
        .payload
        .iter()
        .map(|file| (file.path.clone(), file.size, file.sha256.clone()))
        .collect();
    let source = Source::verified(
        tree.directory.path(),
        entry.platform.id(),
        &entry.version,
        files,
    )?;
    Host::enable_firmware_access()?;
    let machine = survey::<Host>(source.size()?)?;
    let reasons = machine
        .report
        .at_least(Severity::Blocker)
        .map(|finding| format!("{}\n{}", finding.title, finding.detail))
        .collect::<Vec<_>>();
    ensure!(reasons.is_empty(), "{}", reasons.join("\n\n"));
    ensure!(
        machine.can_install(),
        "CrownOS needs at least {}. Only {} is available. You can also install from a USB drive.",
        format_bytes(machine.min_allocation()),
        format_bytes(machine.max_allocation())
    );
    Ok(Survey {
        tree,
        machine,
        source,
    })
}

pub fn begin(cx: &mut Cx, wizard: Wizard, tree: PathBuf, preview: bool) {
    wizard.page.set(cx, Page::Checking);
    wizard.task(
        cx,
        move || inspect(tree, preview),
        move |cx, survey| wizard.page.set(cx, Page::Disk(Arc::new(survey), None)),
    );
}

fn allocation(machine: &Machine, fraction: f32) -> u64 {
    let range = machine.max_allocation() - machine.min_allocation();
    machine.snap_allocation(
        machine.min_allocation() + (fraction.clamp(0., 1.) as f64 * range as f64).round() as u64,
    )
}

fn options(cx: &mut Cx, machine: Arc<Machine>, initial: u64) -> (Signal<f32>, impl View + use<>) {
    let min = machine.min_allocation();
    let max = machine.max_allocation();
    let range = (max - min).max(1) as f32;
    let fraction = cx.signal((initial - min) as f32 / range);
    let label = kit::status(bind(move |rt| {
        let bytes = allocation(&machine, fraction.get(rt));
        format!("{} for CrownOS and temporary files", format_bytes(bytes))
    }));
    let slider = (min != max).then(|| {
        kit::slider(fraction)
            .step((GIB as f32 / range).min(1.))
            .label("Disk space for CrownOS")
            .w_full()
    });
    (
        fraction,
        vstack((
            label,
            slider,
            hstack((
                kit::status(format!("Minimum {}", format_bytes(min))),
                spacer(),
                kit::status(format!("Maximum {}", format_bytes(max))),
            )),
        ))
        .gap(14.)
        .w_full(),
    )
}

pub fn disk(cx: &mut Cx, wizard: Wizard, survey: Arc<Survey>, initial: Option<u64>) -> impl View {
    let machine = Arc::new(survey.machine.clone());
    choose_space(cx, machine, initial, move |cx, size| {
        match Plan::build(&survey.machine, size, Locale::default()) {
            Ok(plan) => wizard.page.set(
                cx,
                Page::Review(Arc::new(Review {
                    survey: survey.clone(),
                    plan,
                })),
            ),
            Err(error) => wizard.fail(cx, error),
        }
    })
}

fn choose_space(
    cx: &mut Cx,
    machine: Arc<Machine>,
    initial: Option<u64>,
    mut next: impl FnMut(&mut Cx, u64) + 'static,
) -> impl View {
    let (fraction, chooser) = options(
        cx,
        machine.clone(),
        initial.unwrap_or_else(|| machine.default_allocation()),
    );
    let description = if machine.free_region.is_some() {
        "Use existing unallocated space. Your system partition keeps its size."
    } else {
        "CrownOS will make room by shrinking your system partition."
    };
    let mut notices: Vec<_> = machine
        .report
        .at_least(Severity::Warning)
        .map(|finding| {
            kit::callout(kit::Tone::Warning, finding.title.to_string())
                .body(finding.detail.to_string())
        })
        .collect();
    notices.push(kit::callout(kit::Tone::Neutral,format!("Disk {} · {}",machine.disk.id,format_bytes(machine.disk.size)))
        .body("After restart, you can choose your language, keyboard, time zone, apps and AI preferences."));
    page(
        2,
        "How much space should CrownOS use?",
        description,
        vstack((chooser, vstack(notices).gap(10.))).gap(24.),
        close("Cancel"),
        primary("Review changes", move |cx| {
            let size = allocation(&machine, fraction.get(cx));
            next(cx, size);
        }),
    )
}

fn confirm<B: View, N: View>(
    version: &str,
    summary: String,
    previous: B,
    proceed: N,
) -> impl View + use<B, N> {
    let details = kit::callout(kit::Tone::Neutral, format!("CrownOS {version}")).body(summary);
    let warning = kit::callout(kit::Tone::Warning,"Check your backup")
        .body("A completed resize cannot be undone by the assistant. Keep your computer connected to power.");
    page(
        3,
        "Review disk and startup changes",
        "The next step writes to your disk.",
        vstack((details, warning)).gap(12.),
        previous,
        proceed,
    )
}

pub fn review(wizard: Wizard, review: Arc<Review>) -> impl View {
    let survey = review.survey.clone();
    let allocation = review.plan.shrink.freed_bytes;
    let summary = review.plan.summary(&Host::os_name()).join("\n");
    let previous = kit::button("Back").on_click(move |cx, _| {
        wizard
            .page
            .set(cx, Page::Disk(survey.clone(), Some(allocation)));
    });
    let selected = review.clone();
    let proceed = primary("Prepare installation", move |cx| {
        if !matches!(wizard.page.get(cx), Page::Review(_)) {
            return;
        }
        wizard.page.set(cx, Page::Installing);
        let sender = wizard.progress(cx);
        let review = selected.clone();
        wizard.task(
            cx,
            move || prepare(&review, sender),
            move |cx, ()| wizard.page.set(cx, Page::Done),
        );
    });
    confirm(
        &review.survey.tree.entry.version,
        summary,
        previous,
        proceed,
    )
}

fn prepare(review: &Review, sender: tokio::sync::watch::Sender<(f32, String)>) -> Result<()> {
    let mut result = Err(anyhow::anyhow!(
        "Preparation stopped. Check the recovery record before trying again."
    ));
    execute::<Host>(&review.plan, &review.survey.source, |event| match event {
        Update::Stage(stage) => {
            sender.send_replace((stage.overall_fraction(0.) as f32, stage.label().to_owned()));
        }
        Update::Progress {
            stage,
            within,
            detail,
        } => {
            sender.send_replace((stage.overall_fraction(within) as f32, detail));
        }
        Update::Failed {
            message,
            rolled_back,
        } => result = Err(anyhow::anyhow!("{message}\n{}", rolled_back.join("\n"))),
        Update::Finished(_) => result = Ok(()),
        Update::Log(_) => {}
    });
    result
}

#[cfg(debug_assertions)]
pub fn probe(cx: &mut Cx, review: bool) -> AnyView {
    let machine = Arc::new(migration_app::fixtures::machine(0, 500 * GIB, 200 * GIB));
    if !review {
        return choose_space(cx, machine, None, |_, _| {}).boxed();
    }
    match Plan::build(&machine, machine.default_allocation(), Locale::default()) {
        Ok(plan) => confirm(
            "Test",
            plan.summary("Fixture").join("\n"),
            close("Close test"),
            close("End test"),
        )
        .boxed(),
        Err(error) => kit::status(error.to_string()).boxed(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_control_has_reachable_endpoints_and_only_offers_valid_plans() -> Result<()> {
        let machine = migration_app::fixtures::machine(0, 500 * GIB, 200 * GIB);
        assert_eq!(allocation(&machine, 0.), machine.min_allocation());
        assert_eq!(allocation(&machine, 1.), machine.max_allocation());
        for position in 0..=100 {
            let selected = allocation(&machine, position as f32 / 100.);
            let plan = Plan::build(&machine, selected, Locale::default())?;
            assert_eq!(selected, plan.shrink.freed_bytes);
        }
        let mut app = crowntest::TestApp::new(component(move |cx| {
            let initial = machine.default_allocation();
            options(cx, Arc::new(machine), initial).1
        }));
        app.advance_ms(20);
        assert!(app.semantics_snapshot().contains("Disk space for CrownOS"));
        Ok(())
    }
}
