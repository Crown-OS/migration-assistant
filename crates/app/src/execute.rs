//! The last write schedules a one-time boot. A pending journal prevents automatic retries.
use anyhow::{Context as _, Result, ensure};
use install_plan::Region;
use install_recovery::{Checkpoint, Journal};
use migration_disk::Partition;
use migration_nvram::{BootTarget, KernelCmdline};
use migration_payload::Source;
use migration_platform::{Platform, Volume};
use migration_staging::Location;
use migration_util::bytes::{MIB, format_bytes};

use crate::machine::largest_gap;
use crate::rollback::Rollback;
use crate::{Plan, Stage, Success, Update, survey};

pub fn execute<P: Platform>(plan: &Plan, payload: &Source, mut report: impl FnMut(Update)) {
    let mut rollback = Rollback::default();
    match run::<P>(plan, payload, &mut report, &mut rollback) {
        Ok(success) => report(Update::Finished(success)),
        Err(error) => {
            let mut message = format!("{error:#}");
            if rollback.journal.is_some()
                && let Ok(path) = P::journal_path()
            {
                message.push_str(&format!(
                    " Check the disk and firmware before another attempt. Recovery record at {}.",
                    path.display()
                ));
            }
            report(Update::Log(format!("failed: {message}")));
            let rolled_back = rollback.run::<P>(plan);
            report(Update::Failed {
                message,
                rolled_back,
            });
        }
    }
}

fn run<P: Platform>(
    plan: &Plan,
    payload: &Source,
    report: &mut impl FnMut(Update),
    rollback: &mut Rollback,
) -> Result<Success> {
    report(Update::Log(
        "Checking the CrownOS files and disk layout.".to_owned(),
    ));
    payload.verify_signed()?;
    let (platform, release) = payload.identity()?;
    let target = BootTarget::for_payload(platform, payload.boot_file())?;
    let payload_size = payload.size()?;
    let refreshed = survey::<P>(payload_size)?;
    let reviewed = Plan::build(&refreshed, plan.shrink.freed_bytes, plan.locale.clone())?;
    ensure!(
        reviewed == *plan,
        "The disk layout, required space or installer has changed. Review the installation again."
    );
    P::check_helpers(plan.needs_resize(), plan.staging.location.is_reclaimable())?;
    let mut firmware = migration_nvram::open::<P>()?;
    migration_nvram::ensure_available(firmware.as_ref())?;
    let disk = plan.disk.guid.context("The system disk has no GUID.")?;
    let host = plan
        .host
        .partuuid
        .context("The host partition has no PARTUUID.")?;
    let esp = plan
        .esp
        .partuuid
        .context("The EFI partition has no PARTUUID.")?;
    rollback.journal = Some(Journal::begin(
        &P::journal_path()?,
        &Checkpoint::Reviewed {
            disk,
            host,
            esp,
            original_bytes: plan.host.size,
            planned_bytes: plan.shrink.new_size,
            start: plan.shrink.free_start,
            allocation: plan.shrink.freed_bytes,
            platform: platform.to_owned(),
            release: release.to_owned(),
        },
    )?);
    if plan.needs_resize() {
        report(Update::Stage(Stage::Shrinking));
        report(Update::Log(format!(
            "Shrinking the system partition to {}.",
            format_bytes(plan.shrink.new_size)
        )));
        rollback.record(Checkpoint::ResizeStarted)?;
        P::shrink(&plan.disk, &plan.host, &plan.shrink)?;
    }
    verify_layout::<P>(plan, None)?;
    rollback.record(Checkpoint::SpaceVerified)?;

    report(Update::Stage(Stage::CreatingStaging));
    let (boot_partition, volume) = prepare_medium::<P>(plan, rollback)?;
    let staging_partuuid = boot_partition
        .partuuid
        .context("The installer partition has no PARTUUID.")?;
    let copy_result = (|| -> Result<()> {
        let total = payload_size.total();
        let available = P::free_space(volume.root())?;
        ensure!(
            (total + MIB..=boot_partition.size).contains(&available),
            "The free space on the installation volume is insufficient or inconsistent with its size."
        );
        rollback.record(Checkpoint::CopyStarted {
            partition: staging_partuuid,
        })?;
        report(Update::Stage(Stage::CopyingPayload));
        migration_payload::stage(payload, volume.root(), payload_size, |progress| {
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
            .oobe(staging_partuuid, platform, release)
            .to_json()
            .context("Could not build the installation handoff.")?;
        let written = migration_payload::write_oobe(volume.root(), &json)?;
        payload.verify_staged(volume.root())?;
        ensure!(
            std::fs::read_to_string(&written)? == json,
            "Could not verify the installation handoff."
        );
        Ok(())
    })();
    if let Err(error) = volume.release() {
        rollback.temporary = None;
        return Err(error.context("The installer volume did not detach cleanly. Keep it in place."));
    }
    copy_result?;
    rollback.record(Checkpoint::PayloadVerified)?;
    verify_layout::<P>(plan, rollback.temporary)?;
    migration_nvram::ensure_available(firmware.as_ref())?;

    let cmdline = KernelCmdline {
        staging_partuuid,
        auto_install: plan.auto_install(),
        target,
    };
    report(Update::Stage(Stage::WritingBootEntry));
    let entry = migration_nvram::install(
        firmware.as_mut(),
        &boot_partition,
        plan.disk.logical_sector_size,
        &cmdline,
        |entry| {
            rollback.record(Checkpoint::BootWriteStarted { entry })?;
            // Firmware can accept a write and still return an error. Keep the boot target intact.
            rollback.temporary = None;
            Ok(())
        },
    )?;
    rollback.record(Checkpoint::BootScheduled { entry: entry.id })?;
    report(Update::Log(format!(
        "Created {} and scheduled it to run once.",
        entry.variable_name
    )));
    Ok(Success {
        allocated_bytes: plan.shrink.freed_bytes,
        staged_to: plan.staging_description(),
    })
}

pub(crate) fn verify_layout<P: Platform>(plan: &Plan, temporary: Option<Partition>) -> Result<()> {
    let layout = P::locate_host()?;
    largest_gap(&layout)?;
    let host = Partition {
        size: plan.shrink.new_size,
        ..plan.host
    };
    let mut expected = plan.original.clone();
    let original_host = expected
        .iter_mut()
        .find(|p| **p == plan.host)
        .context("Missing original host partition.")?;
    *original_host = host;
    if let Some(partition) = temporary {
        expected.push(partition);
        expected.sort_by_key(|p| p.offset);
    }
    ensure!(
        layout.disk == plan.disk
            && layout.host == host
            && layout.esp == plan.esp
            && layout.partitions == expected,
        "The disk or its partition layout differs from the reviewed plan."
    );
    let required = Region {
        start: plan.shrink.free_start,
        size: plan.staging.room_for_root,
    };
    ensure!(
        required.size <= plan.disk.size.saturating_sub(required.start)
            && expected.iter().all(|part| !required.overlaps(Region {
                start: part.offset,
                size: part.size
            })),
        "The space selected for CrownOS is no longer unallocated."
    );
    Ok(())
}

fn prepare_medium<P: Platform>(
    plan: &Plan,
    rollback: &mut Rollback,
) -> Result<(Partition, P::Volume)> {
    match plan.staging.location {
        Location::Esp => Ok((plan.esp, P::mount_esp(&plan.esp)?)),
        Location::Partition { offset, size } => {
            rollback.record(Checkpoint::CreateStarted { offset, size })?;
            let (partition, volume) = P::create_staging(&plan.disk, offset, size)?;
            ensure!(
                partition.offset == offset
                    && partition.size == size
                    && partition.type_guid
                        == Some(uuid::uuid!("ebd0a0a2-b9e5-4433-87c0-68b6b72699c7")),
                "The new partition differs from the approved staging area."
            );
            verify_layout::<P>(plan, Some(partition))?;
            rollback.temporary = Some(partition);
            Ok((partition, volume))
        }
    }
}
