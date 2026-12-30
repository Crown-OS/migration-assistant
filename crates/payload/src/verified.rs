//! Size and hash checks for files selected from a signed catalog by the launcher.
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use anyhow::{Context as _, Result, ensure};
use sha2::{Digest, Sha256};

use crate::{PayloadFile, Source};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Release {
    pub platform: String,
    pub version: String,
    pub files: Vec<(String, u64, String)>,
}

impl Source {
    /// Only pass manifest entries from the authenticated, hardware-matched catalog.
    pub fn verified(
        tree: &Path,
        platform: &str,
        release_version: &str,
        files: Vec<(String, u64, String)>,
    ) -> Result<Self> {
        install_preflight::check_platform(platform, std::env::consts::ARCH)?;
        Self::signed_tree(tree, platform, release_version, files)
    }

    fn signed_tree(
        tree: &Path,
        platform: &str,
        version: &str,
        files: Vec<(String, u64, String)>,
    ) -> Result<Self> {
        ensure!(
            !version.is_empty()
                && version
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b".-+".contains(&b)),
            "invalid release version"
        );
        let mut source = if platform == "x86_64" {
            Self::from_path(tree)?
        } else {
            Self {
                root: tree.to_owned(),
                kernel: String::new(),
                release: None,
            }
        };
        source.release = Some(Release {
            platform: platform.to_owned(),
            version: version.to_owned(),
            files,
        });
        source.verify_signed()?;
        Ok(source)
    }

    pub fn identity(&self) -> Result<(&str, &str)> {
        let release = self
            .release
            .as_ref()
            .context("the installer requires a signed CrownOS catalog")?;
        Ok((&release.platform, &release.version))
    }

    pub fn verify_signed(&self) -> Result<()> {
        self.check_files(None)?;
        self.verify()?;
        check_machine(&self.path(self.boot_file()), self.boot_file())
    }

    pub fn verify_staged(&self, destination: &Path) -> Result<()> {
        self.check_files(Some(destination))
    }

    fn check_files(&self, destination: Option<&Path>) -> Result<()> {
        let release = self
            .release
            .as_ref()
            .context("unsigned installer files cannot be staged")?;
        ensure!(
            release.files.len() == self.files().len(),
            "the catalog does not describe the complete payload"
        );
        for &file in self.files() {
            let relative = file
                .iso_path(&self.kernel)
                .to_string_lossy()
                .replace('\\', "/");
            let (_, size, digest) = release
                .files
                .iter()
                .find(|(path, _, _)| path == &relative)
                .with_context(|| format!("missing signed payload entry for {relative}"))?;
            let path = match destination {
                Some(root) => root.join(file.staged_path()),
                None => self.path(file),
            };
            let metadata = path.symlink_metadata()?;
            ensure!(
                metadata.is_file() && metadata.len() == *size && *size > 0,
                "unexpected file type or length for {relative}"
            );
            let mut hasher = Sha256::new();
            let bytes = io::copy(&mut File::open(path)?, &mut hasher)?;
            ensure!(
                bytes == *size && digest.eq_ignore_ascii_case(&format!("{:x}", hasher.finalize())),
                "checksum mismatch for {relative}"
            );
        }
        Ok(())
    }
}

fn check_machine(path: &Path, kernel: PayloadFile) -> Result<()> {
    let mut reader = File::open(path)?;
    let mut offset = [0; 4];
    reader.seek(SeekFrom::Start(0x3c))?;
    reader.read_exact(&mut offset)?;
    reader.seek(SeekFrom::Start(u64::from(u32::from_le_bytes(offset))))?;
    let mut header = [0; 6];
    reader.read_exact(&mut header)?;
    let machine = if kernel == PayloadFile::ArmKernel {
        0xaa64
    } else {
        0x8664
    };
    ensure!(
        header[..4] == *b"PE\0\0" && u16::from_le_bytes([header[4], header[5]]) == machine,
        "the EFI image is for the wrong processor"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{IsoTree, KERNEL_NAME, ROOT_IMAGE};

    fn kernel(machine: u16) -> Vec<u8> {
        let mut data = vec![0; 64];
        data[..2].copy_from_slice(b"MZ");
        data[60] = 64;
        data.extend_from_slice(b"PE\0\0");
        data.extend_from_slice(&machine.to_le_bytes());
        data
    }

    fn manifest(tree: &IsoTree, files: &[PayloadFile]) -> Result<Vec<(String, u64, String)>> {
        files
            .iter()
            .map(|file| {
                let path = file.iso_path(KERNEL_NAME);
                let bytes = std::fs::read(tree.root.join(&path))?;
                Ok((
                    path.to_string_lossy().replace('\\', "/"),
                    bytes.len() as u64,
                    format!("{:x}", Sha256::digest(bytes)),
                ))
            })
            .collect()
    }

    #[test]
    fn staged_and_source_hashes_are_checked_even_if_lengths_match() -> Result<()> {
        let tree = IsoTree::valid("signed-x86");
        tree.write(PayloadFile::Kernel, &kernel(0x8664));
        let mut files = manifest(&tree, &PayloadFile::ALL)?;
        let source = Source::signed_tree(&tree.root, "x86_64", "1.2.3", files.clone())?;
        let destination = tree.root.join("stage");
        crate::stage(&source, &destination, source.size()?, |_| {})?;
        source.verify_staged(&destination)?;
        let mut corrupt = ROOT_IMAGE.to_owned();
        corrupt[5] ^= 1;
        std::fs::write(
            destination.join(PayloadFile::RootImage.staged_path()),
            &corrupt,
        )?;
        assert!(source.verify_staged(&destination).is_err());
        assert!(crate::stage(&source, &destination, source.size()?, |_| {}).is_err());
        files.pop();
        assert!(Source::signed_tree(&tree.root, "x86_64", "1.2.3", files).is_err());
        tree.write(PayloadFile::RootImage, &corrupt);
        assert!(source.verify_signed().is_err());
        Ok(())
    }

    #[test]
    fn arm_uses_only_the_signed_uki_and_squashfs() -> Result<()> {
        let tree = IsoTree::valid("signed-arm");
        tree.write(PayloadFile::ArmRootImage, ROOT_IMAGE);
        tree.write(PayloadFile::ArmKernel, &kernel(0x8664));
        let build = || {
            Source::signed_tree(
                &tree.root,
                "snapdragon",
                "1.2.3",
                manifest(&tree, &PayloadFile::ARM)?,
            )
        };
        assert!(build().is_err());
        tree.write(PayloadFile::ArmKernel, &kernel(0xaa64));
        let source = build()?;
        assert_eq!(source.size()?.initramfs, 0);
        let destination = tree.root.join("stage");
        crate::stage(&source, &destination, source.size()?, |_| {})?;
        source.verify_staged(&destination)?;
        assert!(
            destination
                .join("EFI/ArchStage/boot/aarch64/crownos.efi")
                .exists()
        );
        assert!(
            destination
                .join("EFI/ArchStage/aarch64/airootfs.sfs")
                .exists()
        );
        assert!(!destination.join("EFI/ArchStage/boot/x86_64").exists());
        Ok(())
    }
}
