//! Converting the forward-slashed relative paths used in the handoff contract.

use std::path::{Path, PathBuf};

/// Joins a `/`- or `\`-separated relative path onto `root` as a native path.
pub fn join_relative(root: &Path, relative: &str) -> PathBuf {
    let mut path = root.to_path_buf();
    path.extend(relative.split(['/', '\\']).filter(|part| !part.is_empty()));
    path
}

/// The backslashed, partition-absolute form that UEFI device paths and the EFI stub's
/// `initrd=` resolve.
pub fn to_efi_path(relative: &str) -> String {
    format!(
        "\\{}",
        relative.trim_start_matches(['/', '\\']).replace('/', "\\")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_paths_join_natively_whatever_their_separators() {
        let expected: PathBuf = ["root", "EFI", "ArchStage", "oobe.json"].iter().collect();
        assert_eq!(
            join_relative(Path::new("root"), "EFI/ArchStage/oobe.json"),
            expected
        );
        assert_eq!(
            join_relative(Path::new("root"), "EFI\\ArchStage\\oobe.json"),
            expected
        );
        assert_eq!(
            join_relative(Path::new("root"), "/EFI//ArchStage/oobe.json/"),
            expected
        );
    }

    #[test]
    fn efi_paths_are_backslashed_and_absolute() {
        assert_eq!(to_efi_path("EFI/x"), "\\EFI\\x");
        assert_eq!(to_efi_path("/EFI/x"), "\\EFI\\x");
        assert_eq!(to_efi_path("\\EFI\\x"), "\\EFI\\x");
    }
}
