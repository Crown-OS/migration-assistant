use super::Wizard;
use crownui::{
    kit::{self, ButtonOptions},
    prelude::*,
};

pub(crate) fn primary(label: &'static str, mut action: impl FnMut(&mut Cx) + 'static) -> impl View {
    kit::button(label)
        .variant(kit::ButtonVariant::Primary)
        .on_click(move |cx, _| action(cx))
}

pub(crate) fn close(label: &'static str) -> impl View {
    kit::button(label).on_click(|cx, _| cx.close_window())
}

pub(crate) fn page(
    step: usize,
    title: impl IntoProp<String>,
    subtitle: impl IntoProp<String>,
    body: impl View,
    secondary: impl View,
    primary: impl View,
) -> impl View {
    kit::wizard(
        [
            "Welcome",
            "Files",
            "Disk space",
            "Review",
            "Prepare",
            "Restart",
        ],
        bind(move |_| step),
        kit::wizard_scroll(kit::wizard_page(title, Some(subtitle), body).w_full()),
        kit::wizard_footer(secondary, primary),
    )
}

pub(super) fn busy(title: &'static str, step: usize) -> impl View {
    page(
        step,
        title,
        "This may take a moment.",
        kit::spinner(),
        spacer(),
        close("Close"),
    )
}

pub(super) fn working(wizard: Wizard, title: &'static str, step: usize) -> impl View {
    page(
        step,
        title,
        if step == 4 {
            "Keep your computer plugged in until this step finishes."
        } else {
            "You can close this window and resume the download later."
        },
        vstack((
            kit::progress(wizard.fraction).w_full(),
            kit::status(wizard.detail),
        ))
        .gap(16.0),
        spacer(),
        if step == 4 {
            spacer().boxed()
        } else {
            close("Cancel").boxed()
        },
    )
}
