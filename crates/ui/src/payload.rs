//! Where the payload comes from: an extracted tree, a CrownOS `.iso`, or a default location.

use std::path::Path;

use anyhow::{Context as _, Result};
use migration_payload::Source;
use migration_platform::{Platform, Volume};

/// The source, plus the mounted image it reads from, which must outlive it.
pub(crate) fn locate<P: Platform>(argument: Option<&Path>) -> (Option<P::Volume>, Result<Source>) {
    let Some(image_path) = argument.filter(|path| path.is_file()) else {
        return (None, Source::discover(argument));
    };
    match P::mount_image(image_path) {
        Ok(image) => {
            let source = Source::from_path(image.root())
                .with_context(|| format!("{} is not a CrownOS ISO", image_path.display()));
            (Some(image), source)
        }
        Err(error) => (None, Err(error)),
    }
}
