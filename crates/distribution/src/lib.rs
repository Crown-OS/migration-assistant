//! Resolve and download as the desktop user. The elevated process always verifies a private copy.
mod cache;
mod elevate;
mod local;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use install_catalog::Catalog;
use install_download::{Client, SignedCatalog, download, payload_urls};
use install_platform::Machine;

pub use elevate::launch;
pub use install_catalog::{Entry, Status};
pub use local::{VerifiedTree, private_tree};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn validate_target(entry: &Entry) -> Result<()> {
    if let Some(platform) = option_env!("CROWNOS_ASSISTANT_PLATFORM") {
        ensure!(
            entry.platform.id() == platform,
            "This assistant is for {platform}. Download the {} assistant from crownos.org/download.",
            entry.platform.id()
        );
    }
    Ok(())
}

fn signing_key() -> Result<&'static str> {
    option_env!("CROWNOS_CATALOG_PUBLIC_KEY").context(
        "This build has no release verification key. Get a signed Migration Assistant from crownos.org/download."
    )
}

#[derive(Clone)]
pub struct Release {
    pub entry: Entry,
    pub tree: PathBuf,
    pub offline: bool,
}

impl Release {
    pub fn discover(source: Option<&Path>, preview: bool) -> Result<Self> {
        let machine = Machine::detect()?;
        let key = signing_key()?;
        let cache = cache::user_directory()?;
        let minimum = cache::minimum_sequence(&cache)?;
        let signed = match source {
            Some(root) => local::read_catalog(root)?,
            None => Client::default().catalog()?,
        };
        let catalog = signed.verify(key, minimum)?;
        let entry = catalog.select(&machine, VERSION, preview)?.clone();
        validate_target(&entry)?;
        let tree = match source {
            Some(path) => path.canonicalize()?,
            None => cache::save_catalog(&cache, &signed, &catalog, &entry)?,
        };
        cache::remember_sequence(&cache, catalog.sequence())?;
        Ok(Self {
            entry,
            tree,
            offline: source.is_some(),
        })
    }

    pub fn total(&self) -> u64 {
        self.entry.payload.iter().map(|file| file.size).sum()
    }

    pub fn prepare(&self, mut progress: impl FnMut(u64) -> bool) -> Result<()> {
        let image = self.entry.image.as_ref().context("No installation image")?;
        let client = Client::default();
        let mut received = 0;
        for file in &self.entry.payload {
            let destination = self.tree.join(&file.path);
            if self.offline {
                install_download::verify(&destination, file)?;
            } else {
                std::fs::create_dir_all(
                    destination.parent().context("Missing payload directory")?,
                )?;
                let addresses = payload_urls(image, &file.path)?;
                download(&client, &addresses, file, &destination, |bytes| {
                    progress(received + bytes)
                })?;
            }
            received += file.size;
            ensure!(progress(received), "Download canceled");
        }
        Ok(())
    }
}
