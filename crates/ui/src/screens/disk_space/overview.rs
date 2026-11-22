//! The system partition drawn to scale, split where CrownOS's share begins.

use iced::Element;
use migration_app::{ALLOCATION_STEP_BYTES, Machine};
use migration_partition_editor::{ResizeBounds, partition_editor};

use crate::message::Message;

pub fn view<'a>(machine: &Machine, allocation: u64) -> Element<'a, Message> {
    partition_editor(resize_bounds(machine), allocation, Message::SetAllocation)
}

fn resize_bounds(machine: &Machine) -> ResizeBounds {
    ResizeBounds {
        total: machine.host.size,
        used: machine.host_used(),
        min: machine.min_allocation(),
        max: machine.max_allocation(),
        borrowed: machine.staging_bytes(),
        step: ALLOCATION_STEP_BYTES,
    }
}
