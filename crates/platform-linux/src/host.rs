//! The Linux implementation of [`Platform`].
//!
//! Only btrfs can shrink while mounted, so a running system on ext4, xfs, LVM or LUKS is
//! reported as a preflight blocker rather than attempted.

use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context as _, Result, bail, ensure};
use efivar::VarManager;
use uuid::Uuid;

use super::Linux;
use super::command::{run, run_if_success, run_with_input};
use super::mount::Mount;
use super::session;
use super::wire::{self, BlockDevice, LSBLK_COLUMNS, Lsblk, RootStack};
use migration_disk::{
    Disk, DiskId, HostDisk, Partition, PartitionTable, ShrinkPlan, SupportedSize,
};
use migration_platform::{HostOs, Platform};
use migration_preflight::{Encryption, Facts, Firmware, ShrinkSupport};
use migration_staging::STAGING_LABEL;
use migration_util::APP_NAME;
use migration_util::bytes::format_bytes;

const ROOT_MOUNT: &str = "/";
const OS_RELEASE: &str = "/etc/os-release";
const MEMINFO: &str = "/proc/meminfo";
const EFI_FIRMWARE_DIR: &str = "/sys/firmware/efi";
const EFIVARS_DIR: &str = "/sys/firmware/efi/efivars";
const SECURE_BOOT_VARIABLE: &str =
    "/sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d0-aa0d-00e098032b8c";
const BASIC_DATA_TYPE: &str = "EBD0A0A2-B9E5-4433-87C0-68B6B72699C7";
const DEFAULT_SECTOR_BYTES: u32 = 512;

struct RootFilesystem {
    filesystem: String,
    stack: RootStack,
}

impl Platform for Linux {
    type Volume = Mount;

    fn os_name() -> Cow<'static, str> {
        fs::read_to_string(OS_RELEASE)
            .ok()
            .and_then(|text| wire::os_name(&text).map(str::to_owned))
            .map_or(Cow::Borrowed("Linux"), Cow::Owned)
    }

    fn require_elevation() -> Result<()> {
        ensure!(
            rustix::process::geteuid().is_root(),
            "{APP_NAME} has to run as root: resizing a partition and writing a UEFI boot entry \
             both need it. Start it with `sudo` or `pkexec`."
        );
        Ok(())
    }

    fn adopt_invoking_desktop() {
        session::adopt_invoking_desktop();
    }

    fn enable_firmware_access() -> Result<()> {
        Ok(())
    }

    fn open_firmware() -> Result<Box<dyn VarManager>> {
        Self::require_elevation()?;
        let populated = fs::read_dir(EFIVARS_DIR).is_ok_and(|mut entries| entries.next().is_some());
        ensure!(
            populated,
            "UEFI variables are not available at {EFIVARS_DIR}: this PC did not boot in UEFI mode, \
             or efivarfs is not mounted"
        );
        Ok(efivar::system())
    }

    fn locate_host() -> Result<HostDisk> {
        let root = root_filesystem()?;
        let tree = lsblk(&root.stack.disk)?;
        let device = whole_disk(&tree)?;
        let host = device
            .children
            .iter()
            .find(|child| child.path == root.stack.partition)
            .and_then(BlockDevice::to_partition)
            .with_context(|| {
                format!(
                    "{} is not a partition on {}",
                    root.stack.partition.display(),
                    device.path.display()
                )
            })?;
        let partitions = device.partitions();
        let esp = partitions
            .iter()
            .copied()
            .find(Partition::is_esp)
            .with_context(|| {
                format!(
                    "{} has no EFI System Partition, so this PC cannot boot in UEFI mode from it",
                    device.path.display()
                )
            })?;
        Ok(HostDisk {
            disk: to_disk(device),
            partitions,
            host,
            esp,
        })
    }

    fn partitions(disk: &Disk) -> Result<Vec<Partition>> {
        Ok(whole_disk(&lsblk(device_path(&disk.id)?)?)?.partitions())
    }

    fn supported_size(_disk: &Disk, host: &Partition) -> Result<SupportedSize> {
        let root = root_filesystem()?;
        if root.stack.encrypted
            || root.stack.shrink_support(&root.filesystem) != ShrinkSupport::Online
        {
            return Ok(SupportedSize {
                min: host.size,
                max: 0,
            });
        }
        let output =
            run(Command::new("btrfs").args(["inspect-internal", "min-dev-size", ROOT_MOUNT]))?;
        let min = wire::min_dev_size(&output).with_context(|| {
            format!("could not understand `btrfs inspect-internal min-dev-size`: {output}")
        })?;
        Ok(SupportedSize {
            min,
            max: host.size,
        })
    }

    fn facts(_disk: &Disk, _host: &Partition) -> Result<Facts> {
        let root = root_filesystem()?;
        Ok(Facts {
            host: HostOs::Linux,
            firmware: if Path::new(EFI_FIRMWARE_DIR).is_dir() {
                Firmware::Uefi
            } else {
                Firmware::Bios
            },
            secure_boot: wire::secure_boot(fs::read(SECURE_BOOT_VARIABLE).ok().as_deref()),
            encryption: if root.stack.encrypted {
                Encryption::Active
            } else {
                Encryption::None
            },
            shrink_support: root.stack.shrink_support(&root.filesystem),
            total_ram_bytes: fs::read_to_string(MEMINFO)
                .ok()
                .and_then(|text| wire::mem_total(&text))
                .unwrap_or(0),
        })
    }

    fn free_space(path: &Path) -> Result<u64> {
        let stats = rustix::fs::statvfs(path)
            .with_context(|| format!("could not read the free space on {}", path.display()))?;
        Ok(stats.f_bavail * stats.f_frsize)
    }

    /// Filesystem first, then the partition: stopping between the two leaves a smaller
    /// filesystem inside an unchanged partition, which loses nothing.
    fn shrink(disk: &Disk, host: &Partition, plan: &ShrinkPlan) -> Result<()> {
        let disk_device = device_path(&disk.id)?;
        run(Command::new("btrfs")
            .args(["filesystem", "resize"])
            .arg(plan.new_size.to_string())
            .arg(ROOT_MOUNT))
        .with_context(|| {
            format!(
                "btrfs refused to shrink the root filesystem to {}. Nothing has been changed.",
                format_bytes(plan.new_size)
            )
        })?;

        let sectors = plan.new_size / u64::from(disk.logical_sector_size);
        let number = host.number.to_string();
        run_with_input(
            Command::new("sfdisk").args(["--no-reread", "--no-tell-kernel", "-N", &number]).arg(disk_device),
            &format!(",{sectors}\n"),
        )
        .context("the filesystem was shrunk but the partition table could not be updated; no data was lost")?;
        run(Command::new("partx")
            .args(["--update", "--nr", &number])
            .arg(disk_device))?;
        Ok(())
    }

    fn mount_esp(esp: &Partition) -> Result<Mount> {
        let partuuid = esp.partuuid.context("the EFI partition has no PARTUUID")?;
        let mounted_at = run_if_success(
            Command::new("findmnt")
                .args(["--noheadings", "--output", "TARGET", "--source"])
                .arg(format!("PARTUUID={partuuid}")),
        )?;
        match mounted_at
            .as_deref()
            .and_then(|targets| targets.lines().next())
        {
            Some(target) => Ok(Mount::existing(PathBuf::from(target.trim()))),
            None => Mount::temporary(&by_partuuid(partuuid), "esp"),
        }
    }

    fn mount_image(image: &Path) -> Result<Mount> {
        Mount::image(image)
    }

    fn create_staging(disk: &Disk, offset: u64, size: u64) -> Result<(Partition, Mount)> {
        let disk_device = device_path(&disk.id)?;
        let sector = u64::from(disk.logical_sector_size);
        let before = on_disk_entries(disk)?;
        run_with_input(
            Command::new("sfdisk")
                .args(["--no-reread", "--no-tell-kernel", "--append"])
                .arg(disk_device),
            &format!(
                "start={}, size={}, type={BASIC_DATA_TYPE}\n",
                offset / sector,
                size / sector
            ),
        )
        .with_context(|| {
            format!(
                "could not create the {} staging partition",
                format_bytes(size)
            )
        })?;

        let (number, partuuid) = on_disk_entries(disk)?
            .into_iter()
            .find(|(number, _)| before.iter().all(|(existing, _)| existing != number))
            .context(
                "the staging partition was written but cannot be found in the partition table",
            )?;
        run(Command::new("partx")
            .args(["--add", "--nr", &number.to_string()])
            .arg(disk_device))?;

        let tree = lsblk(disk_device)?;
        let device = whole_disk(&tree)?
            .child_numbered(number)
            .with_context(|| format!("the kernel does not show staging partition {number}"))?
            .path
            .clone();
        run(Command::new("mkfs.fat")
            .args(["-F", "32", "-n", STAGING_LABEL])
            .arg(&device))?;

        let partition = Partition {
            number,
            offset,
            size,
            partuuid,
            type_guid: Uuid::parse_str(BASIC_DATA_TYPE).ok(),
        };
        Ok((partition, Mount::temporary(&device, "staging")?))
    }

    fn delete_partition(disk: &DiskId, number: u32) -> Result<()> {
        let disk_device = device_path(disk)?;
        let number = number.to_string();
        run(Command::new("partx")
            .args(["--delete", "--nr", &number])
            .arg(disk_device))?;
        run(Command::new("sfdisk")
            .args(["--no-reread", "--no-tell-kernel", "--delete"])
            .arg(disk_device)
            .arg(&number))?;
        Ok(())
    }

    fn restart() -> Result<()> {
        Command::new("systemctl")
            .arg("reboot")
            .spawn()
            .context("could not ask the system to restart")?;
        Ok(())
    }
}

fn root_filesystem() -> Result<RootFilesystem> {
    let findmnt = run(Command::new("findmnt").args([
        "--noheadings",
        "--nofsroot",
        "--output",
        "SOURCE,FSTYPE",
        ROOT_MOUNT,
    ]))?;
    let (source, filesystem) =
        wire::root_source(&findmnt).context("could not find the device mounted at /")?;
    let ancestors: Lsblk = serde_json::from_str(&run(Command::new("lsblk").args([
        "--json",
        "--bytes",
        "--inverse",
        "--output",
        LSBLK_COLUMNS,
        source,
    ]))?)
    .context("could not understand lsblk's answer")?;
    let stack = RootStack::from_ancestors(&ancestors)
        .with_context(|| format!("{source} does not sit on a disk partition"))?;
    Ok(RootFilesystem {
        filesystem: filesystem.to_owned(),
        stack,
    })
}

fn lsblk(device: &Path) -> Result<Lsblk> {
    let output = run(Command::new("lsblk")
        .args(["--json", "--bytes", "--output", LSBLK_COLUMNS])
        .arg(device))?;
    serde_json::from_str(&output).context("could not understand lsblk's answer")
}

fn whole_disk(tree: &Lsblk) -> Result<&BlockDevice> {
    tree.blockdevices.first().context("lsblk reported no disk")
}

fn to_disk(device: &BlockDevice) -> Disk {
    Disk {
        id: DiskId::DevicePath(device.path.clone()),
        partition_table: PartitionTable::from_label(device.pttype.as_deref().unwrap_or_default()),
        guid: device.ptuuid,
        size: device.size,
        logical_sector_size: device.logical_sector_size.unwrap_or(DEFAULT_SECTOR_BYTES),
    }
}

fn on_disk_entries(disk: &Disk) -> Result<Vec<(u32, Option<Uuid>)>> {
    let disk_device = device_path(&disk.id)?;
    let output = run(Command::new("partx")
        .args(["--show", "--raw", "--noheadings", "--output", "NR,UUID"])
        .arg(disk_device))?;
    Ok(wire::partx_entries(&output))
}

fn by_partuuid(partuuid: Uuid) -> PathBuf {
    Path::new("/dev/disk/by-partuuid").join(partuuid.to_string())
}

fn device_path(id: &DiskId) -> Result<&Path> {
    match id {
        DiskId::DevicePath(path) => Ok(path),
        DiskId::Number(number) => {
            bail!("disk {number} is a Windows disk number, not a Linux block device")
        }
    }
}
