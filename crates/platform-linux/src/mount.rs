//! A filesystem the payload is written to: either an existing mount (left alone) or a
//! temporary one under `/run`, unmounted on release.

use std::ffi::CStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context as _, Result};
use rustix::mount::{MountFlags, UnmountFlags, mount, unmount};

use migration_platform::Volume;

use super::command::run;

/// Root-owned, so no other user can race the mount points.
const MOUNT_ROOT: &str = "/run/migration-assistant";
const FAT_FILESYSTEM: &str = "vfat";
const IMAGE_MOUNT_POINT: &str = "image";
const IMAGE_MOUNT_ARGS: [&str; 4] = [
    "--types",
    "iso9660",
    "--options",
    "ro,loop,nodev,nosuid,noexec",
];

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
        let root = mount_point(name)?;
        mount(
            device,
            &root,
            FAT_FILESYSTEM,
            MountFlags::NOATIME | MountFlags::NODEV | MountFlags::NOEXEC | MountFlags::NOSUID,
            None::<&CStr>,
        )
        .with_context(|| format!("could not mount {} on {}", device.display(), root.display()))?;
        Ok(Self {
            root,
            mounted_by_us: true,
        })
    }

    /// `mount(8)` attaches the loop device with autoclear, so unmounting frees it.
    pub fn image(image: &Path) -> Result<Self> {
        let root = mount_point(IMAGE_MOUNT_POINT)?;
        run(Command::new("mount")
            .args(IMAGE_MOUNT_ARGS)
            .arg(image)
            .arg(&root))
        .with_context(|| format!("could not open the disk image {}", image.display()))?;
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

fn mount_point(name: &str) -> Result<PathBuf> {
    fs::create_dir_all(MOUNT_ROOT)?;
    let root = Path::new(MOUNT_ROOT).join(format!("{name}-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&root).with_context(|| format!("could not create {}", root.display()))?;
    Ok(root)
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
