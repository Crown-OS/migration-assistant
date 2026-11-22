//! Disks and partitions as every backend reports them: byte offsets and parsed GUIDs.

use uuid::{Uuid, uuid};

use crate::platform::DiskId;

pub const ESP_TYPE: Uuid = uuid!("c12a7328-f81f-11d2-ba4b-00a0c93ec93b");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartitionTable {
    Gpt,
    Mbr,
    Unknown,
}

impl PartitionTable {
    /// Accepts both the Windows (`GPT`/`MBR`) and `lsblk` (`gpt`/`dos`) spellings.
    pub fn from_label(label: &str) -> Self {
        match label.to_ascii_lowercase().as_str() {
            "gpt" => Self::Gpt,
            "mbr" | "dos" => Self::Mbr,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disk {
    pub id: DiskId,
    pub partition_table: PartitionTable,
    pub guid: Option<Uuid>,
    pub size: u64,
    /// 512 or 4096; converts byte offsets into the LBAs partition tables and device paths use.
    pub logical_sector_size: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Partition {
    pub number: u32,
    pub offset: u64,
    pub size: u64,
    /// The unique partition GUID; Linux calls it the PARTUUID.
    pub partuuid: Option<Uuid>,
    pub type_guid: Option<Uuid>,
}

impl Partition {
    pub fn is_esp(&self) -> bool {
        self.type_guid == Some(ESP_TYPE)
    }

    pub const fn end(&self) -> u64 {
        self.offset.saturating_add(self.size)
    }
}

/// The disk the running system lives on, every partition on it (in disk order), its system
/// partition and its ESP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostDisk {
    pub disk: Disk,
    pub partitions: Vec<Partition>,
    pub host: Partition,
    pub esp: Partition,
}

/// What the running system says a partition may be resized to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SupportedSize {
    /// The smallest size the filesystem can shrink to; authoritative, never computed locally.
    pub min: u64,
    /// Zero, or below `min`, when the partition cannot be resized at all.
    pub max: u64,
}

/// Unallocated bytes between `partition` and whatever follows it on the disk.
pub fn gap_after(all: &[Partition], partition: &Partition, disk_size: u64) -> u64 {
    let end = partition.end();
    all.iter()
        .map(|other| other.offset)
        .filter(|offset| *offset >= end)
        .min()
        .unwrap_or(disk_size)
        .saturating_sub(end)
}

#[cfg(test)]
pub mod fixtures {
    use super::*;
    use crate::util::bytes::{GIB, MIB};

    pub const ESP_PARTUUID: Uuid = uuid!("aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee");
    pub const HOST_PARTUUID: Uuid = uuid!("11111111-2222-3333-4444-555555555555");
    pub const DISK_GUID: Uuid = uuid!("01234567-89ab-cdef-0123-456789abcdef");

    pub fn gpt_disk() -> Disk {
        Disk {
            id: DiskId::default(),
            partition_table: PartitionTable::Gpt,
            guid: Some(DISK_GUID),
            size: 512 * GIB,
            logical_sector_size: 512,
        }
    }

    pub fn esp(size: u64) -> Partition {
        Partition {
            number: 1,
            offset: MIB,
            size,
            partuuid: Some(ESP_PARTUUID),
            type_guid: Some(ESP_TYPE),
        }
    }

    pub fn host_partition(size: u64) -> Partition {
        Partition {
            number: 3,
            offset: 300 * MIB,
            size,
            partuuid: Some(HOST_PARTUUID),
            type_guid: Some(uuid!("ebd0a0a2-b9e5-4433-87c0-68b6b72699c7")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::*;
    use super::*;
    use crate::util::bytes::GIB;

    #[test]
    fn partition_tables_are_recognized_in_either_spelling() {
        assert_eq!(PartitionTable::from_label("GPT"), PartitionTable::Gpt);
        assert_eq!(PartitionTable::from_label("gpt"), PartitionTable::Gpt);
        assert_eq!(PartitionTable::from_label("MBR"), PartitionTable::Mbr);
        assert_eq!(PartitionTable::from_label("dos"), PartitionTable::Mbr);
        assert_eq!(PartitionTable::from_label("RAW"), PartitionTable::Unknown);
    }

    #[test]
    fn the_esp_is_identified_by_its_type_guid() {
        assert!(esp(GIB).is_esp());
        assert!(!host_partition(GIB).is_esp());
    }

    #[test]
    fn partuuids_render_in_the_linux_form() {
        assert_eq!(
            HOST_PARTUUID.to_string(),
            "11111111-2222-3333-4444-555555555555"
        );
    }

    #[test]
    fn a_gap_before_the_next_partition_is_measured() {
        let host = host_partition(100 * GIB);
        let recovery = Partition {
            number: 4,
            offset: host.end() + 50 * GIB,
            ..host_partition(GIB)
        };
        assert_eq!(gap_after(&[host, recovery], &host, 500 * GIB), 50 * GIB);
    }

    #[test]
    fn a_trailing_gap_runs_to_the_end_of_the_disk() {
        let host = host_partition(100 * GIB);
        assert_eq!(
            gap_after(&[esp(GIB), host], &host, 500 * GIB),
            500 * GIB - host.end()
        );
    }

    #[test]
    fn adjacent_partitions_leave_no_gap() {
        let host = host_partition(100 * GIB);
        let next = Partition {
            number: 4,
            offset: host.end(),
            ..host_partition(GIB)
        };
        assert_eq!(gap_after(&[host, next], &host, 500 * GIB), 0);
    }
}
