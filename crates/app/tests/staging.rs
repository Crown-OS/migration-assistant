mod support;

use anyhow::{Context, Result};
use migration_app::{DiskRegion, Plan, Update, execute, survey};
use migration_oobe::{Locale, Oobe};
use migration_payload::{OOBE_PATH, Source};
use migration_platform::Platform;
use migration_util::bytes::GIB;
use std::fs;
use support::{Fake, prepare, with_state};

fn plan(source: &Source) -> Result<Plan> {
    let machine = survey::<Fake>(source.size()?)?;
    Plan::build(&machine, 50 * GIB, Locale::default())
}

fn run(plan: &Plan, source: &Source) -> Result<Update> {
    let mut last = None;
    execute::<Fake>(plan, source, |update| last = Some(update));
    last.context("Expected an outcome")
}

#[test]
fn unallocated_space_works_on_non_resizable_hosts_and_preserves_boot_order() -> Result<()> {
    let (root, source) = prepare(true)?;
    let machine = survey::<Fake>(source.size()?)?;
    let review = plan(&source)?;
    assert!(!review.needs_resize());
    assert!(review.summary("Test").join(" ").contains("unallocated"));
    let regions = machine.disk_regions(review.shrink.freed_bytes);
    assert!(regions.contains(&(DiskRegion::HostKeeps, machine.host.size)));
    assert_eq!(
        regions.iter().map(|(_, bytes)| bytes).sum::<u64>(),
        machine.disk.size
    );
    let outcome = run(&review, &source)?;
    assert!(matches!(outcome, Update::Finished(_)), "{outcome:?}");
    with_state(|s| {
        assert_eq!(s.resized, 0);
        assert_eq!(s.firmware["BootOrder"], [0, 0]);
        assert_eq!(s.firmware["BootNext"], [1, 0]);
        assert!(s.firmware.contains_key("Boot0001"));
    });
    let stage = root.path().join("stage");
    source.verify_staged(&stage)?;
    let oobe = Oobe::from_json(&fs::read_to_string(stage.join(OOBE_PATH))?)?;
    assert_eq!(oobe.host_os, "linux");
    assert!(!oobe.install.auto_install);
    assert_eq!(
        oobe.target.expected_free_bytes,
        review.staging.room_for_root
    );
    assert!(fs::read_to_string(Fake::journal_path()?)?.contains("boot_scheduled"));
    assert!(survey::<Fake>(source.size()?).is_err());
    Ok(())
}

#[test]
fn an_interrupted_resize_is_never_repeated() -> Result<()> {
    let (_root, source) = prepare(false)?;
    let review = plan(&source)?;
    with_state(|s| s.stop_after_resize = true);
    for _ in 0..2 {
        assert!(matches!(run(&review, &source)?, Update::Failed { .. }));
    }
    assert_eq!(with_state(|s| s.resized), 1);
    let journal = fs::read_to_string(Fake::journal_path()?)?;
    assert!(journal.contains("resize_started"));
    assert!(!journal.contains("space_verified"));
    Ok(())
}

#[test]
fn a_stale_review_or_pending_boot_blocks_all_writes() -> Result<()> {
    let (_root, source) = prepare(false)?;
    let review = plan(&source)?;
    with_state(|s| s.layout.disk.guid = Some(uuid::Uuid::new_v4()));
    assert!(matches!(run(&review, &source)?, Update::Failed { .. }));
    with_state(|s| {
        s.layout.disk.guid = review.disk.guid;
        s.firmware.insert("BootNext".to_owned(), vec![9, 0]);
    });
    assert!(matches!(run(&review, &source)?, Update::Failed { .. }));
    assert!(!Fake::journal_path()?.try_exists()?);
    assert_eq!(with_state(|s| s.resized), 0);
    assert_eq!(with_state(|s| s.firmware["BootNext"].clone()), [9, 0]);
    Ok(())
}

#[test]
fn changed_payload_is_refused_before_resize() -> Result<()> {
    let (_root, source) = prepare(false)?;
    let review = plan(&source)?;
    let path = source.path(source.boot_file());
    let mut bytes = fs::read(&path)?;
    bytes[4] = 1;
    fs::write(path, bytes)?;
    assert!(matches!(run(&review, &source)?, Update::Failed { .. }));
    assert!(!Fake::journal_path()?.try_exists()?);
    assert_eq!(with_state(|s| s.resized), 0);
    Ok(())
}

#[test]
fn before_firmware_only_the_new_partition_is_removed() -> Result<()> {
    let (_root, source) = prepare(false)?;
    let review = plan(&source)?;
    with_state(|s| s.no_space = true);
    assert!(matches!(run(&review, &source)?, Update::Failed { .. }));
    with_state(|s| {
        assert_eq!(s.layout.host.size, review.shrink.new_size);
        assert!(s.new_stage.is_none());
        assert!(!s.firmware.contains_key("BootNext"));
    });
    assert!(fs::read_to_string(Fake::journal_path()?)?.contains("temporary_partition_removed"));
    Ok(())
}

#[test]
fn uncertain_firmware_writes_never_remove_the_boot_target() -> Result<()> {
    let (_root, source) = prepare(false)?;
    let review = plan(&source)?;
    with_state(|s| s.boot_readback_error = true);
    assert!(matches!(run(&review, &source)?, Update::Failed { .. }));
    with_state(|s| {
        assert!(s.new_stage.is_some());
        assert!(s.firmware.contains_key("BootNext"));
        assert_eq!(s.resized, 1);
    });
    let journal = fs::read_to_string(Fake::journal_path()?)?;
    assert!(journal.contains("boot_write_started"));
    assert!(!journal.contains("boot_scheduled"));
    Ok(())
}

#[test]
fn a_still_mounted_partition_is_never_removed() -> Result<()> {
    let (_root, source) = prepare(false)?;
    let review = plan(&source)?;
    with_state(|s| s.stuck = true);
    assert!(matches!(run(&review, &source)?, Update::Failed { .. }));
    assert!(with_state(
        |s| s.new_stage.is_some() && !s.firmware.contains_key("BootNext")
    ));
    Ok(())
}

#[test]
fn a_small_gap_can_use_the_esp_without_resizing_the_host() -> Result<()> {
    let (root, source) = prepare(true)?;
    with_state(|state| {
        state.esp_free = 257 * migration_util::bytes::MIB;
        state.layout.disk.size = state.layout.host.end() + 24 * GIB + migration_util::bytes::MIB;
    });
    let machine = survey::<Fake>(source.size()?)?;
    assert_eq!(machine.min_allocation(), 24 * GIB);
    assert_eq!(machine.max_allocation(), 24 * GIB);
    let review = Plan::build(&machine, 24 * GIB, Locale::default())?;
    assert!(!review.needs_resize());
    assert!(matches!(run(&review, &source)?, Update::Finished(_)));
    source.verify_staged(&root.path().join("esp"))?;
    assert!(with_state(|s| s.new_stage.is_none() && s.resized == 0));
    Ok(())
}

#[test]
fn a_replaced_temporary_partition_is_never_removed_or_booted() -> Result<()> {
    let (_root, source) = prepare(false)?;
    let review = plan(&source)?;
    let mut last = None;
    execute::<Fake>(&review, &source, |update| {
        if matches!(update, Update::Progress { .. }) {
            with_state(|state| {
                if let Some(partition) = state.layout.partitions.last_mut() {
                    partition.partuuid = Some(uuid::Uuid::new_v4());
                }
            });
        }
        last = Some(update);
    });
    assert!(matches!(last, Some(Update::Failed { .. })));
    assert!(with_state(
        |s| s.new_stage.is_some() && !s.firmware.contains_key("BootNext")
    ));
    Ok(())
}

#[test]
fn a_stale_efi_tree_or_impossible_volume_size_blocks_preparation() -> Result<()> {
    let (root, source) = prepare(false)?;
    with_state(|state| state.esp_free = GIB);
    assert!(survey::<Fake>(source.size()?).is_err());
    with_state(|state| state.esp_free = 0);
    fs::create_dir_all(root.path().join("esp").join(migration_payload::BASE_DIR))?;
    assert!(survey::<Fake>(source.size()?).is_err());
    assert!(!Fake::journal_path()?.try_exists()?);
    Ok(())
}
