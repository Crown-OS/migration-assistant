use super::{Page, Wizard, controls::*};
use crate::Start;
use crownui::{
    kit::{self, CalloutOptions},
    prelude::*,
};
use migration_distribution::{Release, Status};
use std::sync::Arc;

pub(super) fn welcome(wizard: Wizard, start: Start) -> impl View {
    let offline = matches!(
        start,
        Start::Welcome {
            offline: Some(_),
            ..
        }
    );
    let instruction = if offline {
        "Use your offline files"
    } else {
        "Find the right image"
    };
    let compatibility = kit::callout(kit::Tone::Neutral, instruction)
        .body("Check this computer against the signed device list. Hardware details stay on this computer.");
    let backup = kit::callout(kit::Tone::Warning, "Back up important files first")
        .body("Keep a working recovery drive. You will see the proposed changes before any space is allocated.");
    let check = primary("Check compatibility", move |cx| {
        if let Start::Welcome { offline, preview } = start.clone() {
            wizard.page.set(cx, Page::Checking);
            wizard.task(
                cx,
                move || Release::discover(offline.as_deref(), preview),
                move |cx, release| wizard.page.set(cx, Page::Matched(Arc::new(release))),
            );
        }
    });
    page(
        0,
        "Install CrownOS alongside your system",
        "Keep your current operating system and choose which one to start.",
        vstack((compatibility, backup)).gap(12.0),
        close("Cancel"),
        check,
    )
}

pub(super) fn matched(wizard: Wizard, release: Arc<Release>) -> impl View {
    let entry = &release.entry;
    let is_mac = cfg!(target_os = "macos");
    let total = release.total();
    let label = if is_mac {
        "Continue"
    } else if release.offline {
        "Verify files"
    } else {
        "Download"
    };
    let size = if is_mac {
        "The native installer will verify and download your Mac image.".to_owned()
    } else {
        format!(
            "The live installer uses {:.2} GiB. Each file is checked before use.",
            total as f64 / 1073741824.
        )
    };
    let warning = (!entry.limitations.is_empty()).then(|| {
        kit::callout(kit::Tone::Warning, "Known limitations").body(entry.limitations.join(" "))
    });
    page(
        1,
        format!("CrownOS {} · {}", entry.version, entry.platform.id()),
        size,
        vstack((
            kit::callout(
                kit::Tone::Success,
                if entry.status == Status::Preview {
                    "Preview build"
                } else {
                    "Compatible release"
                },
            )
            .body("The catalog signature and hardware requirements match."),
            warning,
        ))
        .gap(14.),
        kit::button("Back").on_click(move |cx, _| wizard.page.set(cx, Page::Welcome)),
        primary(label, move |cx| {
            if is_mac {
                wizard.page.set(cx, Page::Ready(release.clone()));
                return;
            }
            let selected = release.clone();
            let progress = wizard.progress(cx);
            wizard.page.set(cx, Page::Download);
            wizard.task(
                cx,
                move || {
                    selected.prepare(|bytes| {
                        let fraction = bytes as f32 / total.max(1) as f32;
                        progress
                            .send((
                                fraction,
                                format!(
                                    "{:.0}% of {:.2} GiB",
                                    fraction * 100.,
                                    total as f64 / 1073741824.
                                ),
                            ))
                            .is_ok()
                    })?;
                    Ok(selected)
                },
                move |cx, selected| wizard.page.set(cx, Page::Ready(selected)),
            );
        }),
    )
}

pub(super) fn ready(wizard: Wizard, release: Arc<Release>) -> impl View {
    let notice=kit::callout(kit::Tone::Neutral,"You stay in control")
        .body("Review the space and disk layout in the next window. Authorizing the checks does not start installation.");
    let proceed = primary("Continue", move |cx| {
        wizard.page.set(cx, Page::Authorizing);
        let release = release.clone();
        wizard.task(
            cx,
            move || migration_distribution::launch(&release),
            |cx, ()| cx.close_window(),
        );
    });
    page(
        1,
        "Continue with system authorization",
        "The installer will check storage and boot settings.",
        notice,
        close("Cancel"),
        proceed,
    )
}
