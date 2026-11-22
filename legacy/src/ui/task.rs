//! The install, mounted as a task view only while the Working screen shows.
//!
//! `task_raw` spawns once on build and does nothing on rebuild, so the install starts exactly
//! once. Teardown aborts the async wrapper but cannot abort `spawn_blocking`: closing the
//! window mid-resize lets the resize finish, which is the only safe outcome. Do not make the
//! work cancellable.

use std::sync::Arc;

use xilem::ViewCtx;
use xilem::core::{MessageProxy, NoElement, View};
use xilem::tokio::task::spawn_blocking;
use xilem::view::task_raw;

use super::state::AppState;
use crate::app::{self, Plan, Update};
use crate::payload::Source;

pub fn install(
    plan: Arc<Plan>,
    payload: Arc<Source>,
) -> impl View<AppState, (), ViewCtx, Element = NoElement> + Send + Sync + use<> {
    task_raw(
        move |proxy: MessageProxy<Update>| {
            let (plan, payload) = (Arc::clone(&plan), Arc::clone(&payload));
            async move {
                let _ = spawn_blocking(move || {
                    app::execute(&plan, &payload, |update| {
                        let _ = proxy.message(update);
                    });
                })
                .await;
            }
        },
        |state: &mut AppState, update: Update| state.apply(update),
    )
}
