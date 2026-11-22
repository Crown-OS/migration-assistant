//! The install runs on its own thread and is never aborted: closing the window mid-resize lets
//! the resize finish, which is the only safe outcome. Dropping the state waits for it.

use std::thread::JoinHandle;

use iced::Task;
use iced::futures::channel::mpsc;
use migration_app::Update;
use migration_platform::Platform;

use crate::message::Message;
use crate::state::AppState;

const PAYLOAD_GONE: &str = "the CrownOS files are no longer available";

pub struct InstallThread(Option<JoinHandle<()>>);

impl InstallThread {
    pub fn spawn(work: impl FnOnce() + Send + 'static) -> Self {
        Self(Some(std::thread::spawn(work)))
    }
}

impl Drop for InstallThread {
    fn drop(&mut self) {
        if let Some(handle) = self.0.take() {
            let _ = handle.join();
        }
    }
}

/// Starts the plan the user consented to and streams its updates back as messages.
pub fn start<P: Platform + 'static>(state: &mut AppState<P>) -> Task<Message> {
    let (Some(plan), Some(payload)) = (state.plan.clone(), state.payload.clone()) else {
        state.apply(Update::Failed {
            message: PAYLOAD_GONE.to_owned(),
            rolled_back: Vec::new(),
        });
        return Task::none();
    };
    let (sender, receiver) = mpsc::unbounded();
    state.install = Some(InstallThread::spawn(move || {
        migration_app::execute::<P>(&plan, &payload, |update| {
            let _ = sender.unbounded_send(update);
        });
    }));
    Task::stream(receiver).map(Message::Install)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    #[test]
    fn dropping_the_install_waits_for_it_to_finish() {
        let finished = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&finished);
        let install = InstallThread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            flag.store(true, Ordering::SeqCst);
        });
        drop(install);
        assert!(finished.load(Ordering::SeqCst));
    }
}
