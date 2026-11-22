//! A filesystem the payload is written to: either an existing mount (left alone) or a
//! temporary one under `/run`, unmounted on release.

use std::ffi::CStr;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};
use rustix::mount::{MountFlags, UnmountFlags, mount, unmount};

use crate::platform::Volume;

/// Root-owned, so no other user can race the mount points.
const MOUNT_ROOT: &str = "/run/migration-assistant";
const FAT_FILESYSTEM: &str = "vfat";

#[derive(Debug)]
pub struct Mount {
    root: PathBuf,
    mounted_by_us: bool,
}

impl Mount {
    pub fn existing(root: PathBuf) -> Self {
        Self {
            root,
            mounted_by_us: false,
        }
    }

    pub fn temporary(device: &Path, name: &str) -> Result<Self> {
        let root = Path::new(MOUNT_ROOT).join(name);
        fs::create_dir_all(&root)
            .with_context(|| format!("could not create {}", root.display()))?;
        mount(
            device,
            &root,
            FAT_FILESYSTEM,
            MountFlags::NOATIME,
            None::<&CStr>,
        )
        .with_context(|| format!("could not mount {} on {}", device.display(), root.display()))?;
        Ok(Self {
            root,
            mounted_by_us: true,
        })
    }

    fn detach(&mut self) -> Result<()> {
        if std::mem::take(&mut self.mounted_by_us) {
            unmount(&self.root, UnmountFlags::empty())
                .with_context(|| format!("could not unmount {}", self.root.display()))?;
            let _ = fs::remove_dir(&self.root);
        }
        Ok(())
    }
}

impl Volume for Mount {
    fn root(&self) -> &Path {
        &self.root
    }

    fn release(mut self) -> Result<()> {
        self.detach()
    }
}

impl Drop for Mount {
    fn drop(&mut self) {
        if let Err(error) = self.detach() {
            eprintln!("warning: {error:#}");
        }
    }
}
