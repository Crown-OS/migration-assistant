use migration_app::{Preset, Update};

#[derive(Debug, Clone)]
pub enum Message {
    Advance,
    Retreat,
    SetAllocation(u64),
    StepAllocation(i64),
    ApplyPreset(Preset),
    EditAllocationEntry(String),
    CommitAllocationEntry,
    Install(Update),
}
