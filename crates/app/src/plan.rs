//! A reviewable layout. Execution must compare it against a fresh survey before any change.

use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result, bail, ensure};
use uuid::Uuid;

use crate::Machine;
use migration_disk::{Disk, MIN_LINUX_BYTES, Partition, ShrinkPlan};
use migration_oobe::{
    AiFeatures, AndroidApps, Browser, DeveloperTools, Install, Locale, Oobe, Staging, SwapPlan,
    Target, WindowsApps,
};
use migration_payload::{BASE_DIR, PayloadSize};
use migration_platform::HostOs;
use migration_preflight::Severity;
use migration_staging::{Location, StagingPlan};
use migration_util::bytes::{GIB, align_down, format_bytes};

const MIN_SWAP_BYTES: u64 = 2 * GIB;
const MAX_SWAP_BYTES: u64 = 8 * GIB;

const AUTO_INSTALL: bool = false;

#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub disk: Disk,
    pub host: Partition,
    pub esp: Partition,
    pub shrink: ShrinkPlan,
    pub staging: StagingPlan,
    pub(crate) original: Vec<Partition>,
    pub(crate) payload_size: PayloadSize,
    pub(crate) locale: Locale,
    host_os: HostOs,
    host_partuuid: Uuid,
    esp_partuuid: Uuid,
    swap_bytes: u64,
}

impl Plan {
    pub fn build(machine: &Machine, requested: u64, locale: Locale) -> Result<Self> {
        if let Some(blocker) = machine.report.at_least(Severity::Blocker).next() {
            bail!("this PC is not ready for CrownOS yet: {}", blocker.title);
        }
        ensure!(
            (machine.min_allocation()..=machine.max_allocation()).contains(&requested),
            "Choose an allocation in the reviewed range."
        );
        let requested = align_down(requested);
        let shrink = match machine.free_region {
            Some(region) => ShrinkPlan {
                current_size: machine.host.size,
                new_size: machine.host.size,
                freed_bytes: requested,
                free_start: region.start,
            },
            None => ShrinkPlan::new(&machine.host, machine.supported, requested)?,
        };
        let staging = StagingPlan::decide(
            machine.payload_size,
            machine.esp_free,
            shrink.free_start,
            shrink.freed_bytes,
            MIN_LINUX_BYTES,
        )?;
        let esp_partuuid = machine.esp.partuuid.context(
            "this PC's EFI partition has no unique identifier, so no boot entry can point at it",
        )?;
        let host_partuuid = machine.host.partuuid.context(
            "the system partition has no unique identifier, so the installer could not be told to \
             leave it alone",
        )?;
        Ok(Self {
            disk: machine.disk.clone(),
            original: machine.partitions.clone(),
            payload_size: machine.payload_size,
            host_os: machine.report.facts.host,
            host: machine.host,
            esp: machine.esp,
            shrink,
            staging,
            host_partuuid,
            esp_partuuid,
            locale,
            swap_bytes: swap_size(machine.report.facts.total_ram_bytes),
        })
    }

    pub const fn needs_resize(&self) -> bool {
        self.shrink.current_size != self.shrink.new_size
    }

    pub const fn auto_install(&self) -> bool {
        AUTO_INSTALL
    }

    /// The handoff payload, once the staging medium (and so its PARTUUID) exists.
    pub fn oobe(&self, staging_partuuid: Uuid, platform: &str, release_version: &str) -> Oobe {
        let location = self.staging.location;
        Oobe {
            schema_version: migration_oobe::SCHEMA_VERSION,
            host_os: match self.host_os {
                HostOs::Windows => "windows",
                HostOs::Linux => "linux",
            }
            .to_owned(),
            platform: platform.to_owned(),
            release_version: release_version.to_owned(),
            generated_by: concat!("migration-assistant ", env!("CARGO_PKG_VERSION")).to_owned(),
            generated_at_unix: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |elapsed| elapsed.as_secs()),
            install: Install {
                auto_install: self.auto_install(),
                allocated_bytes: self.shrink.freed_bytes,
                swap: SwapPlan::File {
                    size_bytes: self.swap_bytes,
                },
                keep_windows: true,
                ai_features: AiFeatures::default(),
                ai_level: None,
                windows_apps: WindowsApps::Disabled,
                browser: if matches!(platform, "arm64" | "snapdragon") {
                    Browser::Firefox
                } else {
                    Browser::default()
                },
                developer_tools: DeveloperTools::default(),
                android_apps: AndroidApps::default(),
                gaming: migration_oobe::Gaming::Disabled,
            },
            target: Target {
                esp_partuuid: self.esp_partuuid.to_string(),
                esp_size_bytes: self.esp.size,
                windows_partuuid: self.host_partuuid.to_string(),
                disk_guid: self.disk.guid.map(|guid| guid.to_string()),
                windows_disk_number: self.disk.id.diagnostic_number(),
                expected_free_start_bytes: self.shrink.free_start,
                expected_free_bytes: self.staging.room_for_root,
                logical_sector_size: self.disk.logical_sector_size,
            },
            staging: Staging {
                kind: location.kind(),
                partuuid: staging_partuuid.to_string(),
                base_dir: BASE_DIR.to_owned(),
                reclaim_after_install: location.is_reclaimable(),
            },
            user: None,
            locale: self.locale.clone(),
        }
    }

    pub fn staging_description(&self) -> String {
        match self.staging.location {
            Location::Esp => "this PC's EFI partition".to_owned(),
            Location::Partition { size, .. } => {
                format!("a temporary {} partition", format_bytes(size))
            }
        }
    }

    /// One line per real change, for the confirmation screen.
    pub fn summary(&self, os_name: &str) -> Vec<String> {
        let staging = match self.staging.location {
            Location::Esp => "Copy the CrownOS installer onto this PC's EFI partition.".to_owned(),
            Location::Partition { size, .. } => format!(
                "Create a temporary {} partition for the installer.",
                format_bytes(size)
            ),
        };
        vec![
            if self.needs_resize() {
                format!(
                    "Shrink {os_name} from {} to {}, freeing {}.",
                    format_bytes(self.shrink.current_size),
                    format_bytes(self.shrink.new_size),
                    format_bytes(self.shrink.freed_bytes),
                )
            } else {
                format!(
                    "Use {} of unallocated space without resizing {os_name}.",
                    format_bytes(self.shrink.freed_bytes)
                )
            },
            format!(
                "Use disk {} from byte {}.",
                self.disk.id, self.shrink.free_start
            ),
            staging,
            format!(
                "Leave {} for CrownOS, including a new 1 GiB boot partition.",
                format_bytes(self.staging.room_for_root)
            ),
            format!(
                "Add a one-time firmware entry. {os_name} is not removed. Review the installation again after the restart."
            ),
        ]
    }
}

/// Half of RAM, within bounds; an unreadable figure falls back to the floor.
fn swap_size(total_ram: u64) -> u64 {
    (total_ram / 2).clamp(MIN_SWAP_BYTES, MAX_SWAP_BYTES)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machine::fixtures::{machine, machine_with};
    use migration_disk::fixtures::{ESP_PARTUUID, HOST_PARTUUID};
    use migration_oobe::StagingKind;
    use migration_platform::HostOs;
    use migration_preflight::{Facts, SecureBoot};
    use migration_util::bytes::MIB;

    const STAGED_PARTUUID: Uuid = uuid::uuid!("99999999-8888-7777-6666-555555555555");

    fn build(m: &Machine, requested: u64) -> Result<Plan> {
        Plan::build(m, requested, Locale::default())
    }

    #[test]
    fn the_minimum_and_default_allocations_are_buildable() {
        for esp_free in [60 * MIB, 2 * GIB] {
            let m = machine(esp_free, 500 * GIB, 200 * GIB);
            assert!(build(&m, m.min_allocation()).is_ok());
            assert!(build(&m, m.default_allocation()).is_ok());
        }
    }

    #[test]
    fn the_payload_records_what_the_linux_side_needs() {
        let plan = build(&machine(60 * MIB, 500 * GIB, 200 * GIB), 100 * GIB).expect("builds");
        let oobe = plan.oobe(STAGED_PARTUUID, "x86_64", "0.6.0");
        assert_eq!(oobe.target.esp_partuuid, ESP_PARTUUID.to_string());
        assert_eq!(oobe.target.windows_partuuid, HOST_PARTUUID.to_string());
        assert_eq!(oobe.staging.partuuid, STAGED_PARTUUID.to_string());
        assert_eq!(oobe.staging.base_dir, BASE_DIR);
        assert!(oobe.install.keep_windows && !oobe.install.auto_install);
        assert!(oobe.is_supported());
        assert_eq!(oobe.user, None);
        assert_eq!(
            Oobe::from_json(&oobe.to_json().expect("serializes")).ok(),
            Some(oobe)
        );
    }

    #[test]
    fn arm_staging_does_not_request_x86_only_software() -> Result<()> {
        let plan = build(&machine(60 * MIB, 500 * GIB, 200 * GIB), 100 * GIB)?;
        for platform in ["arm64", "snapdragon"] {
            let policy = plan.oobe(STAGED_PARTUUID, platform, "0.6.0").install;
            assert_eq!(policy.browser, Browser::Firefox);
            assert_eq!(policy.gaming, migration_oobe::Gaming::Disabled);
            assert_eq!(policy.windows_apps, WindowsApps::Disabled);
            assert_eq!(policy.developer_tools, DeveloperTools::default());
            assert!(!policy.auto_install);
        }
        Ok(())
    }

    #[test]
    fn partition_staging_is_reclaimable_and_excluded_from_root() {
        let plan = build(&machine(60 * MIB, 500 * GIB, 200 * GIB), 100 * GIB).expect("builds");
        let oobe = plan.oobe(STAGED_PARTUUID, "x86_64", "0.6.0");
        assert_eq!(oobe.staging.kind, StagingKind::Partition);
        assert!(oobe.staging.reclaim_after_install);
        assert_eq!(
            oobe.target.expected_free_bytes + plan.staging.consumes_from_freed_region(),
            plan.shrink.freed_bytes
        );
    }

    #[test]
    fn esp_staging_is_never_reclaimable() {
        let plan = build(&machine(2 * GIB, 500 * GIB, 200 * GIB), 100 * GIB).expect("builds");
        let oobe = plan.oobe(ESP_PARTUUID, "x86_64", "0.6.0");
        assert_eq!(oobe.staging.kind, StagingKind::Esp);
        assert!(!oobe.staging.reclaim_after_install);
        assert_eq!(oobe.target.expected_free_bytes, plan.shrink.freed_bytes);
    }

    #[test]
    fn a_blocked_machine_cannot_be_planned() {
        let facts = Facts {
            secure_boot: SecureBoot::Enabled,
            ..Facts::healthy(HostOs::Windows)
        };
        assert!(
            build(
                &machine_with(2 * GIB, 500 * GIB, 200 * GIB, facts),
                100 * GIB
            )
            .is_err()
        );
    }

    #[test]
    fn out_of_range_requests_are_refused() {
        let m = machine(2 * GIB, 500 * GIB, 200 * GIB);
        assert!(build(&m, 490 * GIB).is_err());
        assert!(build(&m, GIB).is_err());
    }

    #[test]
    fn the_summary_names_every_change_and_the_surviving_system() {
        let plan = build(&machine(60 * MIB, 500 * GIB, 200 * GIB), 100 * GIB).expect("builds");
        let text = plan.summary("Fedora Linux").join(" ");
        for expected in [
            "Shrink Fedora Linux",
            "temporary",
            "firmware",
            "Fedora Linux is not removed",
        ] {
            assert!(text.contains(expected), "{expected} missing from: {text}");
        }
    }

    #[test]
    fn esp_staging_is_described_without_a_new_partition() {
        let plan = build(&machine(2 * GIB, 500 * GIB, 200 * GIB), 100 * GIB).expect("builds");
        let text = plan.summary("Windows").join(" ");
        assert!(
            text.contains("EFI partition") && !text.contains("temporary"),
            "{text}"
        );
    }

    #[test]
    fn swap_is_half_of_ram_within_bounds() {
        assert_eq!(swap_size(8 * GIB), 4 * GIB);
        assert_eq!(swap_size(64 * GIB), MAX_SWAP_BYTES);
        assert_eq!(swap_size(2 * GIB), MIN_SWAP_BYTES);
        assert_eq!(swap_size(0), MIN_SWAP_BYTES);
    }
}
