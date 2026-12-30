//! Building, writing and verifying the `Boot####` entry and `BootNext`.

use anyhow::{Context as _, Result, anyhow, bail, ensure};
use efivar::VarManager;
use efivar::boot::{
    BootEntry, BootEntryAttributes, BootVarName as _, EFIHardDrive, EFIHardDriveType, FilePath,
    FilePathList,
};
use efivar::efi::{Variable, VariableFlags};
use uuid::Uuid;

use super::KernelCmdline;
use migration_disk::Partition;
use migration_util::APP_NAME;

const BOOT_NEXT: &str = "BootNext";

/// Firmware in the field misbehaves long before `0xFFFF`; bounding the search also keeps a
/// corrupt variable store from becoming a 65,536-step loop.
const MAX_BOOT_ID: u16 = 0x01FF;

/// `MBRType` 0x02: the disk carries a GPT.
const GPT_PARTITION_FORMAT: u8 = 0x02;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledEntry {
    pub id: u16,
    pub variable_name: String,
    pub cmdline: String,
    /// Whether the partition node was copied from an existing firmware entry.
    pub reused_firmware_node: bool,
}

/// Writes the entry, reads it back, and only then sets `BootNext`, so `BootNext` never names
/// an entry that does not exist.
pub fn install(
    manager: &mut dyn VarManager,
    boot_partition: &Partition,
    logical_sector_size: u32,
    cmdline: &KernelCmdline,
    mut record_intent: impl FnMut(u16) -> Result<()>,
) -> Result<InstalledEntry> {
    ensure!(
        !cmdline.auto_install && boot_partition.partuuid == Some(cmdline.staging_partuuid),
        "The firmware request does not match a confirmed installation target."
    );
    ensure_no_boot_next(manager)?;
    let existing = existing_boot_ids(manager)?;
    let id = next_free_boot_id(&existing).context(
        "this PC's firmware has no free boot entry slots. Removing an unused entry from the \
         firmware's boot menu will make room.",
    )?;

    let expected = hard_drive_node(boot_partition, logical_sector_size)?;
    let reused = boot_partition
        .partuuid
        .and_then(|partuuid| firmware_node_for(manager, &existing, partuuid))
        .filter(|node| node == &expected);
    let reused_firmware_node = reused.is_some();
    let hard_drive = match reused {
        Some(node) => node,
        None => expected,
    };

    let entry = build_entry(hard_drive, cmdline);
    let variable_name = id.boot_var_name();
    ensure!(
        !manager.exists(&Variable::new(&variable_name))?,
        "The selected boot slot is already in use."
    );
    record_intent(id)?;
    manager
        .add_boot_entry(id, entry.clone())
        .map_err(|error| anyhow!("could not write the {variable_name} boot entry: {error}"))?;

    // A failed firmware write can still take effect. Preserve both entries for recovery.
    verify_and_boot_next(manager, id, &variable_name, &entry)?;
    Ok(InstalledEntry {
        id,
        variable_name,
        cmdline: cmdline.render(),
        reused_firmware_node,
    })
}

/// Firmware may reject or mangle a load option; finding out before the reboot is the
/// difference between an error message and an unbootable restart.
fn verify_and_boot_next(
    manager: &mut dyn VarManager,
    id: u16,
    variable_name: &str,
    entry: &BootEntry,
) -> Result<()> {
    let written = BootEntry::read(manager, &Variable::new(variable_name))
        .map_err(|error| anyhow!("wrote {variable_name} but could not read it back: {error}"))?;
    ensure!(
        &written == entry,
        "this PC's firmware did not store the boot entry's kernel command line correctly. Nothing \
         has been set to boot from it."
    );
    ensure_no_boot_next(manager)?;
    set_boot_next(manager, id)
}

fn ensure_no_boot_next(manager: &dyn VarManager) -> Result<()> {
    ensure!(
        !manager.exists(&Variable::new(BOOT_NEXT))?,
        "The firmware already has a pending one-time boot entry. Resolve it before installation."
    );
    Ok(())
}

pub fn ensure_available(manager: &dyn VarManager) -> Result<()> {
    ensure_no_boot_next(manager)?;
    let existing = existing_boot_ids(manager)?;
    ensure!(
        next_free_boot_id(&existing).is_some(),
        "No free firmware slots are available."
    );
    Ok(())
}

fn next_free_boot_id(existing: &[u16]) -> Option<u16> {
    (0..=MAX_BOOT_ID).find(|candidate| !existing.contains(candidate))
}

fn existing_boot_ids(manager: &dyn VarManager) -> Result<Vec<u16>> {
    let variables = manager
        .get_all_vars()
        .map_err(|error| anyhow!("could not list this PC's firmware variables: {error}"))?;
    let mut reserved: Vec<u16> = variables
        .filter(|variable| variable.vendor().is_efi())
        .filter_map(|variable| variable.boot_var_id())
        .collect();
    match manager.read(&Variable::new("BootOrder")) {
        Ok((order, _)) => {
            ensure!(
                order.len().is_multiple_of(2),
                "The firmware boot order is invalid."
            );
            reserved.extend(
                order
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .copied()
                    .map(u16::from_le_bytes),
            );
        }
        Err(efivar::Error::VarNotFound { .. }) => {}
        Err(error) => return Err(error.into()),
    }
    Ok(reserved)
}

/// A partition node the firmware itself wrote for `partuuid`, from any existing entry. Bytes
/// the firmware produced are bytes it accepts; synthesis is the fallback.
fn firmware_node_for(
    manager: &dyn VarManager,
    ids: &[u16],
    partuuid: Uuid,
) -> Option<EFIHardDrive> {
    ids.iter()
        .filter_map(|id| BootEntry::read(manager, &Variable::new(&id.boot_var_name())).ok())
        .filter_map(|entry| entry.file_path_list)
        .map(|list| list.hard_drive)
        .find(|node| node.partition_sig == partuuid)
}

/// Start and size are in LBAs, not bytes; bytes describe a partition far off the disk's end,
/// which firmware rejects silently.
fn hard_drive_node(partition: &Partition, logical_sector_size: u32) -> Result<EFIHardDrive> {
    ensure!(
        logical_sector_size > 0,
        "the disk reported a logical sector size of zero"
    );
    let sector = u64::from(logical_sector_size);
    let partition_sig = partition
        .partuuid
        .context("the partition has no GUID, so no boot entry can point at it")?;
    Ok(EFIHardDrive {
        partition_number: partition.number,
        partition_start: partition.offset / sector,
        partition_size: partition.size / sector,
        partition_sig,
        format: GPT_PARTITION_FORMAT,
        sig_type: EFIHardDriveType::Gpt,
    })
}

/// `LOAD_OPTION_ACTIVE` only: `CATEGORY_APP` entries are hidden from `BootNext` by some
/// firmware.
fn build_entry(hard_drive: EFIHardDrive, cmdline: &KernelCmdline) -> BootEntry {
    BootEntry {
        attributes: BootEntryAttributes::LOAD_OPTION_ACTIVE,
        description: APP_NAME.to_owned(),
        file_path_list: Some(FilePathList {
            file_path: FilePath {
                path: cmdline.target.file().efi_path(),
            },
            hard_drive,
        }),
        optional_data: cmdline.encode(),
    }
}

fn set_boot_next(manager: &mut dyn VarManager, id: u16) -> Result<()> {
    manager
        .write(
            &Variable::new(BOOT_NEXT),
            VariableFlags::default(),
            &id.to_le_bytes(),
        )
        .map_err(|error| anyhow!("could not set BootNext to {id:04X}: {error}"))?;
    if read_boot_next(manager) != Some(id) {
        bail!("this PC's firmware did not accept the one-time boot setting");
    }
    Ok(())
}

fn read_boot_next(manager: &dyn VarManager) -> Option<u16> {
    let (value, _) = manager.read(&Variable::new(BOOT_NEXT)).ok()?;
    Some(u16::from_le_bytes(value.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cmdline::fixtures::cmdline;
    use migration_disk::fixtures::{ESP_PARTUUID, esp};
    use migration_util::bytes::{GIB, MIB};
    use migration_util::utf16::decode_utf16le;

    fn esp_node(sector: u32) -> EFIHardDrive {
        hard_drive_node(&esp(260 * MIB), sector).expect("builds")
    }

    #[test]
    fn the_first_free_boot_id_is_chosen_and_gaps_are_reused() {
        assert_eq!(next_free_boot_id(&[]), Some(0));
        assert_eq!(next_free_boot_id(&[0, 1, 2]), Some(3));
        assert_eq!(next_free_boot_id(&[3, 0, 2]), Some(1));
    }

    #[test]
    fn a_full_range_yields_no_id_rather_than_wrapping() {
        let all: Vec<u16> = (0..=MAX_BOOT_ID).collect();
        assert_eq!(next_free_boot_id(&all), None);
    }

    #[test]
    fn the_hard_drive_node_converts_bytes_to_lbas() {
        let node = esp_node(512);
        assert_eq!(node.partition_start, MIB / 512);
        assert_eq!(node.partition_size, 260 * MIB / 512);
        assert_eq!(node.partition_number, 1);
        assert_eq!(node.format, GPT_PARTITION_FORMAT);
        assert_eq!(node.sig_type, EFIHardDriveType::Gpt);
        assert_eq!(node.partition_sig, ESP_PARTUUID);
    }

    #[test]
    fn a_4k_sector_disk_gets_an_eighth_of_the_512_byte_lba_count() {
        assert_eq!(esp_node(4096).partition_size, 260 * MIB / 4096);
    }

    #[test]
    fn a_multi_terabyte_partition_converts_cleanly() {
        let big = Partition {
            offset: 2048 * GIB,
            size: 4096 * GIB,
            ..esp(MIB)
        };
        let node = hard_drive_node(&big, 512).expect("builds");
        assert_eq!(node.partition_start, 2048 * GIB / 512);
        assert_eq!(node.partition_size, 4096 * GIB / 512);
    }

    #[test]
    fn unusable_partitions_are_refused() {
        assert!(hard_drive_node(&esp(MIB), 0).is_err());
        assert!(
            hard_drive_node(
                &Partition {
                    partuuid: None,
                    ..esp(MIB)
                },
                512
            )
            .is_err()
        );
    }

    #[test]
    fn the_entry_is_active_visible_and_names_the_kernel() {
        let entry = build_entry(esp_node(512), &cmdline());
        assert!(
            entry
                .attributes
                .contains(BootEntryAttributes::LOAD_OPTION_ACTIVE)
        );
        assert!(
            !entry
                .attributes
                .contains(BootEntryAttributes::LOAD_OPTION_HIDDEN)
        );
        assert_eq!(entry.description, APP_NAME);
        let list = entry.file_path_list.expect("names a file");
        assert_eq!(
            list.file_path.path,
            "\\EFI\\ArchStage\\boot\\x86_64\\vmlinuz-linux"
        );
    }

    #[test]
    fn the_entry_round_trips_through_its_wire_format() {
        let entry = build_entry(esp_node(512), &cmdline());
        let parsed = BootEntry::parse(entry.to_bytes()).expect("parses back");
        assert_eq!(parsed.description, entry.description);
        assert_eq!(parsed.attributes, entry.attributes);
        assert_eq!(parsed.optional_data, entry.optional_data);
        let (want, got) = (
            entry.file_path_list.expect("built with one"),
            parsed.file_path_list.expect("parsed one back"),
        );
        assert_eq!(got.file_path.path, want.file_path.path);
        assert_eq!(got.hard_drive.partition_sig, want.hard_drive.partition_sig);
        assert_eq!(
            got.hard_drive.partition_start,
            want.hard_drive.partition_start
        );
        assert_eq!(
            got.hard_drive.partition_size,
            want.hard_drive.partition_size
        );
        let text = decode_utf16le(&parsed.optional_data);
        assert_eq!(text.trim_end_matches('\0'), cmdline().render());
    }
}
