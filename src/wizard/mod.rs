pub(crate) mod controls;
mod download;

use crate::Start;
use controls::{close, page};
use crownui::{
    kit::{self, CalloutOptions},
    prelude::*,
};
use migration_distribution::Release;
use std::sync::Arc;

#[derive(Clone)]
pub(crate) enum Page {
    Welcome,
    Checking,
    Matched(Arc<Release>),
    Download,
    Ready(Arc<Release>),
    Authorizing,
    #[cfg(any(windows, target_os = "linux"))]
    Disk(Arc<crate::stage::Survey>, Option<u64>),
    #[cfg(any(windows, target_os = "linux"))]
    Review(Arc<crate::stage::Review>),
    #[cfg(all(debug_assertions, any(windows, target_os = "linux")))]
    ProbeDisk,
    #[cfg(all(debug_assertions, any(windows, target_os = "linux")))]
    ProbeReview,
    Installing,
    Done,
    Failed(String),
}

#[derive(Clone, Copy)]
pub(crate) struct Wizard {
    pub(crate) page: Signal<Page>,
    pub(crate) fraction: Signal<f32>,
    pub(crate) detail: Signal<String>,
}

impl Wizard {
    pub(crate) fn fail(self, cx: &mut Cx, error: impl std::fmt::Display) {
        self.page.set(cx, Page::Failed(format!("{error:#}")));
    }
    pub(crate) fn task<T: Send + 'static>(
        self,
        cx: &mut Cx,
        work: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
        done: impl FnOnce(&mut Cx, T) + 'static,
    ) {
        cx.spawn(
            async move { tokio::task::spawn_blocking(work).await },
            move |cx, joined| match joined {
                Ok(Ok(value)) => done(cx, value),
                Ok(Err(error)) => self.fail(cx, error),
                Err(error) => self.fail(cx, error),
            },
        );
    }
    pub(crate) fn progress(self, cx: &mut Cx) -> tokio::sync::watch::Sender<(f32, String)> {
        self.fraction.set(cx, 0.);
        self.detail.set(cx, String::new());
        let (sender, receiver) = tokio::sync::watch::channel((0., String::new()));
        self.follow(cx, receiver);
        sender
    }
    fn follow(self, cx: &mut Cx, mut receiver: tokio::sync::watch::Receiver<(f32, String)>) {
        cx.spawn(
            async move { receiver.changed().await.ok().map(|()| receiver) },
            move |cx, next| {
                if let Some(receiver) = next {
                    let (progress, message) = receiver.borrow().clone();
                    self.detail.set(cx, message);
                    self.fraction.set(cx, progress);
                    self.follow(cx, receiver);
                }
            },
        );
    }
    fn view(self, cx: &mut Cx, start: &Start) -> AnyView {
        match self.page.get(cx) {
            Page::Welcome => download::welcome(self, start.clone()).boxed(),
            Page::Checking => controls::busy("Checking compatibility", 1).boxed(),
            Page::Matched(release) => download::matched(self, release).boxed(),
            Page::Download => controls::working(self, "Preparing installation files", 1).boxed(),
            Page::Ready(release) => download::ready(self, release).boxed(),
            Page::Authorizing => controls::busy("Waiting for the installation window", 2).boxed(),
            #[cfg(any(windows, target_os = "linux"))]
            Page::Disk(survey, initial) => crate::stage::disk(cx, self, survey, initial).boxed(),
            #[cfg(any(windows, target_os = "linux"))]
            Page::Review(review) => crate::stage::review(self, review).boxed(),
            #[cfg(all(debug_assertions, any(windows, target_os = "linux")))]
            Page::ProbeDisk => crate::stage::probe(cx, false),
            #[cfg(all(debug_assertions, any(windows, target_os = "linux")))]
            Page::ProbeReview => crate::stage::probe(cx, true),
            Page::Installing => controls::working(self, "Preparing your computer", 4).boxed(),
            Page::Done => complete(self, start).boxed(),
            Page::Failed(message) => page(
                1,
                "Installation stopped",
                "Check the details before trying again.",
                kit::callout(kit::Tone::Danger, "Cannot continue").body(message),
                spacer(),
                close("Close"),
            )
            .boxed(),
        }
    }
}

fn complete(wizard: Wizard, start: &Start) -> impl View {
    let notice=kit::callout(kit::Tone::Success,"CrownOS is ready for the next step")
        .body("The installer opens once at startup. Review the disk again before installing. You can still start your original operating system.");
    page(
        5,
        "Ready to restart",
        "Save your work and restart when you are ready.",
        notice,
        close("Restart later"),
        restart(wizard, start),
    )
}

#[cfg(any(windows, target_os = "linux"))]
fn restart(wizard: Wizard, start: &Start) -> AnyView {
    #[cfg(debug_assertions)]
    if matches!(start, Start::Smoke) {
        return close("Close test").boxed();
    }
    let _ = start;
    use migration_platform::Platform;
    controls::primary("Restart now", move |cx| {
        if let Err(error) = crate::Host::restart() {
            wizard.fail(cx, error);
        }
    })
    .boxed()
}
#[cfg(target_os = "macos")]
fn restart(_: Wizard, _: &Start) -> impl View {
    close("Close")
}

pub(crate) fn root(start: Start) -> impl View {
    component(move |cx| {
        let theme = kit::use_theme(cx);
        let wizard = Wizard {
            page: cx.signal(Page::Welcome),
            detail: cx.signal(String::new()),
            fraction: cx.signal(0.0),
        };
        cx.on_close_requested(move |cx, event| {
            if matches!(wizard.page.get(cx), Page::Installing) {
                event.prevent_default();
            }
        });
        #[cfg(any(windows, target_os = "linux"))]
        if let Start::Stage { tree, preview } = &start {
            crate::stage::begin(cx, wizard, tree.clone(), *preview);
        }
        #[cfg(debug_assertions)]
        if matches!(start, Start::Smoke) {
            smoke(cx, wizard, 0);
        }
        vstack((
            kit::window_header("CrownOS Migration Assistant"),
            keyed(
                move |rt| wizard.page.with(rt, std::mem::discriminant),
                move |cx, _| wizard.view(cx, &start),
            )
            .flex_1()
            .w_full(),
        ))
        .w_full()
        .h_full()
        .bg(bind(move |rt| theme.with(rt, |theme| theme.surface.bg)))
    })
}

#[cfg(debug_assertions)]
fn smoke(cx: &mut Cx, wizard: Wizard, frame: u32) {
    cx.request_animation_frame(move |cx, _| {
        match frame {
            10 => wizard.page.set(cx, Page::Checking),
            20 => wizard.page.set(cx, Page::Download),
            21..=40 => wizard.fraction.set(cx, (frame - 20) as f32 / 20.),
            #[cfg(any(windows, target_os = "linux"))]
            41 => wizard.page.set(cx, Page::ProbeDisk),
            #[cfg(any(windows, target_os = "linux"))]
            47 => wizard.page.set(cx, Page::ProbeReview),
            53 => wizard.page.set(cx, Page::Installing),
            59 => wizard.page.set(cx, Page::Done),
            65 => wizard
                .page
                .set(cx, Page::Failed("Synthetic unsupported device".into())),
            74 => {
                eprintln!("CrownUI migration probe complete");
                cx.close_window();
                return;
            }
            _ => {}
        }
        smoke(cx, wizard, frame + 1);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crowntest::{TestApp, name};

    #[test]
    fn first_screen_exposes_only_compatibility_and_cancel() {
        let mut app = TestApp::with_size(
            root(Start::Welcome {
                offline: None,
                preview: false,
            }),
            680.,
            465.,
        );
        app.advance_ms(20);
        assert!(
            app.exists(name("Check compatibility")),
            "{}",
            app.semantics_snapshot()
        );
        assert!(app.exists(name("Cancel")));
        assert!(!app.exists(name("Prepare installation")));
        assert!(!app.exists(name("Restart now")));
    }
}
