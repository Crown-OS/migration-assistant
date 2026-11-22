//! Everything read off the machine before any decision is made.

use anyhow::Result;

use migration_disk::{Disk, HostDisk, MIN_LINUX_BYTES, Partition, ShrinkPlan, SupportedSize};
use migration_payload::PayloadSize;
use migration_platform::{Platform, Volume as _};
use migration_preflight::Report;
use migration_staging::partition_size;
use migration_util::bytes::{GIB, align_up, snap};

/// The editor moves in whole gigabytes; the resize is aligned anyway.
pub const ALLOCATION_STEP_BYTES: u64 = GIB;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Minimum,
    Recommended,
    Maximum,
}

impl Preset {
    pub const ALL: [Self; 3] = [Self::Minimum, Self::Recommended, Self::Maximum];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Minimum => "Minimum",
            Self::Recommended => "Recommended",
            Self::Maximum => "Maximum",
        }
    }
}

/// What a stretch of the disk is, for the whole-disk overview.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskRegion {
    Unallocated,
    Esp,
    OtherPartition,
    HostKeeps,
    CrownOs,
    Installer,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Machine {
    pub disk: Disk,
    pub partitions: Vec<Partition>,
    pub host: Partition,
    pub esp: Partition,
    pub supported: SupportedSize,
    pub esp_free: u64,
    pub report: Report,
    pub payload_size: PayloadSize,
}

impl Machine {
    pub fn max_allocation(&self) -> u64 {
        ShrinkPlan::max_allocatable(&self.host, self.supported)
    }

    /// Bytes of the allocation a staging partition borrows; zero when the ESP has room.
    pub fn staging_bytes(&self) -> u64 {
        if self.esp_free >= self.payload_size.required() {
            0
        } else {
            partition_size(self.payload_size)
        }
    }

    /// CrownOS's own minimum plus whatever staging borrows, so the slider never offers a size
    /// the next page rejects.
    pub fn min_allocation(&self) -> u64 {
        MIN_LINUX_BYTES + self.staging_bytes()
    }

    /// Half of what is available, clamped into range.
    pub fn default_allocation(&self) -> u64 {
        let (min, max) = (self.min_allocation(), self.max_allocation());
        if max < min {
            return min;
        }
        align_up(max / 2).clamp(min, max)
    }

    pub fn can_install(&self) -> bool {
        !self.report.is_blocked() && self.max_allocation() >= self.min_allocation()
    }

    /// What the system partition's filesystem occupies and cannot give up.
    pub fn host_used(&self) -> u64 {
        self.supported.min.min(self.host.size)
    }

    pub fn preset(&self, preset: Preset) -> u64 {
        match preset {
            Preset::Minimum => self.min_allocation(),
            Preset::Recommended => self.default_allocation(),
            Preset::Maximum => self.max_allocation(),
        }
    }

    /// Whole steps inside the offered range; the range's own ends stay reachable.
    pub fn snap_allocation(&self, bytes: u64) -> u64 {
        snap(
            bytes,
            ALLOCATION_STEP_BYTES,
            self.min_allocation(),
            self.max_allocation(),
        )
    }

    /// The whole disk in order, with the system partition split as `allocation` would split it.
    pub fn disk_regions(&self, allocation: u64) -> Vec<(DiskRegion, u64)> {
        let mut regions = Vec::with_capacity(self.partitions.len() * 2 + 3);
        let mut cursor = 0;
        for partition in &self.partitions {
            if partition.offset > cursor {
                regions.push((DiskRegion::Unallocated, partition.offset - cursor));
            }
            if partition.number == self.host.number {
                let allocation = allocation.min(partition.size);
                let borrowed = self.staging_bytes().min(allocation);
                regions.extend([
                    (DiskRegion::HostKeeps, partition.size - allocation),
                    (DiskRegion::CrownOs, allocation - borrowed),
                    (DiskRegion::Installer, borrowed),
                ]);
            } else if partition.is_esp() {
                regions.push((DiskRegion::Esp, partition.size));
            } else {
                regions.push((DiskRegion::OtherPartition, partition.size));
            }
            cursor = cursor.max(partition.end());
        }
        regions.push((
            DiskRegion::Unallocated,
            self.disk.size.saturating_sub(cursor),
        ));
        regions.retain(|(_, bytes)| *bytes > 0);
        regions
    }
}

pub fn survey<P: Platform>(payload_size: PayloadSize) -> Result<Machine> {
    let HostDisk {
        disk,
        partitions,
        host,
        esp,
    } = P::locate_host()?;
    let supported = P::supported_size(&disk, &host)?;
    let facts = P::facts(&disk, &host)?;
    let report = migration_preflight::evaluate(&disk, &host, Some(&esp), &facts);
    let esp_free = esp_free_space::<P>(&esp)?;
    Ok(Machine {
        disk,
        partitions,
        host,
        esp,
        supported,
        esp_free,
        report,
        payload_size,
    })
}

/// Mounted only for the measurement; it is mounted again for the real work.
fn esp_free_space<P: Platform>(esp: &Partition) -> Result<u64> {
    let volume = P::mount_esp(esp)?;
    let free = P::free_space(volume.root())?;
    volume.release()?;
    Ok(free)
}

#[doc(hidden)]
pub mod fixtures {
    use super::*;
    use migration_disk::fixtures::{esp, gpt_disk, host_partition};
    use migration_payload::fixtures::archiso;
    use migration_platform::HostOs;
    use migration_preflight::Facts;
    use migration_util::bytes::MIB;

    pub fn machine(esp_free: u64, host_size: u64, size_min: u64) -> Machine {
        machine_with(
            esp_free,
            host_size,
            size_min,
            Facts::healthy(HostOs::Windows),
        )
    }

    pub fn machine_with(esp_free: u64, host_size: u64, size_min: u64, facts: Facts) -> Machine {
        let (disk, host, esp) = (gpt_disk(), host_partition(host_size), esp(260 * MIB));
        Machine {
            report: migration_preflight::evaluate(&disk, &host, Some(&esp), &facts),
            disk,
            partitions: vec![esp, host],
            host,
            esp,
            supported: SupportedSize {
                min: size_min,
                max: host_size,
            },
            esp_free,
            payload_size: archiso(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::machine;
    use super::*;
    use migration_util::bytes::{GIB, MIB};

    #[test]
    fn a_small_esp_raises_the_minimum_by_the_staging_partition() {
        let small = machine(60 * MIB, 500 * GIB, 200 * GIB);
        assert!(small.staging_bytes() > 0);
        assert_eq!(
            small.min_allocation(),
            MIN_LINUX_BYTES + small.staging_bytes()
        );
    }

    #[test]
    fn a_roomy_esp_leaves_the_minimum_at_the_linux_floor() {
        assert_eq!(
            machine(2 * GIB, 500 * GIB, 200 * GIB).min_allocation(),
            MIN_LINUX_BYTES
        );
    }

    #[test]
    fn the_default_allocation_is_always_in_range() {
        for (esp_free, host, size_min) in [
            (60 * MIB, 500 * GIB, 200 * GIB),
            (2 * GIB, 500 * GIB, 200 * GIB),
            (60 * MIB, 200 * GIB, 100 * GIB),
        ] {
            let m = machine(esp_free, host, size_min);
            assert!(m.can_install());
            let default = m.default_allocation();
            assert!((m.min_allocation()..=m.max_allocation()).contains(&default));
        }
    }

    #[test]
    fn presets_and_snapping_stay_in_range() {
        let m = machine(60 * MIB, 500 * GIB, 200 * GIB);
        assert_eq!(m.preset(Preset::Minimum), m.min_allocation());
        assert_eq!(m.preset(Preset::Maximum), m.max_allocation());
        assert_eq!(m.snap_allocation(0), m.min_allocation());
        assert_eq!(m.snap_allocation(u64::MAX), m.max_allocation());
        assert_eq!(m.snap_allocation(100 * GIB + 3 * MIB), 100 * GIB);
    }

    #[test]
    fn disk_regions_cover_the_whole_disk_in_order() {
        let m = machine(60 * MIB, 500 * GIB, 200 * GIB);
        let regions = m.disk_regions(100 * GIB);
        assert_eq!(
            regions.iter().map(|(_, bytes)| bytes).sum::<u64>(),
            m.disk.size
        );
        let kinds: Vec<_> = regions.iter().map(|(kind, _)| *kind).collect();
        assert_eq!(
            kinds,
            [
                DiskRegion::Unallocated,
                DiskRegion::Esp,
                DiskRegion::Unallocated,
                DiskRegion::HostKeeps,
                DiskRegion::CrownOs,
                DiskRegion::Installer,
                DiskRegion::Unallocated,
            ]
        );
        let crownos: u64 = regions
            .iter()
            .filter(|(kind, _)| matches!(kind, DiskRegion::CrownOs | DiskRegion::Installer))
            .map(|(_, bytes)| bytes)
            .sum();
        assert_eq!(crownos, 100 * GIB);
    }

    #[test]
    fn a_full_disk_cannot_install() {
        assert!(!machine(60 * MIB, 250 * GIB, 240 * GIB).can_install());
    }
}
