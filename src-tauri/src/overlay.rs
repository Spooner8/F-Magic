use tauri::{AppHandle, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const OVERLAY_LABEL: &str = "overlay";
// Must comfortably fit the widest pie-menu wheel: up to 9 petals (5 big
// "tool" petals + 4 convert petals) can appear for a single PDF, which needs
// a radius of ~172px plus half a tool petal (52px) from center - 420 was
// clipping that at the window edge.
pub const OVERLAY_SIZE: f64 = 480.0;

// Parked far outside any monitor. The window must stay "visible" here (not
// hidden) so the OS compositor actually composes it and registers it as a
// native drag-and-drop target - toggling visibility later does not
// re-register that, only the initial composited state does.
const PARK_X: i32 = -10_000;
const PARK_Y: i32 = -10_000;

pub fn create(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    WebviewWindowBuilder::new(app, OVERLAY_LABEL, WebviewUrl::App("overlay".into()))
        .title("F-Magic")
        .inner_size(OVERLAY_SIZE, OVERLAY_SIZE)
        .position(PARK_X as f64, PARK_Y as f64)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .focused(false)
        .visible(true)
        .build()
        .inspect(|w| {
            // The builder's own .position() is unreliable for the initial
            // placement (observed landing near the window's default spot
            // instead), so park explicitly once the window actually exists.
            park(w);
        })
}

pub fn park(window: &WebviewWindow) {
    let _ = window.set_position(PhysicalPosition::new(PARK_X, PARK_Y));
}

pub fn show_at(window: &WebviewWindow, cursor_x: i32, cursor_y: i32) {
    let half = (OVERLAY_SIZE / 2.0) as i32;
    let _ = window.set_position(PhysicalPosition::new(cursor_x - half, cursor_y - half));
}
