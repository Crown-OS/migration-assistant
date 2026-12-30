use std::{fs, io::Read, path::Path};

use anyhow::{Result, ensure};
use install_catalog::MAX_CATALOG_BYTES;
use install_download::{SignedCatalog, copy_verified};
use install_platform::Machine;

use crate::{Entry, VERSION, cache, signing_key};

fn bounded(path: &Path, limit: usize) -> Result<Vec<u8>> {
    ensure!(
        fs::symlink_metadata(path)?.is_file(),
        "Expected a regular file"
    );
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= limit, "Release information is too large");
    Ok(bytes)
}

pub(crate) fn read_catalog(tree: &Path) -> Result<SignedCatalog> {
    Ok(SignedCatalog {
        bytes: bounded(&tree.join("catalog.json"), MAX_CATALOG_BYTES)?,
        signature: String::from_utf8(bounded(&tree.join("catalog.sig"), 130)?)?,
    })
}

#[derive(Debug)]
pub struct VerifiedTree {
    pub directory: tempfile::TempDir,
    pub entry: Entry,
}

pub fn private_tree(root: &Path, state: &Path, preview: bool) -> Result<VerifiedTree> {
    verify_to(root, state, &Machine::detect()?, preview, signing_key()?)
}

fn verify_to(
    root: &Path,
    state: &Path,
    machine: &Machine,
    preview: bool,
    key: &str,
) -> Result<VerifiedTree> {
    let signed = read_catalog(root)?;
    let catalog = signed.verify(key, cache::minimum_sequence(state)?)?;
    let entry = catalog.select(machine, VERSION, preview)?.clone();
    crate::validate_target(&entry)?;
    ensure!(
        !entry.payload.is_empty(),
        "Use the macOS installer for this hardware"
    );
    cache::remember_sequence(state, catalog.sequence())?;
    let directory = tempfile::Builder::new()
        .prefix("verified-")
        .tempdir_in(state)?;
    for file in &entry.payload {
        let destination = directory.path().join(&file.path);
        fs::create_dir_all(
            destination
                .parent()
                .ok_or_else(|| anyhow::anyhow!("Invalid file name"))?,
        )?;
        copy_verified(&root.join(&file.path), &destination, file)?;
    }
    Ok(VerifiedTree { directory, entry })
}

#[cfg(test)]
mod tests;
