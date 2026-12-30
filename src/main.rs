//! Native CrownUI assistant. Only the staging process opens disks and firmware.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod arguments;
#[cfg(any(target_os = "linux", windows))]
mod stage;
mod wizard;

use anyhow::Result;
use arguments::Start;
use crownui::{AppConfig, kit};

#[cfg(target_os = "linux")]
type Host = migration_platform_linux::Linux;
#[cfg(windows)]
type Host = migration_platform_windows::Windows;

fn main() -> Result<()> {
    let start = Start::parse(std::env::args_os().skip(1))?;
    #[cfg(any(target_os = "linux", windows))]
    {
        use migration_platform::Platform;
        if matches!(start, Start::Stage { .. }) {
            Host::require_elevation()?;
            Host::adopt_invoking_desktop();
        } else if Host::require_elevation().is_ok() && !cfg!(debug_assertions) {
            anyhow::bail!("Open Migration Assistant as your normal user.");
        }
    }
    let config = AppConfig::new("CrownOS Migration Assistant")
        .app_id("org.crownos.MigrationAssistant")
        .size(860, 565)
        .min_size(680, 465)
        .font(kit::inter_font().to_vec(), Some(kit::INTER_FAMILY));
    crownui::run(wizard::root(start), config)?;
    Ok(())
}
