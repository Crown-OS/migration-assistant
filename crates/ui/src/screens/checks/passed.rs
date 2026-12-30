//! What a machine with nothing to report passed, one line per check.

use std::borrow::Cow;

use migration_app::Machine;
use migration_disk::PartitionTable;
use migration_preflight::{Encryption, Firmware, HostOs, SecureBoot, ShrinkSupport};
use migration_util::bytes::gib_text;

pub struct PassedCheck<'a> {
    pub title: Cow<'a, str>,
    pub area: &'static str,
}

const fn check(title: &'static str, area: &'static str) -> PassedCheck<'static> {
    PassedCheck {
        title: Cow::Borrowed(title),
        area,
    }
}

pub fn passed_checks<'a>(machine: &Machine, os_name: &'a str) -> Vec<PassedCheck<'a>> {
    let facts = &machine.report.facts;
    let firmware =
        (facts.firmware == Firmware::Uefi).then_some(check("Started in UEFI mode", "Firmware"));
    let secure_boot = match facts.secure_boot {
        SecureBoot::Disabled => Some(check("Secure Boot is off", "Firmware")),
        SecureBoot::Unsupported => Some(check("This PC does not use Secure Boot", "Firmware")),
        SecureBoot::Enabled | SecureBoot::Unknown => None,
    };
    let layout = (machine.disk.partition_table == PartitionTable::Gpt)
        .then_some(check("GPT partition layout", "Disk"));
    let encryption = matches!(facts.encryption, Encryption::None | Encryption::Available)
        .then_some(match facts.host {
            HostOs::Windows => check("BitLocker is not protecting this drive", "Encryption"),
            HostOs::Linux => check("LUKS is not protecting this drive", "Encryption"),
        });
    let filesystem = match facts.host {
        HostOs::Windows => "NTFS",
        HostOs::Linux => "Btrfs",
    };
    let shrink = if machine.free_region.is_some() {
        Some(check("No resize required", "Unallocated space"))
    } else {
        (facts.shrink_support == ShrinkSupport::Online).then(|| PassedCheck {
            title: Cow::Owned(format!("{filesystem} can shrink while {os_name} runs")),
            area: "System partition",
        })
    };
    let memory = (facts.total_ram_bytes > 0).then(|| PassedCheck {
        title: Cow::Owned(format!("{} GB of memory", gib_text(facts.total_ram_bytes))),
        area: "Memory",
    });
    [firmware, secure_boot, layout, encryption, shrink, memory]
        .into_iter()
        .flatten()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use migration_app::fixtures::machine;
    use migration_util::bytes::{GIB, MIB};

    #[test]
    fn a_healthy_windows_pc_passes_six_checks() {
        let titles: Vec<_> = passed_checks(&machine(60 * MIB, 476 * GIB, 182 * GIB), "Windows")
            .into_iter()
            .map(|check| check.title.into_owned())
            .collect();
        assert_eq!(
            titles,
            [
                "Started in UEFI mode",
                "Secure Boot is off",
                "GPT partition layout",
                "BitLocker is not protecting this drive",
                "NTFS can shrink while Windows runs",
                "16 GB of memory",
            ]
        );
    }
}
