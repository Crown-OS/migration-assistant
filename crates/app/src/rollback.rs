//! Only a new and positively identified temporary partition can be removed.
use anyhow::{Context as _, Result, ensure};
use install_recovery::{Checkpoint, Journal};
use migration_disk::Partition;
use migration_platform::Platform;

use crate::{Plan, execute::verify_layout};

#[derive(Default)]
pub(crate) struct Rollback {
    pub journal: Option<Journal>,
    pub temporary: Option<Partition>,
}

impl Rollback {
    pub fn record(&mut self, point: Checkpoint) -> Result<()> {
        self.journal
            .as_mut()
            .context("Missing installation journal.")?
            .record(&point)?;
        Ok(())
    }

    pub fn run<P: Platform>(mut self, plan: &Plan) -> Vec<String> {
        let Some(partition) = self.temporary.take() else {
            return Vec::new();
        };
        let message = match self.remove::<P>(plan, partition) {
            Ok(()) => format!("Removed temporary partition {}.", partition.number),
            Err(error) => format!(
                "Check temporary partition {} before continuing. {error:#}",
                partition.number
            ),
        };
        vec![message]
    }

    fn remove<P: Platform>(&mut self, plan: &Plan, partition: Partition) -> Result<()> {
        verify_layout::<P>(plan, Some(partition))?;
        let id = partition
            .partuuid
            .context("Missing temporary partition identity.")?;
        ensure!(
            plan.staging.location.is_reclaimable()
                && !plan.original.iter().any(|p| p.partuuid == Some(id)),
            "The partition was not created by this run."
        );
        self.record(Checkpoint::CleanupStarted { partition: id })?;
        P::delete_partition(&plan.disk, &partition)?;
        verify_layout::<P>(plan, None)?;
        self.record(Checkpoint::TemporaryPartitionRemoved)
    }
}
