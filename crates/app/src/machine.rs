//! Everything read off the machine before any decision is made.

use anyhow::{Result, ensure};
use install_plan::Region;
use install_recovery::Journal;
use std::collections::HashSet;

use migration_disk::{Disk, HostDisk, MIN_LINUX_BYTES, Partition, ShrinkPlan, SupportedSize};
use migration_payload::{BASE_DIR, PayloadSize};
use migration_platform::{Platform, Volume as _};
use migration_preflight::Report;
use migration_staging::partition_size;
use migration_util::bytes::{GIB, MIB, align_down, align_up, snap};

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
    pub free_region: Option<Region>,
    pub esp_free: u64,
    pub report: Report,
    pub payload_size: PayloadSize,
}

impl Machine {
    pub fn max_allocation(&self) -> u64 {
        if let Some(region) = self.free_region {
            region.size
        } else if self.supported.max == 0
            || self.supported.max < self.supported.min
            || self.supported.min == 0
        {
            0
        } else {
            align_down(ShrinkPlan::max_allocatable(&self.host, self.supported))
        }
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
        let staging = self.staging_bytes();
        if let Some(free) = self.free_region {
            // Without a dedicated staging partition only a complete free region is unambiguous.
            if staging == 0 {
                return free.size;
            }
        }
        let alignment =
            if staging > 0 && self.free_region.is_none() && !self.host.end().is_multiple_of(MIB) {
                MIB
            } else {
                0
            };
        MIN_LINUX_BYTES
            .saturating_add(staging)
            .saturating_add(alignment)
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

    pub fn disk_regions(&self, allocation: u64) -> Vec<(DiskRegion, u64)> {
        let mut regions = Vec::with_capacity(self.partitions.len() * 2 + 4);
        let allocation = allocation.min(self.max_allocation());
        let borrowed = self.staging_bytes().min(allocation);
        let reserved = [
            (DiskRegion::CrownOs, allocation - borrowed),
            (DiskRegion::Installer, borrowed),
        ];
        let mut cursor = 0;
        let gap = |regions: &mut Vec<_>, start: u64, end: u64| {
            let mut from = start;
            if let Some(region) = self
                .free_region
                .filter(|r| start <= r.start && r.start < end)
            {
                regions.push((DiskRegion::Unallocated, region.start - start));
                regions.extend(reserved);
                from = region.start + allocation;
            }
            regions.push((DiskRegion::Unallocated, end.saturating_sub(from)));
        };
        for partition in &self.partitions {
            gap(&mut regions, cursor, partition.offset);
            if partition.number == self.host.number {
                if self.free_region.is_some() {
                    regions.push((DiskRegion::HostKeeps, partition.size));
                } else {
                    regions.push((DiskRegion::HostKeeps, partition.size - allocation));
                    regions.extend(reserved);
                }
            } else if partition.is_esp() {
                regions.push((DiskRegion::Esp, partition.size));
            } else {
                regions.push((DiskRegion::OtherPartition, partition.size));
            }
            cursor = partition.end();
        }
        gap(&mut regions, cursor, self.disk.size);
        regions.retain(|(_, bytes)| *bytes > 0);
        regions
    }
}

pub fn survey<P: Platform>(payload_size: PayloadSize) -> Result<Machine> {
    P::require_elevation()?;
    Journal::check_available(&P::journal_path()?)?;
    let layout = P::locate_host()?;
    let largest = largest_gap(&layout)?;
    let HostDisk {
        disk,
        partitions,
        host,
        esp,
    } = layout;
    let facts = P::facts(&disk, &host)?;
    let required = [payload_size.kernel, payload_size.root_image]
        .into_iter()
        .chain((payload_size.initramfs > 0).then_some(payload_size.initramfs));
    install_preflight::check_payload(required, facts.total_ram_bytes)?;
    let candidate = largest.filter(|region| region.size >= MIN_LINUX_BYTES);
    let initial = migration_preflight::evaluate_with_space(
        &disk,
        &host,
        Some(&esp),
        &facts,
        candidate.is_some(),
    );
    let measured = if initial.is_blocked() {
        0
    } else {
        esp_free_space::<P>(&esp)?
    };
    let enough_for_stage = MIN_LINUX_BYTES.saturating_add(partition_size(payload_size));
    let free_region = candidate
        .filter(|region| region.size >= enough_for_stage || measured >= payload_size.required());
    let report = migration_preflight::evaluate_with_space(
        &disk,
        &host,
        Some(&esp),
        &facts,
        free_region.is_some(),
    );
    let supported = if free_region.is_some() || report.is_blocked() {
        SupportedSize {
            min: host.size,
            max: 0,
        }
    } else {
        P::supported_size(&disk, &host)?
    };
    // A dedicated stage marks the exact end of the approved area for the live installer.
    let dedicated = match free_region {
        Some(region) => region.size >= enough_for_stage,
        None => migration_disk::gap_after(&partitions, &host, disk.size) > MIB,
    };
    let esp_free = if dedicated { 0 } else { measured };
    Ok(Machine {
        disk,
        partitions,
        host,
        esp,
        supported,
        free_region,
        esp_free,
        report,
        payload_size,
    })
}

pub(crate) fn largest_gap(layout: &HostDisk) -> Result<Option<Region>> {
    let HostDisk {
        disk,
        host,
        esp,
        partitions,
    } = layout;
    let mut ids = HashSet::new();
    let mut numbers = HashSet::new();
    ensure!(
        disk.guid.is_some_and(|id| !id.is_nil())
            && partitions.contains(host)
            && partitions.contains(esp)
            && !host.is_esp()
            && esp.is_esp()
            && partitions.iter().filter(|p| p.is_esp()).count() == 1,
        "Cannot identify the system disk, host and a single EFI partition."
    );
    for part in partitions {
        ensure!(
            part.number > 0
                && numbers.insert(part.number)
                && part.type_guid.is_some_and(|id| !id.is_nil())
                && part
                    .partuuid
                    .is_some_and(|id| !id.is_nil() && ids.insert(id)),
            "The system disk has duplicate or missing GPT identifiers."
        );
    }
    Ok(Region::largest_gap(
        disk.size,
        disk.logical_sector_size,
        partitions.iter().map(|p| Region {
            start: p.offset,
            size: p.size,
        }),
    )?)
}

/// Mounted only for the measurement; it is mounted again for the real work.
fn esp_free_space<P: Platform>(esp: &Partition) -> Result<u64> {
    let volume = P::mount_esp(esp)?;
    let free = P::free_space(volume.root())?;
    ensure!(
        free <= esp.size,
        "The EFI volume reports more space than its partition contains."
    );
    ensure!(
        !volume.root().join(BASE_DIR).try_exists()?,
        "An earlier CrownOS installation is present on the EFI partition. Check its state before continuing."
    );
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
            free_region: None,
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
