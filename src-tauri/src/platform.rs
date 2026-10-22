/// Whether the system-wide shift-drag overlay can work on this machine.
///
/// Windows: always, via OLE drag-and-drop.
/// Linux: only under X11 sessions - rdev's global hooks are implemented via
/// XRecord, which cannot see events delivered to native Wayland clients, so
/// enabling this under Wayland would silently never fire. Those users still
/// get the regular drop-window experience from the main window.
/// Anything else (macOS, etc.): not targeted by this project.
#[cfg(windows)]
pub fn global_overlay_supported() -> bool {
    true
}

#[cfg(target_os = "linux")]
pub fn global_overlay_supported() -> bool {
    std::env::var("XDG_SESSION_TYPE")
        .map(|v| v.eq_ignore_ascii_case("x11"))
        .unwrap_or(false)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn global_overlay_supported() -> bool {
    false
}
