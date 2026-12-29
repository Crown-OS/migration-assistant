//! Turning machine facts into findings. Pure, so every branch is tested on any host.

use super::{
    Encryption, Facts, Finding, Firmware, HostOs, MIN_RAM_BYTES, ROOMY_ESP_BYTES, Report,
    SecureBoot, Severity, ShrinkSupport,
};
use migration_disk::{Disk, Partition, PartitionTable};
use migration_util::APP_NAME;
use migration_util::bytes::format_bytes;

pub fn evaluate(disk: &Disk, host: &Partition, esp: Option<&Partition>, facts: &Facts) -> Report {
    let findings = [
        firmware(facts.firmware),
        secure_boot(facts.secure_boot),
        partition_table(disk),
        host_identifier(host),
        encryption(facts.host, facts.encryption),
        shrink_support(&facts.shrink_support),
        memory(facts.total_ram_bytes),
        esp.and_then(esp_size),
    ];
    Report::new(findings.into_iter().flatten().collect(), facts.clone())
}

fn firmware(firmware: Firmware) -> Option<Finding> {
    match firmware {
        Firmware::Uefi => None,
        Firmware::Bios => Some(Finding::new(
            Severity::Blocker,
            "This PC booted in legacy BIOS mode",
            format!(
                "{APP_NAME} hands over to the CrownOS installer through a UEFI boot entry, and \
                 legacy BIOS has no such thing. Converting an existing BIOS install is beyond what \
                 this tool will attempt."
            ),
        )),
        Firmware::Unknown => Some(Finding::new(
            Severity::Blocker,
            "The firmware type of this PC could not be determined",
            format!(
                "{APP_NAME} must be certain it is running on UEFI before it changes anything. \
                 Nothing has been changed."
            ),
        )),
    }
}

fn secure_boot(state: SecureBoot) -> Option<Finding> {
    (state == SecureBoot::Enabled).then(|| {
        Finding::new(
            Severity::Blocker,
            "Secure Boot is turned on",
            "The staged Linux kernel is not signed by a key this PC's firmware trusts, so with \
             Secure Boot on the PC would refuse to start the installer. Turn Secure Boot off in \
             your firmware settings, then run this again. You can turn it back on after CrownOS \
             is installed.",
        )
    })
}

fn partition_table(disk: &Disk) -> Option<Finding> {
    (disk.partition_table != PartitionTable::Gpt).then(|| {
        Finding::new(
            Severity::Blocker,
            "This disk does not use the GPT partition layout",
            "A UEFI boot entry points at a partition by its unique identifier, which only GPT \
             disks have. This disk cannot be set up for dual boot by this tool.",
        )
    })
}

fn host_identifier(host: &Partition) -> Option<Finding> {
    host.partuuid.is_none().then(|| {
        Finding::new(
            Severity::Blocker,
            "The system partition has no unique identifier",
            "The CrownOS installer is told which partition to leave completely alone by its \
             identifier. Without one there is no safe way to continue, so nothing has been \
             changed.",
        )
    })
}

fn encryption(host: HostOs, encryption: Encryption) -> Option<Finding> {
    match (host, encryption) {
        (_, Encryption::None) | (HostOs::Linux, Encryption::Available) => None,
        (HostOs::Windows, Encryption::Active) => Some(Finding::new(
            Severity::Blocker,
            "BitLocker is protecting this drive",
            "A new firmware boot entry changes what BitLocker measures, so Windows would ask for \
             your 48-digit recovery key on its next start. Open \"Manage BitLocker\", choose \
             \"Suspend protection\", then run this again. Windows re-enables it by itself.",
        )),
        (HostOs::Windows, Encryption::Available) => Some(Finding::new(
            Severity::Note,
            "BitLocker is available but not currently protecting this drive",
            "Nothing to do. If you turn BitLocker on later, do it after CrownOS is installed so \
             it seals against the final boot configuration.",
        )),
        (HostOs::Linux, Encryption::Active) => Some(Finding::new(
            Severity::Blocker,
            "The system is installed on an encrypted (LUKS) volume",
            "An encrypted root filesystem cannot be shrunk while it is running. Free up \
             unencrypted space with a live USB and a partition editor instead.",
        )),
    }
}

fn shrink_support(support: &ShrinkSupport) -> Option<Finding> {
    let ShrinkSupport::Unsupported(filesystem) = support else {
        return None;
    };
    Some(Finding::new(
        Severity::Blocker,
        "The system partition cannot be shrunk while it is running",
        format!(
            "The running system is installed on {filesystem}, which cannot be made smaller while \
             mounted. Btrfs can; for other filesystems, shrink the partition from a live USB with \
             a partition editor and run this again."
        ),
    ))
}

fn memory(total_ram_bytes: u64) -> Option<Finding> {
    (total_ram_bytes > 0 && total_ram_bytes < MIN_RAM_BYTES).then(|| {
        Finding::new(
            Severity::Blocker,
            "This PC does not have enough memory",
            format!(
                "The CrownOS installer runs entirely from memory so it can safely rewrite the disk \
                 underneath itself. That needs about {}, and this PC has {}.",
                format_bytes(MIN_RAM_BYTES),
                format_bytes(total_ram_bytes),
            ),
        )
    })
}

fn esp_size(esp: &Partition) -> Option<Finding> {
    (esp.size < ROOMY_ESP_BYTES).then(|| {
        Finding::new(
            Severity::Warning,
            "This PC's EFI partition is small",
            format!(
                "CrownOS shares the {} EFI partition with the current system. There is room for \
                 CrownOS to boot, but keeping more than one or two Linux kernels installed at a \
                 time may not fit.",
                format_bytes(esp.size),
            ),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use migration_disk::fixtures::{esp, gpt_disk, host_partition};
    use migration_util::bytes::{GIB, MIB};

    fn report_for(facts: Facts) -> Report {
        evaluate(&gpt_disk(), &host_partition(400 * GIB), None, &facts)
    }

    fn blocker_titled<'a>(report: &'a Report, needle: &str) -> Option<&'a Finding> {
        report
            .at_least(Severity::Blocker)
            .find(|finding| finding.title.contains(needle))
    }

    #[test]
    fn a_healthy_machine_on_either_host_is_not_blocked() {
        for host in [HostOs::Windows, HostOs::Linux] {
            let report = report_for(Facts::healthy(host));
            assert!(
                !report.is_blocked(),
                "{host:?}: {:?}",
                report.at_least(Severity::Note).collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn a_platform_without_secure_boot_is_not_blocked() {
        let facts = Facts {
            secure_boot: SecureBoot::Unsupported,
            ..Facts::healthy(HostOs::Windows)
        };
        assert!(!report_for(facts).is_blocked());
    }

    #[test]
    fn secure_boot_blocks_with_an_actionable_fix() {
        let report = report_for(Facts {
            secure_boot: SecureBoot::Enabled,
            ..Facts::healthy(HostOs::Linux)
        });
        let blocker = blocker_titled(&report, "Secure Boot").expect("names Secure Boot");
        assert!(blocker.detail.contains("firmware settings"));
    }

    #[test]
    fn legacy_or_unknown_firmware_blocks() {
        for firmware in [Firmware::Bios, Firmware::Unknown] {
            let report = report_for(Facts {
                firmware,
                ..Facts::healthy(HostOs::Windows)
            });
            assert!(report.is_blocked(), "{firmware:?}");
        }
    }

    #[test]
    fn a_system_partition_without_an_identifier_blocks() {
        let host = migration_disk::Partition {
            partuuid: None,
            ..host_partition(400 * GIB)
        };
        let report = evaluate(&gpt_disk(), &host, None, &Facts::healthy(HostOs::Linux));
        assert!(blocker_titled(&report, "no unique identifier").is_some());
    }

    #[test]
    fn an_mbr_disk_blocks() {
        let disk = Disk {
            partition_table: PartitionTable::Mbr,
            ..gpt_disk()
        };
        let report = evaluate(
            &disk,
            &host_partition(400 * GIB),
            None,
            &Facts::healthy(HostOs::Windows),
        );
        assert!(report.is_blocked());
    }

    #[test]
    fn active_bitlocker_blocks_and_names_the_recovery_key() {
        let report = report_for(Facts {
            encryption: Encryption::Active,
            ..Facts::healthy(HostOs::Windows)
        });
        let blocker = blocker_titled(&report, "BitLocker").expect("names BitLocker");
        assert!(blocker.detail.contains("recovery key") && blocker.detail.contains("Suspend"));
    }

    #[test]
    fn suspended_bitlocker_is_only_a_note() {
        let report = report_for(Facts {
            encryption: Encryption::Available,
            ..Facts::healthy(HostOs::Windows)
        });
        assert!(!report.is_blocked());
        assert!(
            report
                .at_least(Severity::Note)
                .any(|f| f.severity == Severity::Note && f.title.contains("BitLocker"))
        );
    }

    #[test]
    fn an_encrypted_linux_root_blocks_and_names_luks() {
        let report = report_for(Facts {
            encryption: Encryption::Active,
            ..Facts::healthy(HostOs::Linux)
        });
        assert!(blocker_titled(&report, "LUKS").is_some());
    }

    #[test]
    fn a_filesystem_that_cannot_shrink_online_blocks_and_is_named() {
        let facts = Facts {
            shrink_support: ShrinkSupport::Unsupported("ext4".into()),
            ..Facts::healthy(HostOs::Linux)
        };
        let report = report_for(facts);
        let blocker = blocker_titled(&report, "cannot be shrunk").expect("blocks");
        assert!(blocker.detail.contains("ext4"));
    }

    #[test]
    fn minimum_memory_and_efi_sizes_are_inclusive_on_both_hosts() {
        for host in [HostOs::Linux, HostOs::Windows] {
            let mut facts = Facts {
                total_ram_bytes: MIN_RAM_BYTES,
                ..Facts::healthy(host)
            };
            let disk = gpt_disk();
            let partition = host_partition(400 * GIB);
            let enough = evaluate(&disk, &partition, Some(&esp(ROOMY_ESP_BYTES)), &facts);
            assert!(enough.at_least(Severity::Warning).next().is_none());

            let small = evaluate(&disk, &partition, Some(&esp(ROOMY_ESP_BYTES - 1)), &facts);
            assert!(!small.is_blocked());
            assert_eq!(small.at_least(Severity::Warning).count(), 1);
            facts.total_ram_bytes -= 1;
            assert!(report_for(facts).is_blocked());
        }
    }

    #[test]
    fn too_little_memory_blocks_but_an_unreadable_figure_does_not() {
        let low = Facts {
            total_ram_bytes: 2 * GIB,
            ..Facts::healthy(HostOs::Windows)
        };
        assert!(report_for(low).is_blocked());
        let unknown = Facts {
            total_ram_bytes: 0,
            ..Facts::healthy(HostOs::Windows)
        };
        assert!(!report_for(unknown).is_blocked());
    }

    #[test]
    fn every_blocker_is_reported_together_worst_first() {
        let disk = Disk {
            partition_table: PartitionTable::Mbr,
            ..gpt_disk()
        };
        let facts = Facts {
            firmware: Firmware::Bios,
            secure_boot: SecureBoot::Enabled,
            encryption: Encryption::Active,
            total_ram_bytes: GIB,
            ..Facts::healthy(HostOs::Windows)
        };
        let report = evaluate(
            &disk,
            &host_partition(400 * GIB),
            Some(&esp(100 * MIB)),
            &facts,
        );
        assert_eq!(report.at_least(Severity::Blocker).count(), 5);
        let severities: Vec<_> = report
            .at_least(Severity::Note)
            .map(|f| f.severity)
            .collect();
        assert!(
            severities.windows(2).all(|pair| pair[0] >= pair[1]),
            "{severities:?}"
        );
    }

    #[test]
    fn only_a_small_esp_produces_a_warning() {
        let small = evaluate(
            &gpt_disk(),
            &host_partition(400 * GIB),
            Some(&esp(100 * MIB)),
            &Facts::healthy(HostOs::Windows),
        );
        assert!(!small.is_blocked());
        assert!(
            small
                .at_least(Severity::Warning)
                .any(|f| f.title.contains("EFI partition"))
        );

        let roomy = evaluate(
            &gpt_disk(),
            &host_partition(400 * GIB),
            Some(&esp(500 * MIB)),
            &Facts::healthy(HostOs::Windows),
        );
        assert_eq!(roomy.at_least(Severity::Note).count(), 0);
    }
}
