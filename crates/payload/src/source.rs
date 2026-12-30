//! Discover and inspect a local tree. Only signed trees can enter the staging flow.

use std::fs::{self, File};
use std::io::Read as _;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail, ensure};

use super::{PayloadFile, PayloadSize};

const MAGIC_LEN: u64 = 4;

/// An extracted CrownOS image tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub(crate) root: PathBuf,
    pub(crate) kernel: String,
    pub(crate) release: Option<super::verified::Release>,
}

impl Source {
    /// `explicit`, or else the first default location that holds a payload.
    pub fn discover(explicit: Option<&Path>) -> Result<Self> {
        if let Some(path) = explicit {
            return Self::from_path(path)
                .with_context(|| format!("{} was given as the CrownOS payload", path.display()));
        }
        let candidates = default_candidates();
        candidates
            .iter()
            .find_map(|candidate| Self::from_path(candidate).ok())
            .with_context(|| {
                let tried: Vec<_> = candidates
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect();
                format!(
                    "no CrownOS installation payload was found. Looked in: {}. Put the CrownOS \
                     files next to this program, or start it with the path to them.",
                    tried.join(", ")
                )
            })
    }

    pub fn from_path(root: &Path) -> Result<Self> {
        ensure!(root.is_dir(), "{} is not a directory", root.display());
        let boot = root.join("crownos/boot/x86_64");
        let mut kernel = None;
        for entry in fs::read_dir(&boot).with_context(|| {
            format!(
                "could not read the CrownOS boot files in {}",
                boot.display()
            )
        })? {
            let entry = entry?;
            let name = entry.file_name();
            if let Some(candidate) = name
                .to_str()
                .and_then(|name| name.strip_prefix("vmlinuz-"))
                .filter(|candidate| !candidate.is_empty())
                && entry.path().is_file()
            {
                ensure!(
                    kernel.is_none(),
                    "{} contains multiple kernels",
                    boot.display()
                );
                kernel = Some(candidate.to_owned());
            }
        }
        let source = Self {
            root: root.to_path_buf(),
            release: None,
            kernel: kernel
                .with_context(|| format!("{} does not contain a kernel", boot.display()))?,
        };
        if let Some(missing) = PayloadFile::ALL
            .into_iter()
            .find(|file| !source.path(*file).is_file())
        {
            bail!(
                "{} does not contain a CrownOS payload — {} is missing",
                root.display(),
                missing.iso_path(&source.kernel).display()
            );
        }
        Ok(source)
    }

    pub fn files(&self) -> &'static [PayloadFile] {
        if self.kernel.is_empty() {
            &PayloadFile::ARM
        } else {
            &PayloadFile::ALL
        }
    }

    pub fn boot_file(&self) -> PayloadFile {
        self.files()[0]
    }

    pub fn path(&self, file: PayloadFile) -> PathBuf {
        self.root.join(file.iso_path(&self.kernel))
    }

    pub fn size(&self) -> Result<PayloadSize> {
        let size_of = |file| -> Result<u64> {
            let path = self.path(file);
            Ok(fs::metadata(&path)
                .with_context(|| format!("could not read {}", path.display()))?
                .len())
        };
        Ok(PayloadSize {
            kernel: size_of(self.boot_file())?,
            initramfs: if self.kernel.is_empty() {
                0
            } else {
                size_of(PayloadFile::Initramfs)?
            },
            root_image: size_of(if self.kernel.is_empty() {
                PayloadFile::ArmRootImage
            } else {
                PayloadFile::RootImage
            })?,
        })
    }

    /// Catches truncated or wrong files before the disk is touched; not a signature check.
    pub fn verify(&self) -> Result<()> {
        self.files()
            .iter()
            .try_for_each(|&file| self.verify_file(file))
    }

    pub fn describe(&self) -> String {
        match &self.release {
            Some(release) => format!(
                "Verified CrownOS {} · {}",
                release.version, release.platform
            ),
            None => format!("CrownOS payload from {}", self.root.display()),
        }
    }

    fn verify_file(&self, file: PayloadFile) -> Result<()> {
        let path = self.path(file);
        let mut head = Vec::new();
        File::open(&path)
            .and_then(|opened| opened.take(MAGIC_LEN).read_to_end(&mut head))
            .with_context(|| format!("could not read {}", path.display()))?;
        let (valid, problem) = match file {
            PayloadFile::Kernel | PayloadFile::ArmKernel => (
                head.starts_with(b"MZ"),
                "does not look like a bootable kernel. This PC's firmware would refuse to start it.",
            ),
            PayloadFile::RootImage | PayloadFile::ArmRootImage => (
                head.starts_with(b"hsqs"),
                "does not look like a squashfs image. It may have been truncated.",
            ),
            PayloadFile::Initramfs => (!head.is_empty(), "is empty"),
        };
        ensure!(valid, "{} {problem}", path.display());
        Ok(())
    }
}

fn default_candidates() -> Vec<PathBuf> {
    let beside_executable = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .map(|dir| [dir.join("payload"), dir.join("crownos"), dir]);
    let in_working_dir = std::env::current_dir().ok().map(|dir| dir.join("payload"));
    beside_executable
        .into_iter()
        .flatten()
        .chain(in_working_dir)
        .collect()
}

#[cfg(test)]
pub mod fixtures {
    use std::path::PathBuf;

    use super::PayloadFile;

    pub const KERNEL_NAME: &str = "linux";
    pub const KERNEL: &[u8] = b"MZ\x90\x00kernel";
    pub const INITRAMFS: &[u8] = b"\x1f\x8b initramfs";
    pub const ROOT_IMAGE: &[u8] = b"hsqs squashfs contents";

    /// An extracted-ISO tree in the temp dir, removed on drop.
    pub struct IsoTree {
        pub root: PathBuf,
    }

    impl IsoTree {
        pub fn valid(name: &str) -> Self {
            let tree = Self {
                root: std::env::temp_dir().join(format!("migration-assistant-{name}")),
            };
            let _ = std::fs::remove_dir_all(&tree.root);
            tree.write(PayloadFile::Kernel, KERNEL);
            tree.write(PayloadFile::Initramfs, INITRAMFS);
            tree.write(PayloadFile::RootImage, ROOT_IMAGE);
            tree
        }

        pub fn write(&self, file: PayloadFile, contents: &[u8]) {
            let path = self.root.join(file.iso_path(KERNEL_NAME));
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).expect("fixture directory");
            }
            std::fs::write(path, contents).expect("fixture file");
        }
    }

    impl Drop for IsoTree {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::*;
    use super::*;

    #[test]
    fn a_valid_tree_is_discovered_and_measured() {
        let tree = IsoTree::valid("source-valid");
        let source = Source::from_path(&tree.root).expect("resolves");
        source.verify().expect("verifies");
        let size = source.size().expect("measures");
        assert_eq!(size.kernel, KERNEL.len() as u64);
        assert_eq!(size.initramfs, INITRAMFS.len() as u64);
        assert_eq!(size.root_image, ROOT_IMAGE.len() as u64);
        assert!(source.describe().contains("source-valid"));
    }

    #[test]
    fn an_older_iso_uses_its_matching_kernel_and_initramfs() -> Result<()> {
        let tree = IsoTree::valid("source-legacy");
        for file in [PayloadFile::Kernel, PayloadFile::Initramfs] {
            fs::rename(
                tree.root.join(file.iso_path(KERNEL_NAME)),
                tree.root.join(file.iso_path("linux-cachyos")),
            )?;
        }
        let source = Source::from_path(&tree.root)?;
        source.verify()?;
        assert_eq!(
            source.path(PayloadFile::Initramfs),
            tree.root
                .join(PayloadFile::Initramfs.iso_path("linux-cachyos"))
        );
        Ok(())
    }

    #[test]
    fn an_explicit_path_is_used_by_discovery() {
        let tree = IsoTree::valid("source-explicit");
        assert!(Source::discover(Some(&tree.root)).is_ok());
    }

    #[test]
    fn a_missing_file_is_named() {
        let tree = IsoTree::valid("source-missing");
        std::fs::remove_file(tree.root.join(PayloadFile::Initramfs.iso_path(KERNEL_NAME)))
            .expect("remove");
        let error = Source::from_path(&tree.root)
            .expect_err("incomplete")
            .to_string();
        assert!(
            error.contains(
                &*PayloadFile::Initramfs
                    .iso_path(KERNEL_NAME)
                    .to_string_lossy()
            ),
            "{error}"
        );
    }

    #[test]
    fn a_file_is_not_a_payload_directory() {
        let tree = IsoTree::valid("source-notadir");
        assert!(
            Source::from_path(&tree.root.join(PayloadFile::Kernel.iso_path(KERNEL_NAME))).is_err()
        );
    }

    #[test]
    fn a_kernel_without_a_pe_header_is_rejected() {
        let tree = IsoTree::valid("source-badkernel");
        tree.write(PayloadFile::Kernel, b"not a kernel");
        let error = Source::from_path(&tree.root)
            .and_then(|s| s.verify())
            .expect_err("bad");
        assert!(error.to_string().contains("bootable kernel"), "{error}");
    }

    #[test]
    fn a_root_image_without_squashfs_magic_is_rejected() {
        let tree = IsoTree::valid("source-badsfs");
        tree.write(PayloadFile::RootImage, b"XXXX");
        let error = Source::from_path(&tree.root)
            .and_then(|s| s.verify())
            .expect_err("bad");
        assert!(error.to_string().contains("squashfs"), "{error}");
    }

    #[test]
    fn truncated_and_empty_files_are_rejected() {
        let tree = IsoTree::valid("source-truncated");
        tree.write(PayloadFile::RootImage, b"h");
        assert!(
            Source::from_path(&tree.root)
                .and_then(|s| s.verify())
                .is_err()
        );

        let tree = IsoTree::valid("source-empty-initramfs");
        tree.write(PayloadFile::Initramfs, b"");
        assert!(
            Source::from_path(&tree.root)
                .and_then(|s| s.verify())
                .is_err()
        );
    }
}
