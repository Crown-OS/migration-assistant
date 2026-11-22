use iced::widget::Canvas;
use iced::{Element, Length};

use crate::geometry::ResizeBounds;
use crate::layout::HEIGHT;
use crate::widget::PartitionEditor;

/// The editor at full width; `on_change` receives the new, already snapped, allocation in bytes.
pub fn partition_editor<'a, Message: 'a>(
    bounds: ResizeBounds,
    allocation: u64,
    on_change: impl Fn(u64) -> Message + 'a,
) -> Element<'a, Message> {
    Canvas::new(PartitionEditor::new(bounds, allocation, on_change))
        .width(Length::Fill)
        .height(HEIGHT)
        .into()
}
