//! Copying the payload onto the staging medium with progress.

use std::fs::{self, File};
use std::io::{self, BufWriter, IntoInnerError, Read as _};
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};

use super::{OOBE_PATH, PayloadFile, PayloadSize, Source};
use migration_util::bytes::MIB;
use migration_util::path::join_relative;

/// Per-step copy size. On Linux `io::copy` turns each step into `copy_file_range`, so the
/// kernel moves the data; elsewhere it is the size of the buffered write.
const COPY_CHUNK_BYTES: u64 = 8 * MIB;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub copied: u64,
    pub total: u64,
    pub current: PayloadFile,
}

impl Progress {
    pub fn fraction(&self) -> f64 {
        if self.total == 0 {
            return 1.0;
        }
        (self.copied as f64 / self.total as f64).clamp(0.0, 1.0)
    }
}

/// Copies every payload file under `destination`; `oobe.json` is written separately, after.
pub fn stage(
    source: &Source,
    destination: &Path,
    size: PayloadSize,
    mut on_progress: impl FnMut(Progress),
) -> Result<()> {
    let total = size.total();
    let mut copied = 0;
    let base = destination.join(super::BASE_DIR);
    create_parent(&base)?;
    fs::create_dir(&base)
        .context("cannot reserve a new EFI/ArchStage folder. Check for a previous installation")?;
    for &file in source.files() {
        let from = source.path(file);
        let to = join_relative(destination, file.staged_path());
        copy_durably(&from, &to, |written| {
            on_progress(Progress {
                copied: copied + written,
                total,
                current: file,
            });
        })
        .with_context(|| format!("could not copy {} to {}", from.display(), to.display()))?;
        copied += size.of(file);
    }
    Ok(())
}

pub fn write_oobe(destination: &Path, json: &str) -> Result<PathBuf> {
    let path = join_relative(destination, OOBE_PATH);
    create_parent(&path)?;
    let mut file =
        File::create_new(&path).with_context(|| format!("could not create {}", path.display()))?;
    io::Write::write_all(&mut file, json.as_bytes())
        .and_then(|()| file.sync_all())
        .with_context(|| format!("could not write {}", path.display()))?;
    Ok(path)
}

/// Copies and `fsync`s: the machine is about to be rebooted on purpose.
fn copy_durably(from: &Path, to: &Path, mut on_progress: impl FnMut(u64)) -> Result<()> {
    create_parent(to)?;
    let mut reader = File::open(from)?;
    let mut writer = BufWriter::with_capacity(COPY_CHUNK_BYTES as usize, File::create_new(to)?);
    let mut written = 0;
    loop {
        let chunk = io::copy(&mut (&mut reader).take(COPY_CHUNK_BYTES), &mut writer)
            .context("the staging medium may be full")?;
        if chunk == 0 {
            break;
        }
        written += chunk;
        on_progress(written);
    }
    writer
        .into_inner()
        .map_err(IntoInnerError::into_error)?
        .sync_all()?;
    Ok(())
}

fn create_parent(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("could not create {}", parent.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::{IsoTree, ROOT_IMAGE};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("migration-assistant-{name}"));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("temp dir");
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn staging_writes_every_file_where_the_layout_says_and_completes() {
        let tree = IsoTree::valid("copy-source");
        let source = Source::from_path(&tree.root).expect("resolves");
        let destination = TempDir::new("copy-destination");

        let mut last = None;
        let mut seen = Vec::new();
        stage(
            &source,
            &destination.0,
            source.size().expect("size"),
            |progress| {
                if seen.last() != Some(&progress.current) {
                    seen.push(progress.current);
                }
                last = Some(progress);
            },
        )
        .expect("stages");

        for file in PayloadFile::ALL {
            assert!(
                join_relative(&destination.0, file.staged_path()).is_file(),
                "{file:?}"
            );
        }
        let staged = fs::read(join_relative(
            &destination.0,
            PayloadFile::RootImage.staged_path(),
        ));
        assert_eq!(staged.expect("read"), ROOT_IMAGE);
        assert_eq!(last.map(|p| p.fraction()), Some(1.0));
        assert_eq!(seen, PayloadFile::ALL);
    }

    #[test]
    fn the_oobe_payload_lands_at_the_documented_path() {
        let destination = TempDir::new("copy-oobe");
        let written = write_oobe(&destination.0, "{\"schema_version\":1}\n").expect("writes");
        assert_eq!(written, join_relative(&destination.0, OOBE_PATH));
        assert_eq!(
            fs::read_to_string(written).expect("read"),
            "{\"schema_version\":1}\n"
        );
    }

    #[test]
    fn progress_fractions_are_bounded() {
        let at = |copied, total| {
            Progress {
                copied,
                total,
                current: PayloadFile::Kernel,
            }
            .fraction()
        };
        assert_eq!(at(0, 100), 0.0);
        assert_eq!(at(50, 100), 0.5);
        assert_eq!(at(0, 0), 1.0);
        assert_eq!(at(200, 100), 1.0);
    }
}
