//! Volumes reached through a temporary drive letter: the ESP via `mountvol /S` (which asks
//! Windows for *the* system partition, so the wrong one cannot be mounted) and the staging
//! partition via its access path.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, ensure};
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetLogicalDrives};
use windows::core::HSTRING;

use crate::command::{hidden, run};
use crate::{powershell, wire};
use migration_platform::Volume;
use migration_util::drive_letter::free_drive_letter;

#[derive(Debug, Clone, Copy)]
enum Detach {
    MountVol,
    AccessPath { disk: u32, partition: u32 },
}

#[derive(Debug)]
pub struct DriveVolume {
    letter: char,
    root: PathBuf,
    detach: Option<Detach>,
}

impl DriveVolume {
    pub fn mount_esp() -> Result<Self> {
        let letter = free_letter()?;
        run(hidden("mountvol").arg(format!("{letter}:")).arg("/S")).with_context(|| {
            format!("could not mount this PC's EFI system partition on {letter}:")
        })?;
        let volume = Self::new(letter, Detach::MountVol);
        ensure!(
            volume.root.exists(),
            "mountvol reported success but {letter}: is not accessible"
        );
        Ok(volume)
    }

    pub fn assigned(letter: char, disk: u32, partition: u32) -> Self {
        Self::new(letter, Detach::AccessPath { disk, partition })
    }

    fn new(letter: char, detach: Detach) -> Self {
        Self {
            letter,
            root: PathBuf::from(format!("{letter}:\\")),
            detach: Some(detach),
        }
    }

    fn detach(&mut self) -> Result<()> {
        let letter = self.letter;
        match self.detach.take() {
            None => Ok(()),
            Some(Detach::MountVol) => run(hidden("mountvol").arg(format!("{letter}:")).arg("/D"))
                .with_context(|| {
                    format!("could not unmount the EFI system partition from {letter}:")
                }),
            Some(Detach::AccessPath { disk, partition }) => {
                powershell::run(&wire::remove_access_path_script(disk, partition, letter))
                    .map(drop)
                    .with_context(|| format!("could not remove drive letter {letter}:"))
            }
        }
    }
}

impl Volume for DriveVolume {
    fn root(&self) -> &Path {
        &self.root
    }

    fn release(mut self) -> Result<()> {
        self.detach()
    }
}

impl Drop for DriveVolume {
    fn drop(&mut self) {
        if let Err(error) = self.detach() {
            eprintln!("warning: {error:#}");
        }
    }
}

pub fn free_letter() -> Result<char> {
    // SAFETY: no arguments; returns a bitmask where bit 0 is A:.
    let used = unsafe { GetLogicalDrives() };
    ensure!(
        used != 0,
        "Windows would not report which drive letters are in use"
    );
    free_drive_letter(used).context("every drive letter on this PC is in use")
}

pub fn free_space(path: &Path) -> Result<u64> {
    let mut available = 0;
    // SAFETY: the path string outlives the call; unused out-params are omitted.
    unsafe {
        GetDiskFreeSpaceExW(
            &HSTRING::from(path.as_os_str()),
            Some(&mut available),
            None,
            None,
        )
    }
    .with_context(|| format!("could not read the free space on {}", path.display()))?;
    Ok(available)
}
