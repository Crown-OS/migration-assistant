use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
};

use crate::{Catalog, Entry, SignedCatalog};
use anyhow::{Context, Result, ensure};

pub(crate) fn user_directory() -> Result<PathBuf> {
    #[cfg(windows)]
    let base = env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")));
    let root = base
        .context("No user cache directory")?
        .join("crownos/migration");
    ensure!(root.is_absolute(), "Invalid cache directory");
    fs::create_dir_all(&root)?;
    Ok(root)
}

pub(crate) fn minimum_sequence(directory: &Path) -> Result<u64> {
    match fs::read_to_string(directory.join("sequence")) {
        Ok(text) => Ok(text.trim().parse()?),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(0),
        Err(error) => Err(error.into()),
    }
}

pub(crate) fn remember_sequence(directory: &Path, sequence: u64) -> Result<()> {
    fs::create_dir_all(directory)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(directory.join("sequence.lock"))?;
    lock.lock()?;
    ensure!(
        sequence >= minimum_sequence(directory)?,
        "A newer catalog has already been verified"
    );
    write(directory, "sequence", sequence.to_string().as_bytes())
}

fn write(directory: &Path, name: &str, contents: &[u8]) -> Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    file.write_all(contents)?;
    file.as_file().sync_all()?;
    file.persist(directory.join(name))?;
    Ok(())
}

pub(crate) fn save_catalog(
    root: &Path,
    signed: &SignedCatalog,
    catalog: &Catalog,
    entry: &Entry,
) -> Result<PathBuf> {
    let image = entry.image.as_ref().context("Missing image")?;
    let directory = root.join(format!("{}-{}", catalog.sequence(), image.sha256));
    fs::create_dir_all(&directory)?;
    write(&directory, "catalog.sig", signed.signature.as_bytes())?;
    write(&directory, "catalog.json", &signed.bytes)?;
    Ok(directory)
}
