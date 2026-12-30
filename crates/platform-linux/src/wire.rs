//! Parsing the output of the Linux tools and kernel interfaces this backend reads.

use std::borrow::Cow;
use std::iter::successors;
use std::path::PathBuf;

use serde::Deserialize;
use uuid::Uuid;

use migration_disk::Partition;
use migration_preflight::{SecureBoot, ShrinkSupport};
use migration_util::serde_uuid;

/// sysfs, and therefore `lsblk START`, counts in 512-byte units whatever the sector size.
pub const SYSFS_SECTOR_BYTES: u64 = 512;

pub const LSBLK_COLUMNS: &str =
    "NAME,PATH,TYPE,SIZE,START,PARTN,PARTUUID,PARTTYPE,PTTYPE,PTUUID,LOG-SEC,FSTYPE,RO";

const ONLINE_SHRINKABLE_FILESYSTEM: &str = "btrfs";
const WAYLAND_SOCKET_PREFIX: &str = "wayland-";

#[derive(Debug, Deserialize)]
pub struct Lsblk {
    pub blockdevices: Vec<BlockDevice>,
}

#[derive(Debug, Deserialize)]
pub struct BlockDevice {
    pub path: PathBuf,
    #[serde(rename = "type")]
    pub kind: String,
    pub size: u64,
    pub start: Option<u64>,
    pub partn: Option<u32>,
    #[serde(default, deserialize_with = "serde_uuid::lenient")]
    pub partuuid: Option<Uuid>,
    #[serde(default, deserialize_with = "serde_uuid::lenient")]
    pub parttype: Option<Uuid>,
    pub pttype: Option<String>,
    pub fstype: Option<String>,
    pub ro: Option<bool>,
    #[serde(default, deserialize_with = "serde_uuid::lenient")]
    pub ptuuid: Option<Uuid>,
    #[serde(rename = "log-sec")]
    pub logical_sector_size: Option<u32>,
    #[serde(default)]
    pub children: Vec<BlockDevice>,
}

impl BlockDevice {
    pub fn to_partition(&self) -> Option<Partition> {
        (self.kind == "part").then_some(Partition {
            number: self.partn?,
            offset: self.start?.checked_mul(SYSFS_SECTOR_BYTES)?,
            size: self.size,
            partuuid: self.partuuid,
            type_guid: self.parttype,
        })
    }

    /// The partitions of a whole-disk device, in on-disk order.
    pub fn partitions(&self) -> Option<Vec<Partition>> {
        let mut partitions: Vec<_> = self
            .children
            .iter()
            .map(Self::to_partition)
            .collect::<Option<_>>()?;
        partitions.sort_by_key(|partition| partition.offset);
        Some(partitions)
    }

    pub fn child_numbered(&self, number: u32) -> Option<&Self> {
        self.children
            .iter()
            .find(|child| child.partn == Some(number))
    }
}

/// The block devices under the root filesystem, from `lsblk --inverse` on its source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootStack {
    pub partition: PathBuf,
    pub disk: PathBuf,
    pub encrypted: bool,
    pub logical_volume: bool,
}

impl RootStack {
    pub fn from_ancestors(ancestors: &Lsblk) -> Option<Self> {
        let chain: Vec<&BlockDevice> = successors(ancestors.blockdevices.first(), |device| {
            device.children.first()
        })
        .collect();
        if ancestors.blockdevices.len() != 1
            || chain.iter().any(|node| {
                node.children.len() > 1
                    || !matches!(node.kind.as_str(), "disk" | "part" | "crypt" | "lvm")
            })
        {
            return None;
        }
        let of_kind = |kind: &str| chain.iter().find(|device| device.kind == kind);
        Some(Self {
            partition: of_kind("part")?.path.clone(),
            disk: of_kind("disk")?.path.clone(),
            encrypted: of_kind("crypt").is_some(),
            logical_volume: of_kind("lvm").is_some(),
        })
    }

    pub fn shrink_support(&self, filesystem: &str) -> ShrinkSupport {
        if self.logical_volume {
            ShrinkSupport::Unsupported(Cow::Borrowed("an LVM logical volume"))
        } else if filesystem == ONLINE_SHRINKABLE_FILESYSTEM {
            ShrinkSupport::Online
        } else {
            ShrinkSupport::Unsupported(Cow::Owned(filesystem.to_owned()))
        }
    }
}

/// `findmnt -n -v -o SOURCE,FSTYPE /` → `("/dev/nvme0n1p2", "btrfs")`.
pub fn root_source(findmnt: &str) -> Option<(&str, &str)> {
    let mut fields = findmnt.split_whitespace();
    Some((fields.next()?, fields.next()?))
}

/// `btrfs inspect-internal min-dev-size` → `123456789 bytes (117.74MiB)`.
pub fn min_dev_size(output: &str) -> Option<u64> {
    output.split_whitespace().next()?.parse().ok()
}

/// `MemTotal:       16303540 kB` in `/proc/meminfo`, in bytes.
pub fn mem_total(meminfo: &str) -> Option<u64> {
    let kib: u64 = meminfo
        .lines()
        .find_map(|line| line.strip_prefix("MemTotal:"))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()?;
    Some(kib * 1024)
}

/// `NAME=` from `/etc/os-release`, unquoted.
pub fn os_name(os_release: &str) -> Option<&str> {
    os_release
        .lines()
        .find_map(|line| line.strip_prefix("NAME="))
        .map(|value| value.trim().trim_matches(['"', '\'']))
        .filter(|name| !name.is_empty())
}

pub fn mounted_esp(output: &str) -> Option<PathBuf> {
    let mut fields = output.split_whitespace();
    let target = PathBuf::from(fields.next()?);
    (target.is_absolute()
        && fields.next()? == "/"
        && fields.next()? == "vfat"
        && fields.next().is_none())
    .then_some(target)
}

pub fn single_device_btrfs(output: &str) -> bool {
    let one = output.lines().any(|line| {
        let mut fields = line.split_whitespace();
        fields.next() == Some("Total")
            && fields.next() == Some("devices")
            && fields.next() == Some("1")
    });
    let mut devices = output
        .lines()
        .map(str::trim_start)
        .filter(|line| line.starts_with("devid "));
    one && devices
        .next()
        .is_some_and(|line| line.split_whitespace().nth(1) == Some("1"))
        && devices.next().is_none()
        && !output.contains("missing")
}

/// An efivarfs file is a 4-byte attribute header followed by the value.
pub fn secure_boot(efivar: Option<&[u8]>) -> SecureBoot {
    match efivar.and_then(|bytes| bytes.get(4)) {
        Some(1) => SecureBoot::Enabled,
        Some(0) => SecureBoot::Disabled,
        _ => SecureBoot::Unknown,
    }
}

/// `partx --show --raw --noheadings --output NR,UUID <disk>`: the on-disk table, which may be
/// ahead of the kernel's view.
pub fn partx_entries(output: &str) -> Vec<(u32, Option<Uuid>)> {
    output
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let number = fields.next()?.parse().ok()?;
            Some((
                number,
                fields.next().and_then(|uuid| Uuid::parse_str(uuid).ok()),
            ))
        })
        .collect()
}

/// The compositor socket among the names in a user's runtime directory, e.g. `wayland-0`.
pub fn wayland_socket<'name>(names: impl IntoIterator<Item = &'name str>) -> Option<&'name str> {
    names
        .into_iter()
        .filter(|name| {
            name.strip_prefix(WAYLAND_SOCKET_PREFIX)
                .is_some_and(|display| !display.is_empty() && !display.contains('.'))
        })
        .min()
}

#[cfg(test)]
mod tests {
    use super::*;
    use migration_util::bytes::GIB;

    const DISK_TREE: &str = r#"{"blockdevices":[{"name":"nvme0n1","path":"/dev/nvme0n1","type":"disk",
        "size":512110190592,"start":null,"partn":null,"partuuid":null,"parttype":null,"pttype":"gpt",
        "ptuuid":"cc8fcb26-d8ed-459a-b2c2-ea0e48f0c766","log-sec":512,"fstype":null,"children":[
        {"name":"nvme0n1p6","path":"/dev/nvme0n1p6","type":"part","size":107374182400,"start":2099200,
         "partn":6,"partuuid":"3a1c2e44-6f1d-4e43-9a51-6b3ad1f4c0a1","parttype":"0fc63daf-8483-4772-8e79-3d69d8477de4",
         "pttype":"gpt","ptuuid":"cc8fcb26-d8ed-459a-b2c2-ea0e48f0c766","log-sec":512,"fstype":"btrfs"},
        {"name":"nvme0n1p5","path":"/dev/nvme0n1p5","type":"part","size":1073741824,"start":2048,"partn":5,
         "partuuid":"2bc55cd6-29f8-40b4-a671-7e69c412efe6","parttype":"c12a7328-f81f-11d2-ba4b-00a0c93ec93b",
         "pttype":"gpt","ptuuid":"cc8fcb26-d8ed-459a-b2c2-ea0e48f0c766","log-sec":512,"fstype":"vfat"}]}]}"#;

    const ENCRYPTED_ANCESTORS: &str = r#"{"blockdevices":[{"name":"root","path":"/dev/mapper/root",
        "type":"crypt","size":1,"start":null,"partn":null,"log-sec":512,"children":[
        {"name":"sda2","path":"/dev/sda2","type":"part","size":1,"start":4096,"partn":2,"log-sec":512,
         "children":[{"name":"sda","path":"/dev/sda","type":"disk","size":1,"start":null,"partn":null,
         "log-sec":512}]}]}]}"#;

    fn parse(json: &str) -> Lsblk {
        serde_json::from_str(json).expect("valid lsblk json")
    }

    #[test]
    fn partitions_are_read_in_disk_order_with_byte_offsets() {
        let tree = parse(DISK_TREE);
        let disk = &tree.blockdevices[0];
        let Some(partitions) = disk.partitions() else {
            panic!("incomplete fixture")
        };
        assert_eq!(
            partitions.iter().map(|p| p.number).collect::<Vec<_>>(),
            [5, 6]
        );
        assert!(partitions[0].is_esp());
        assert_eq!(partitions[0].offset, 2048 * SYSFS_SECTOR_BYTES);
        assert_eq!(partitions[1].size, 100 * GIB);
        assert_eq!(
            disk.child_numbered(6).map(|d| d.path.clone()),
            Some("/dev/nvme0n1p6".into())
        );
    }

    #[test]
    fn mounted_efi_must_be_one_fat_filesystem_root() {
        assert_eq!(
            mounted_esp("/boot/efi / vfat\n"),
            Some(PathBuf::from("/boot/efi"))
        );
        for invalid in [
            "",
            "relative / vfat",
            "/boot/efi /foo vfat",
            "/efi / ext4",
            "/efi / vfat\n/other / vfat",
        ] {
            assert!(mounted_esp(invalid).is_none());
        }
    }

    #[test]
    fn incomplete_partition_and_ambiguous_root_are_rejected() {
        let mut tree = parse(DISK_TREE);
        tree.blockdevices[0].children[0].partn = None;
        assert!(tree.blockdevices[0].partitions().is_none());
        let mut roots = parse(ENCRYPTED_ANCESTORS);
        roots
            .blockdevices
            .extend(parse(ENCRYPTED_ANCESTORS).blockdevices);
        assert!(RootStack::from_ancestors(&roots).is_none());
    }

    #[test]
    fn only_a_single_device_with_the_default_btrfs_device_number_can_shrink() {
        let good =
            "Total devices 1 FS bytes used 123\n  devid    1 size 100 used 50 path /dev/test";
        assert!(single_device_btrfs(good));
        assert!(!single_device_btrfs(
            &good.replace("devices 1", "devices 2")
        ));
        assert!(!single_device_btrfs(
            &good.replace("devid    1", "devid    7")
        ));
        assert!(!single_device_btrfs("unknown"));
    }

    #[test]
    fn unmounted_null_columns_deserialize() {
        let device: BlockDevice = serde_json::from_str(
            r#"{"path":"/dev/sdb","type":"disk","size":1,"start":null,"partn":null,"partuuid":null,
                "parttype":null,"pttype":null,"ptuuid":null,"log-sec":4096}"#,
        )
        .expect("deserializes");
        assert_eq!(device.to_partition(), None);
        assert_eq!(device.logical_sector_size, Some(4096));
    }

    #[test]
    fn a_plain_root_partition_is_found_on_its_disk() {
        let ancestors = parse(
            r#"{"blockdevices":[{"path":"/dev/nvme0n1p6","type":"part","size":1,"start":1,"partn":6,
            "children":[{"path":"/dev/nvme0n1","type":"disk","size":1,"start":null,"partn":null}]}]}"#,
        );
        let stack = RootStack::from_ancestors(&ancestors).expect("resolves");
        assert_eq!(stack.partition, PathBuf::from("/dev/nvme0n1p6"));
        assert_eq!(stack.disk, PathBuf::from("/dev/nvme0n1"));
        assert!(!stack.encrypted && !stack.logical_volume);
        assert_eq!(stack.shrink_support("btrfs"), ShrinkSupport::Online);
        assert_eq!(
            stack.shrink_support("ext4"),
            ShrinkSupport::Unsupported("ext4".into())
        );
    }

    #[test]
    fn an_encrypted_root_is_detected_through_the_mapper_device() {
        let stack = RootStack::from_ancestors(&parse(ENCRYPTED_ANCESTORS)).expect("resolves");
        assert!(stack.encrypted);
        assert_eq!(stack.partition, PathBuf::from("/dev/sda2"));
        assert_eq!(stack.disk, PathBuf::from("/dev/sda"));
    }

    #[test]
    fn a_logical_volume_cannot_shrink_online_whatever_its_filesystem() {
        let stack = RootStack {
            partition: "/dev/sda2".into(),
            disk: "/dev/sda".into(),
            encrypted: false,
            logical_volume: true,
        };
        assert!(matches!(
            stack.shrink_support("btrfs"),
            ShrinkSupport::Unsupported(_)
        ));
    }

    #[test]
    fn tool_output_is_parsed() {
        assert_eq!(
            root_source("/dev/nvme0n1p6 btrfs\n"),
            Some(("/dev/nvme0n1p6", "btrfs"))
        );
        assert_eq!(root_source(""), None);
        assert_eq!(
            min_dev_size("123456789 bytes (117.74MiB)\n"),
            Some(123_456_789)
        );
        assert_eq!(
            mem_total("MemTotal:       16303540 kB\nMemFree: 1 kB"),
            Some(16_303_540 * 1024)
        );
        assert_eq!(
            partx_entries("5 2bc55cd6-29f8-40b4-a671-7e69c412efe6\n6\n"),
            [
                (
                    5,
                    Uuid::parse_str("2bc55cd6-29f8-40b4-a671-7e69c412efe6").ok()
                ),
                (6, None)
            ]
        );
    }

    #[test]
    fn the_os_name_is_unquoted() {
        assert_eq!(
            os_name("ID=fedora\nNAME=\"Fedora Linux\"\n"),
            Some("Fedora Linux")
        );
        assert_eq!(os_name("NAME=Arch Linux"), Some("Arch Linux"));
        assert_eq!(os_name("NAME=\"\""), None);
    }

    #[test]
    fn secure_boot_reads_the_byte_after_the_attribute_header() {
        assert_eq!(secure_boot(Some(&[6, 0, 0, 0, 1])), SecureBoot::Enabled);
        assert_eq!(secure_boot(Some(&[6, 0, 0, 0, 0])), SecureBoot::Disabled);
        assert_eq!(secure_boot(Some(&[6, 0, 0, 0])), SecureBoot::Unknown);
        assert_eq!(secure_boot(None), SecureBoot::Unknown);
    }

    #[test]
    fn the_compositor_socket_is_found_among_its_lock_files() {
        let names = [
            "bus",
            "wayland-1.lock",
            "wayland-1",
            "pipewire-0",
            "wayland-0",
            "wayland-",
        ];
        assert_eq!(wayland_socket(names), Some("wayland-0"));
        assert_eq!(wayland_socket(["wayland-1.lock", "bus"]), None);
    }
}
