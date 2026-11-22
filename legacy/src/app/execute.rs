//! Running a [`Plan`] and reporting every step.

use anyhow::{Context as _, Result, ensure};

use super::rollback::Rollback;
use super::{Plan, Stage, Success, Update};
use crate::disk::{Partition, gap_after};
use crate::nvram::{self, KernelCmdline};
use crate::payload::{self, Source};
use crate::platform::{Host, Platform, Volume};
use crate::staging::Location;
use crate::util::bytes::format_bytes;

type HostVolume = <Host as Platform>::Volume;

/// Runs on a blocking thread; `report` must be cheap and thread-safe. Failures are reported
/// through `report` after everything undoable has been undone.
pub fn execute(plan: &Plan, payload: &Source, mut report: impl FnMut(Update)) {
    let mut rollback = Rollback::default();
    match run(plan, payload, &mut report, &mut rollback) {
        Ok(success) => report(Update::Finished(success)),
        Err(error) => {
            let message = format!("{error:#}");
            report(Update::Log(format!("failed: {message}")));
            let rolled_back = rollback.run();
            report(Update::Failed {
                message,
                rolled_back,
            });
        }
    }
}

fn run(
    plan: &Plan,
    payload: &Source,
    report: &mut impl FnMut(Update),
    rollback: &mut Rollback,
) -> Result<Success> {
    report(Update::Log("checking the CrownOS files".to_owned()));
    payload.verify()?;
    let payload_size = payload.size()?;

    report(Update::Stage(Stage::Shrinking));
    report(Update::Log(format!(
        "shrinking the system partition to {}",
        format_bytes(plan.shrink.new_size)
    )));
    Host::shrink(&plan.disk, &plan.host, &plan.shrink)?;
    verify_freed_region(plan, report)?;

    report(Update::Stage(Stage::CreatingStaging));
    let (boot_partition, volume) = prepare_medium(plan, report, rollback)?;
    let staging_partuuid = boot_partition
        .partuuid
        .context("the staging medium has no PARTUUID for the boot entry to point at")?;

    report(Update::Stage(Stage::CopyingPayload));
    let total = payload_size.total();
    payload::stage(payload, volume.root(), payload_size, |progress| {
        report(Update::Progress {
            stage: Stage::CopyingPayload,
            within: progress.fraction(),
            detail: format!(
                "{} of {} — {}",
                format_bytes(progress.copied),
                format_bytes(total),
                progress.current.name()
            ),
        });
    })?;

    report(Update::Stage(Stage::SavingChoices));
    let json = plan
        .oobe(staging_partuuid)
        .to_json()
        .context("could not build the handoff payload")?;
    let written = payload::write_oobe(volume.root(), &json)?;
    report(Update::Log(format!("wrote {}", written.display())));
    release_medium(plan, volume, report)?;

    report(Update::Stage(Stage::WritingBootEntry));
    let cmdline = KernelCmdline {
        staging_partuuid,
        auto_install: plan.auto_install(),
    };
    let mut firmware = nvram::open()?;
    let entry = nvram::install(
        firmware.as_mut(),
        &boot_partition,
        plan.disk.logical_sector_size,
        &cmdline,
    )?;
    report(Update::Log(format!(
        "created {} and set it to run once",
        entry.variable_name
    )));
    report(Update::Log(format!(
        "kernel command line: {}",
        entry.cmdline
    )));
    if !entry.reused_firmware_node {
        report(Update::Log(
            "note: the boot entry's device path was built rather than copied".to_owned(),
        ));
    }

    Ok(Success {
        allocated_bytes: plan.shrink.freed_bytes,
        staged_to: plan.staging_description(),
    })
}

/// The resize may land off the exact byte asked for; nothing is placed in the region until
/// it is confirmed to be really there and unclaimed.
fn verify_freed_region(plan: &Plan, report: &mut impl FnMut(Update)) -> Result<()> {
    let partitions = Host::partitions(&plan.disk)?;
    let shrunk = partitions
        .iter()
        .find(|partition| partition.number == plan.host.number)
        .context("the system partition vanished after being resized")?;
    ensure!(
        shrunk.size < plan.shrink.current_size,
        "the resize reported success but the system partition is still {}. Nothing further has \
         been changed.",
        format_bytes(shrunk.size)
    );

    let gap = gap_after(&partitions, shrunk, plan.disk.size);
    let region = shrunk.end()..shrunk.end() + gap;
    if let Location::Partition { offset, size } = plan.staging.location {
        ensure!(
            region.contains(&offset) && offset + size <= region.end,
            "after shrinking, only {} of unallocated space is available where the {} staging \
             partition was planned. Nothing further has been changed.",
            format_bytes(gap),
            format_bytes(size)
        );
    }
    report(Update::Log(format!(
        "{} of unallocated space is available",
        format_bytes(gap)
    )));
    Ok(())
}

fn prepare_medium(
    plan: &Plan,
    report: &mut impl FnMut(Update),
    rollback: &mut Rollback,
) -> Result<(Partition, HostVolume)> {
    match plan.staging.location {
        Location::Esp => {
            let volume = Host::mount_esp(&plan.esp)?;
            report(Update::Log(format!(
                "using the EFI partition at {}",
                volume.root().display()
            )));
            Ok((plan.esp, volume))
        }
        Location::Partition { offset, size } => {
            report(Update::Log(format!(
                "creating a {} staging partition",
                format_bytes(size)
            )));
            let (partition, volume) = Host::create_staging(&plan.disk, offset, size)?;
            rollback.staging_partition_created(plan.disk.id.clone(), partition.number);
            Ok((partition, volume))
        }
    }
}

/// A stuck ESP must be reported before the user is told to reboot; a staging partition that
/// stays attached is only untidy.
fn release_medium(plan: &Plan, volume: HostVolume, report: &mut impl FnMut(Update)) -> Result<()> {
    match (volume.release(), plan.staging.location) {
        (Ok(()), _) => Ok(()),
        (Err(error), Location::Partition { .. }) => {
            report(Update::Log(format!(
                "note: the staging partition is still attached ({error:#})"
            )));
            Ok(())
        }
        (Err(error), Location::Esp) => Err(error),
    }
}
