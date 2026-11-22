//! `sudo` and `pkexec` drop `WAYLAND_DISPLAY`, and `sudo -E` keeps it but loses the user's
//! `XDG_RUNTIME_DIR` it is relative to. Either way an elevated window would fall back to X11
//! and be refused without the user's Xauthority, so the socket is pinned to an absolute path.

use std::env;
use std::fs;
use std::path::PathBuf;

use super::wire;

const WAYLAND_DISPLAY: &str = "WAYLAND_DISPLAY";
const INVOKING_UID_VARIABLES: [&str; 2] = ["SUDO_UID", "PKEXEC_UID"];
const USER_RUNTIME_ROOT: &str = "/run/user";

pub fn adopt_invoking_desktop() {
    let Some(socket) = invoking_wayland_socket() else {
        return;
    };
    // SAFETY: called from `main` before the UI or any worker thread is started.
    unsafe { env::set_var(WAYLAND_DISPLAY, socket) };
}

fn invoking_wayland_socket() -> Option<PathBuf> {
    let uid: u32 = INVOKING_UID_VARIABLES
        .iter()
        .find_map(|variable| env::var(variable).ok()?.parse().ok())?;
    let runtime_dir = PathBuf::from(USER_RUNTIME_ROOT).join(uid.to_string());
    let inherited = env::var_os(WAYLAND_DISPLAY).map(|display| runtime_dir.join(display));
    if let Some(socket) = inherited.filter(|socket| socket.exists()) {
        return Some(socket);
    }
    let names: Vec<_> = fs::read_dir(&runtime_dir)
        .ok()?
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect();
    let socket = wire::wayland_socket(names.iter().map(String::as_str))?;
    Some(runtime_dir.join(socket))
}
