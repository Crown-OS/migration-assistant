use crate::Release;
#[cfg(any(windows, target_os = "linux"))]
use crate::Status;
use anyhow::Result;

#[cfg(target_os = "linux")]
pub fn launch(release: &Release) -> Result<()> {
    use anyhow::{Context, ensure};
    let mut child = std::process::Command::new("/usr/bin/pkexec");
    child
        .arg(std::env::current_exe()?)
        .arg("--stage")
        .arg(&release.tree);
    if release.entry.status == Status::Preview {
        child.arg("--preview");
    }
    let status = child
        .status()
        .context("Could not start the system authorization dialog. Install polkit first")?;
    ensure!(
        status.success(),
        "Authorization was canceled or the staging assistant failed"
    );
    Ok(())
}

#[cfg(windows)]
pub fn launch(release: &Release) -> Result<()> {
    use std::{os::windows::ffi::OsStrExt, ptr::null};
    use windows_sys::{
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
        core::w,
    };
    let executable: Vec<_> = std::env::current_exe()?
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    let preview = if release.entry.status == Status::Preview {
        " --preview"
    } else {
        ""
    };
    let folder = release
        .tree
        .to_str()
        .ok_or_else(|| anyhow::anyhow!("Invalid installation folder"))?;
    anyhow::ensure!(!folder.contains('"'), "Invalid installation folder");
    let args: Vec<_> = format!("--stage \"{}\"{preview}", folder.trim_end_matches('\\'))
        .encode_utf16()
        .chain([0])
        .collect();
    // All shell input buffers are NUL-terminated and remain valid until ShellExecuteW returns.
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            w!("runas"),
            executable.as_ptr(),
            args.as_ptr(),
            null(),
            SW_SHOWNORMAL,
        )
    };
    anyhow::ensure!(
        (result as isize) > 32,
        "Windows could not start the staging assistant"
    );
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn launch(_release: &Release) -> Result<()> {
    let status = std::process::Command::new("/usr/bin/open")
        .args(["-b", "org.crownos.installer"])
        .status()?;
    anyhow::ensure!(
        status.success(),
        "Install the signed CrownOS Installer package first"
    );
    Ok(())
}
