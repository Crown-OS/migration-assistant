//! Live payload files and their paths in an extracted ISO and on the staging medium.

use std::path::PathBuf;

use migration_util::path::to_efi_path;

/// Staging directory relative to the medium's root; doubles as the kernel's `archisobasedir`.
pub const BASE_DIR: &str = "EFI/ArchStage";

/// The handoff payload, written last so its presence means the medium is complete.
pub const OOBE_PATH: &str = "EFI/ArchStage/oobe.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PayloadFile {
    Kernel,
    Initramfs,
    RootImage,
    ArmKernel,
    ArmRootImage,
}

impl PayloadFile {
    pub const ARM: [Self; 2] = [Self::ArmKernel, Self::ArmRootImage];
    pub const ALL: [Self; 3] = [Self::Kernel, Self::Initramfs, Self::RootImage];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Kernel => "vmlinuz-linux",
            Self::Initramfs => "initramfs-linux.img",
            Self::RootImage | Self::ArmRootImage => "airootfs.sfs",
            Self::ArmKernel => "crownos.efi",
        }
    }

    /// Location inside an extracted CrownOS ISO.
    pub(crate) fn iso_path(self, kernel: &str) -> PathBuf {
        match self {
            Self::Kernel => PathBuf::from("crownos/boot/x86_64").join(format!("vmlinuz-{kernel}")),
            Self::Initramfs => {
                PathBuf::from("crownos/boot/x86_64").join(format!("initramfs-{kernel}.img"))
            }
            Self::RootImage => PathBuf::from("crownos/x86_64/airootfs.sfs"),
            Self::ArmKernel => PathBuf::from("crownos/boot/aarch64/crownos.efi"),
            Self::ArmRootImage => PathBuf::from("crownos/aarch64/airootfs.sfs"),
        }
    }

    /// Location on the staging medium; mirrors the ISO so archiso finds the squashfs at
    /// `<archisobasedir>/x86_64/airootfs.sfs`.
    pub const fn staged_path(self) -> &'static str {
        match self {
            Self::Kernel => "EFI/ArchStage/boot/x86_64/vmlinuz-linux",
            Self::Initramfs => "EFI/ArchStage/boot/x86_64/initramfs-linux.img",
            Self::RootImage => "EFI/ArchStage/x86_64/airootfs.sfs",
            Self::ArmKernel => "EFI/ArchStage/boot/aarch64/crownos.efi",
            Self::ArmRootImage => "EFI/ArchStage/aarch64/airootfs.sfs",
        }
    }

    pub fn efi_path(self) -> String {
        to_efi_path(self.staged_path())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_root_image_is_where_archiso_looks_for_it() {
        assert_eq!(
            PayloadFile::RootImage.staged_path(),
            format!("{BASE_DIR}/x86_64/airootfs.sfs")
        );
        assert_eq!(OOBE_PATH, format!("{BASE_DIR}/oobe.json"));
    }

    #[test]
    fn every_staged_path_ends_with_the_file_name() {
        for file in PayloadFile::ALL {
            assert!(file.staged_path().starts_with(BASE_DIR));
            assert!(file.staged_path().ends_with(file.name()));
        }
    }

    #[test]
    fn efi_paths_are_backslashed_for_the_firmware() {
        assert_eq!(
            PayloadFile::Kernel.efi_path(),
            "\\EFI\\ArchStage\\boot\\x86_64\\vmlinuz-linux"
        );
        assert_eq!(
            PayloadFile::Initramfs.efi_path(),
            "\\EFI\\ArchStage\\boot\\x86_64\\initramfs-linux.img"
        );
    }
}
