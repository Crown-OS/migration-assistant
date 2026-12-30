//! The kernel command line carried in the load option. Its parameters are a cross-repo
//! contract with archiso and `crownos-installer`; see `CLAUDE.md`.

use anyhow::{Result, bail};
use install_platform::SNAPDRAGON_KERNEL_ARGUMENTS;
use uuid::Uuid;

use migration_payload::{BASE_DIR, OOBE_PATH, PayloadFile};
use migration_util::utf16::encode_utf16le_nul;

/// The writable overlay; archiso's default is small enough for `pacstrap` to fill.
pub const COW_SPACE_MIB: u64 = 2048;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootTarget {
    X86_64,
    Arm64,
    Snapdragon,
}

impl BootTarget {
    pub fn for_payload(platform: &str, kernel: PayloadFile) -> Result<Self> {
        match (platform, kernel) {
            ("x86_64", PayloadFile::Kernel) => Ok(Self::X86_64),
            ("arm64", PayloadFile::ArmKernel) => Ok(Self::Arm64),
            ("snapdragon", PayloadFile::ArmKernel) => Ok(Self::Snapdragon),
            _ => bail!("The staged kernel does not match the installation platform."),
        }
    }

    pub(crate) fn file(self) -> PayloadFile {
        match self {
            Self::X86_64 => PayloadFile::Kernel,
            Self::Arm64 | Self::Snapdragon => PayloadFile::ArmKernel,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KernelCmdline {
    pub staging_partuuid: Uuid,
    pub auto_install: bool,
    pub target: BootTarget,
}

impl KernelCmdline {
    /// `copytoram=y` unmounts `bootmnt` mid-boot, so `oobe_file` is only the fast path and
    /// `crownos.stage_partuuid` + `crownos.oobe` must always accompany it. `initrd=` goes last
    /// and is backslashed because the EFI stub, not Linux, resolves it.
    pub fn render(&self) -> String {
        let Self {
            staging_partuuid: partuuid,
            auto_install,
            target,
        } = self;
        let mut options = format!(
            "archisobasedir={BASE_DIR} archisodevice=/dev/disk/by-partuuid/{partuuid} copytoram=y \
             cow_spacesize={COW_SPACE_MIB}M crownos.stage=1 crownos.stage_partuuid={partuuid} \
             crownos.oobe={OOBE_PATH} oobe_file=/run/archiso/bootmnt/{OOBE_PATH} \
             auto_install={auto_install}",
        );
        // EFI options replace the UKI command line on a staged boot.
        match target {
            BootTarget::Snapdragon => {
                for argument in SNAPDRAGON_KERNEL_ARGUMENTS {
                    options.push(' ');
                    options.push_str(argument);
                }
            }
            BootTarget::X86_64 => {
                options.push_str(" initrd=");
                options.push_str(&PayloadFile::Initramfs.efi_path());
            }
            BootTarget::Arm64 => {}
        }
        options
    }

    /// The load option's `OptionalData`: NUL-terminated UTF-16LE, as the EFI stub reads it.
    pub fn encode(&self) -> Vec<u8> {
        encode_utf16le_nul(&self.render())
    }
}

#[cfg(test)]
pub mod fixtures {
    use super::KernelCmdline;
    use migration_disk::fixtures::ESP_PARTUUID;

    pub const fn cmdline() -> KernelCmdline {
        KernelCmdline {
            staging_partuuid: ESP_PARTUUID,
            auto_install: true,
            target: super::BootTarget::X86_64,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::cmdline;
    use super::*;
    use migration_util::utf16::decode_utf16le;

    #[test]
    fn the_command_line_carries_every_required_parameter() {
        let rendered = cmdline().render();
        for required in [
            "archisobasedir=EFI/ArchStage",
            "archisodevice=/dev/disk/by-partuuid/aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
            "copytoram=y",
            "cow_spacesize=2048M",
            "crownos.stage=1",
            "crownos.oobe=EFI/ArchStage/oobe.json",
            "oobe_file=/run/archiso/bootmnt/EFI/ArchStage/oobe.json",
            "auto_install=true",
        ] {
            assert!(
                rendered.contains(required),
                "missing {required} in: {rendered}"
            );
        }
    }

    #[test]
    fn copytoram_is_always_paired_with_a_partuuid_fallback() {
        let rendered = cmdline().render();
        assert!(rendered.contains("copytoram=y"));
        assert!(rendered.contains("crownos.stage_partuuid=aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee"));
        assert!(rendered.contains("crownos.oobe="));
    }

    #[test]
    fn the_initrd_path_is_last_and_backslashed() {
        let rendered = cmdline().render();
        assert!(rendered.ends_with("initrd=\\EFI\\ArchStage\\boot\\x86_64\\initramfs-linux.img"));
    }

    #[test]
    fn arm_uses_the_unified_images_embedded_initramfs() {
        let command = KernelCmdline {
            target: BootTarget::Arm64,
            auto_install: false,
            ..cmdline()
        };
        assert!(!command.render().contains("initrd="));
        assert!(command.render().contains("copytoram=y"));
        assert_eq!(
            command.target.file().efi_path(),
            r"\EFI\ArchStage\boot\aarch64\crownos.efi"
        );
    }

    #[test]
    fn only_the_snapdragon_load_option_keeps_the_board_power_parameters() -> Result<()> {
        for (platform, file) in [
            ("arm64", PayloadFile::ArmKernel),
            ("snapdragon", PayloadFile::ArmKernel),
            ("x86_64", PayloadFile::Kernel),
        ] {
            let command = KernelCmdline {
                target: BootTarget::for_payload(platform, file)?,
                auto_install: false,
                ..cmdline()
            };
            let text = decode_utf16le(&command.encode());
            let parameters: Vec<_> = text
                .trim_end_matches('\0')
                .split_ascii_whitespace()
                .collect();
            for argument in ["clk_ignore_unused", "pd_ignore_unused"] {
                assert_eq!(parameters.contains(&argument), platform == "snapdragon");
            }
            assert_eq!(command.target.file(), file);
        }
        assert!(BootTarget::for_payload("snapdragon", PayloadFile::Kernel).is_err());
        assert!(BootTarget::for_payload("apple-silicon", PayloadFile::ArmKernel).is_err());
        Ok(())
    }

    #[test]
    fn auto_install_is_rendered_as_a_bool() {
        let manual = KernelCmdline {
            auto_install: false,
            ..cmdline()
        };
        assert!(manual.render().contains("auto_install=false"));
    }

    #[test]
    fn every_parameter_is_a_single_key_value_pair() {
        let rendered = cmdline().render();
        assert!(!rendered.contains("  "), "double space in: {rendered}");
        assert!(
            rendered.split(' ').all(|part| part.contains('=')),
            "{rendered}"
        );
    }

    #[test]
    fn the_command_line_is_encoded_as_nul_terminated_utf16() {
        let encoded = cmdline().encode();
        assert!(encoded.ends_with(&[0, 0]));
        assert_eq!(
            decode_utf16le(&encoded[..encoded.len() - 2]),
            cmdline().render()
        );
    }
}
