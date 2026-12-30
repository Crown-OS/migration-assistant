use anyhow::{Context, Result, bail};
use std::{ffi::OsString, path::PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub enum Start {
    Welcome {
        offline: Option<PathBuf>,
        preview: bool,
    },
    #[cfg(any(windows, target_os = "linux"))]
    Stage { tree: PathBuf, preview: bool },
    #[cfg(debug_assertions)]
    Smoke,
}

impl Start {
    pub fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Self> {
        let mut offline = None;
        let mut preview = false;
        #[cfg(any(windows, target_os = "linux"))]
        let mut stage = false;
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--preview") if !preview => preview = true,
                Some("--offline") if offline.is_none() => {
                    offline = Some(args.next().context("Specify an offline folder")?.into())
                }
                #[cfg(any(windows, target_os = "linux"))]
                Some("--stage") if offline.is_none() => {
                    stage = true;
                    offline = Some(
                        args.next()
                            .context("Specify the verified release folder")?
                            .into(),
                    );
                }
                #[cfg(debug_assertions)]
                Some("--smoke-test") if offline.is_none() && args.next().is_none() => {
                    return Ok(Self::Smoke);
                }
                _ if offline.is_none() && !arg.to_string_lossy().starts_with('-') => {
                    offline = Some(arg.into())
                }
                _ => bail!("Usage: migration-assistant [--preview] [--offline FOLDER]"),
            }
        }
        #[cfg(any(windows, target_os = "linux"))]
        if stage {
            return Ok(Self::Stage {
                tree: offline.context("Missing staging folder")?,
                preview,
            });
        }
        Ok(Self::Welcome { offline, preview })
    }
}
