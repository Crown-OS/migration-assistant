//! The Windows implementation of [`Platform`].

use std::borrow::Cow;
use std::path::Path;

use anyhow::{Context as _, Result, bail};
use efivar::VarManager;
use windows::Win32::System::SystemInformation::{
    FIRMWARE_TYPE, FirmwareTypeBios, FirmwareTypeUefi, GetFirmwareType,
};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
use windows::core::HSTRING;

use migration_disk::{Disk, DiskId, HostDisk, Partition, ShrinkPlan, SupportedSize};
use migration_platform::{HostOs, Platform};
use migration_preflight::{Facts, Firmware, ShrinkSupport};
use migration_staging::STAGING_LABEL;
use migration_util::APP_NAME;
use migration_util::bytes::format_bytes;

use crate::command::hidden;
use crate::volume::{self, DriveVolume};
use crate::wire::{self, HostLayout, PartitionList, RawFacts, RawSupportedSize};
use crate::{Windows, powershell, privilege};

const DEFAULT_SYSTEM_DRIVE: char = 'C';

impl Platform for Windows {
    type Volume = DriveVolume;

    fn os_name() -> Cow<'static, str> {
        Cow::Borrowed("Windows")
    }

    fn require_elevation() -> Result<()> {
        privilege::require_elevation()
    }

    fn enable_firmware_access() -> Result<()> {
        privilege::enable_system_environment_privilege()
    }

    fn open_firmware() -> Result<Box<dyn VarManager>> {
        Self::require_elevation()?;
        Self::enable_firmware_access()?;
        Ok(efivar::system())
    }

    fn locate_host() -> Result<HostDisk> {
        let drive = system_drive();
        let layout: HostLayout = powershell::run_json(&wire::locate_script(drive))
            .with_context(|| format!("could not read the partition layout of {drive}:"))?;
        let mut partitions: Vec<Partition> =
            layout.partitions.into_iter().map(Partition::from).collect();
        partitions.sort_by_key(|partition| partition.offset);
        let host = partitions
            .iter()
            .find(|partition| partition.number == layout.host_partition_number)
            .copied()
            .with_context(|| {
                format!("the partition holding {drive}: was not listed on its disk")
            })?;
        let esp = partitions.iter().copied().find(Partition::is_esp).context(
            "the Windows disk has no EFI System Partition, so it is not the disk Windows boots from",
        )?;
        let disk = Disk {
            id: DiskId::Number(layout.disk.number),
            partition_table: layout.disk.partition_table(),
            guid: layout.disk.guid,
            size: layout.disk.size,
            logical_sector_size: layout.disk.logical_sector_size,
        };
        Ok(HostDisk {
            disk,
            partitions,
            host,
            esp,
        })
    }

    fn partitions(disk: &Disk) -> Result<Vec<Partition>> {
        let list: PartitionList =
            powershell::run_json(&wire::partitions_script(disk_number(&disk.id)?))
                .with_context(|| format!("could not list the partitions on disk {}", disk.id))?;
        let mut partitions: Vec<Partition> =
            list.partitions.into_iter().map(Partition::from).collect();
        partitions.sort_by_key(|partition| partition.offset);
        Ok(partitions)
    }

    fn supported_size(disk: &Disk, host: &Partition) -> Result<SupportedSize> {
        powershell::run_json::<RawSupportedSize>(&wire::supported_size_script(
            disk_number(&disk.id)?,
            host.number,
        ))
        .map(SupportedSize::from)
        .context("Windows could not report how far its partition can shrink")
    }

    fn facts(_disk: &Disk, _host: &Partition) -> Result<Facts> {
        let raw: RawFacts = powershell::run_json(&wire::facts_script(system_drive()))
            .context("could not read Secure Boot, BitLocker and memory state")?;
        Ok(Facts {
            host: HostOs::Windows,
            firmware: firmware(),
            secure_boot: raw.secure_boot(),
            encryption: raw.encryption(),
            shrink_support: ShrinkSupport::Online,
            total_ram_bytes: raw.total_physical_memory.unwrap_or(0),
        })
    }

    fn free_space(path: &Path) -> Result<u64> {
        volume::free_space(path)
    }

    fn shrink(disk: &Disk, host: &Partition, plan: &ShrinkPlan) -> Result<()> {
        powershell::run(&wire::resize_script(
            disk_number(&disk.id)?,
            host.number,
            plan.new_size,
        ))
        .map(drop)
        .with_context(|| {
            format!(
                "Windows refused to shrink its partition to {}. Nothing has been changed.",
                format_bytes(plan.new_size)
            )
        })
    }

    fn mount_esp(_esp: &Partition) -> Result<DriveVolume> {
        DriveVolume::mount_esp()
    }

    fn mount_image(image: &Path) -> Result<DriveVolume> {
        bail!(
            "{} is a disk image. Open it in File Explorer, then start {APP_NAME} with the drive \
             letter Windows gives it, e.g. E:\\",
            image.display()
        )
    }

    fn create_staging(disk: &Disk, offset: u64, size: u64) -> Result<(Partition, DriveVolume)> {
        let number = disk_number(&disk.id)?;
        let letter = volume::free_letter()?;
        let script = wire::create_partition_script(number, offset, size, letter, STAGING_LABEL);
        let partition: Partition = powershell::run_json::<wire::RawPartition>(&script)
            .with_context(|| {
                format!(
                    "could not create the {} staging partition",
                    format_bytes(size)
                )
            })?
            .into();
        Ok((
            partition,
            DriveVolume::assigned(letter, number, partition.number),
        ))
    }

    fn delete_partition(disk: &DiskId, number: u32) -> Result<()> {
        powershell::run(&wire::delete_partition_script(disk_number(disk)?, number))
            .map(drop)
            .with_context(|| format!("could not remove partition {number} from disk {disk}"))
    }

    fn restart() -> Result<()> {
        hidden("shutdown")
            .args(["/r", "/t", "0"])
            .spawn()
            .context("could not ask Windows to restart")?;
        Ok(())
    }

    /// Also shown in a message box: a double-clicked program has no visible stderr.
    fn report_fatal(message: &str) {
        eprintln!("{APP_NAME}: {message}");
        // SAFETY: both strings outlive the call; no owner window exists yet.
        unsafe {
            let _ = MessageBoxW(
                None,
                &HSTRING::from(message),
                &HSTRING::from(APP_NAME),
                MB_OK | MB_ICONERROR,
            );
        }
    }
}

fn disk_number(disk: &DiskId) -> Result<u32> {
    match disk {
        DiskId::Number(number) => Ok(*number),
        DiskId::DevicePath(path) => bail!(
            "the Windows backend addresses disks by number, not by device path {}",
            path.display()
        ),
    }
}

fn system_drive() -> char {
    std::env::var("SystemDrive")
        .ok()
        .and_then(|drive| drive.chars().next())
        .filter(char::is_ascii_alphabetic)
        .map_or(DEFAULT_SYSTEM_DRIVE, |letter| letter.to_ascii_uppercase())
}

fn firmware() -> Firmware {
    let mut kind = FIRMWARE_TYPE::default();
    // SAFETY: `kind` is a live out-param of the expected type.
    match unsafe { GetFirmwareType(&mut kind) } {
        Ok(()) if kind == FirmwareTypeUefi => Firmware::Uefi,
        Ok(()) if kind == FirmwareTypeBios => Firmware::Bios,
        _ => Firmware::Unknown,
    }
}
