//! Elevation and `SeSystemEnvironmentPrivilege`, without which firmware variables are
//! read-only.
//!
//! Enabled here before `efivar` tries: `AdjustTokenPrivileges` reports success even when it
//! assigned nothing, and `efivar` neither checks `ERROR_NOT_ALL_ASSIGNED` nor avoids
//! panicking. Applied to the process token, so it covers every thread.

use anyhow::{Context as _, Result, bail, ensure};
use windows::Win32::Foundation::{CloseHandle, ERROR_NOT_ALL_ASSIGNED, GetLastError, HANDLE, LUID};
use windows::Win32::Security::{
    AdjustTokenPrivileges, GetTokenInformation, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW,
    SE_PRIVILEGE_ENABLED, TOKEN_ACCESS_MASK, TOKEN_ADJUST_PRIVILEGES, TOKEN_ELEVATION,
    TOKEN_PRIVILEGES, TOKEN_QUERY, TokenElevation,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::HSTRING;

use migration_util::APP_NAME;

const SE_SYSTEM_ENVIRONMENT_NAME: &str = "SeSystemEnvironmentPrivilege";

struct ProcessToken(HANDLE);

impl ProcessToken {
    fn open(access: TOKEN_ACCESS_MASK) -> Result<Self> {
        let mut handle = HANDLE::default();
        // SAFETY: the current-process pseudo-handle is always valid; `handle` is a live out-param.
        unsafe { OpenProcessToken(GetCurrentProcess(), access, &mut handle) }
            .context("could not open this process's security token")?;
        Ok(Self(handle))
    }
}

impl Drop for ProcessToken {
    fn drop(&mut self) {
        // SAFETY: the handle is owned by this value and closed exactly once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

pub fn require_elevation() -> Result<()> {
    let token = ProcessToken::open(TOKEN_QUERY)?;
    let mut elevation = TOKEN_ELEVATION::default();
    let mut returned = 0;
    // SAFETY: the buffer and its length describe one `TOKEN_ELEVATION`, as `TokenElevation` returns.
    unsafe {
        GetTokenInformation(
            token.0,
            TokenElevation,
            Some((&raw mut elevation).cast()),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        )
    }
    .context("could not read the elevation state of this process")?;
    ensure!(
        elevation.TokenIsElevated != 0,
        "{APP_NAME} has to run as an administrator: resizing a partition and writing a UEFI boot \
         entry both need it. Right-click the program and choose \"Run as administrator\"."
    );
    Ok(())
}

/// Idempotent.
pub fn enable_system_environment_privilege() -> Result<()> {
    let mut luid = LUID::default();
    // SAFETY: `None` selects the local system; `luid` is a live out-param.
    unsafe { LookupPrivilegeValueW(None, &HSTRING::from(SE_SYSTEM_ENVIRONMENT_NAME), &mut luid) }
        .with_context(|| {
        format!("this version of Windows does not know {SE_SYSTEM_ENVIRONMENT_NAME}")
    })?;

    let token = ProcessToken::open(TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY)?;
    let privileges = TOKEN_PRIVILEGES {
        PrivilegeCount: 1,
        Privileges: [LUID_AND_ATTRIBUTES {
            Luid: luid,
            Attributes: SE_PRIVILEGE_ENABLED,
        }],
    };
    // SAFETY: `privileges` outlives the call and its count matches its one entry.
    unsafe {
        AdjustTokenPrivileges(token.0, false, Some(&privileges), 0, None, None)
            .context("could not adjust this process's token privileges")?;
        if GetLastError() == ERROR_NOT_ALL_ASSIGNED {
            bail!(
                "Windows refused to grant {SE_SYSTEM_ENVIRONMENT_NAME} to this process. The \
                 process may not really be elevated, or local policy has removed the privilege."
            );
        }
    }
    Ok(())
}
