//! The xilem view wrapping [`PartitionEditor`].

use crownuikit::config::{repaint_on_theme_change, theme_epoch};
use xilem::core::{MessageContext, MessageResult, Mut, View, ViewMarker};
use xilem::{Pod, ViewCtx};

use super::geometry::ResizeBounds;
use super::widget::PartitionEditor;

#[must_use = "View values do nothing unless provided to Xilem."]
pub struct PartitionEditorView<F> {
    bounds: ResizeBounds,
    allocation: u64,
    on_change: F,
    /// The editor paints from the global theme; this is what tells xilem a repaint is due.
    theme_epoch: u64,
}

/// `on_change` receives the new, already snapped, allocation in bytes.
pub fn partition_editor<State, Action, F>(
    bounds: ResizeBounds,
    allocation: u64,
    on_change: F,
) -> PartitionEditorView<F>
where
    F: Fn(&mut State, u64) -> Action + Send + Sync + 'static,
{
    PartitionEditorView {
        bounds,
        allocation,
        on_change,
        theme_epoch: theme_epoch(),
    }
}

impl<F> ViewMarker for PartitionEditorView<F> {}

impl<F, State, Action> View<State, Action, ViewCtx> for PartitionEditorView<F>
where
    State: 'static,
    Action: 'static,
    F: Fn(&mut State, u64) -> Action + Send + Sync + 'static,
{
    type Element = Pod<PartitionEditor>;
    type ViewState = ();

    fn build(&self, ctx: &mut ViewCtx, _: &mut State) -> (Self::Element, Self::ViewState) {
        let pod = ctx.with_action_widget(|ctx| {
            ctx.create_pod(PartitionEditor::new(self.bounds, self.allocation))
        });
        (pod, ())
    }

    fn rebuild(
        &self,
        prev: &Self,
        (): &mut Self::ViewState,
        _: &mut ViewCtx,
        mut element: Mut<'_, Self::Element>,
        _: &mut State,
    ) {
        repaint_on_theme_change(prev.theme_epoch, self.theme_epoch, &mut element);
        if prev.bounds != self.bounds {
            PartitionEditor::set_bounds(&mut element, self.bounds);
        }
        if prev.allocation != self.allocation {
            PartitionEditor::set_allocation(&mut element, self.allocation);
        }
    }

    fn teardown(
        &self,
        (): &mut Self::ViewState,
        ctx: &mut ViewCtx,
        element: Mut<'_, Self::Element>,
    ) {
        ctx.teardown_leaf(element);
    }

    fn message(
        &self,
        (): &mut Self::ViewState,
        message: &mut MessageContext,
        _: Mut<'_, Self::Element>,
        app_state: &mut State,
    ) -> MessageResult<Action> {
        if message.take_first().is_some() {
            return MessageResult::Stale;
        }
        match message.take_message::<u64>() {
            Some(allocation) => MessageResult::Action((self.on_change)(app_state, *allocation)),
            None => MessageResult::Stale,
        }
    }
}
