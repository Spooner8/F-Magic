use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;

use tauri::{AppHandle, Manager};

use crate::overlay;

/// Watches global mouse/keyboard state (even outside the app's own windows)
/// and slides the parked overlay window under the cursor whenever the user
/// holds Shift while dragging - mirroring Tangerine's shift-drag gesture.
///
/// Only meaningful on Windows and X11 Linux sessions; the caller is expected
/// to gate this behind `platform::global_overlay_supported()` since rdev's
/// global hooks don't see native Wayland clients.
pub fn spawn(app: AppHandle, menu_active: Arc<AtomicBool>) {
    thread::spawn(move || {
        let mut shift_held = false;
        let mut button_held = false;
        let mut last_x = 0.0_f64;
        let mut last_y = 0.0_f64;
        // Tracks whether the overlay currently sits at the cursor (rather
        // than parked off-screen), so park() only gets called on the actual
        // transition instead of on every single global mouse move.
        let mut armed = false;
        // True once the frontend has confirmed the pie menu actually showed
        // (list_actions came back non-empty) - distinguishes "still waiting
        // for that round trip" from "it was up and is now gone again".
        let mut menu_was_shown = false;
        // Set once the user backs out of an up-and-running menu (drags past
        // its bounds, or hits Escape) without picking an action, while still
        // holding shift+button. Without this, the next MouseMove would just
        // re-arm the overlay under the new cursor position and re-trap them
        // the instant the cursor re-enters it - this flag hands the rest of
        // the OS drag back to whatever is actually under the cursor instead,
        // for the remainder of this drag gesture.
        let mut declined = false;

        // `allow_arm` is only true when called from an actual MouseMove: if we
        // slid the overlay under the cursor the instant Shift+button both
        // become true (e.g. the user was already holding Shift before
        // clicking an icon), it would sit on top of that icon before any
        // drag ever started, and Explorer never sees the mouse movement it
        // needs to recognize a drag - the file just looks "stuck". Key/button
        // press transitions may still park the overlay (always safe), they
        // just must never be what first shows it.
        let update = move |shift_held: bool, button_held: bool, x: f64, y: f64, allow_arm: bool| {
            let Some(window) = app.get_webview_window(overlay::OVERLAY_LABEL) else {
                return;
            };
            let menu_showing = menu_active.load(Ordering::SeqCst);
            if shift_held && button_held {
                if declined {
                    // Already backed out of this drag once - don't re-trap
                    // the cursor on every subsequent move.
                    return;
                }
                if menu_showing {
                    menu_was_shown = true;
                } else if menu_was_shown {
                    // Menu was up and just disappeared while the drag is
                    // still going (left its bounds, or Escape) rather than
                    // via a completed drop - let the OS take it from here.
                    overlay::park(&window);
                    armed = false;
                    menu_was_shown = false;
                    declined = true;
                } else if allow_arm {
                    // Once the pie menu is up, the window must hold still:
                    // it's centered on wherever the cursor was when the menu
                    // appeared, and the user now needs to move the cursor
                    // *away* from that center to aim at a petal. Still
                    // following the cursor here would re-center it under the
                    // petal they're aiming for, defeating the whole gesture.
                    // Until it's up, re-centering on every move is fine and
                    // keeps the window tracking the cursor while we wait on
                    // the (async) list_actions round trip.
                    overlay::show_at(&window, x as i32, y as i32);
                    armed = true;
                }
            } else {
                if armed && !menu_showing {
                    overlay::park(&window);
                    armed = false;
                }
                // Gesture ended (shift or button let go) - start clean next time.
                menu_was_shown = false;
                declined = false;
            }
        };
        let mut update = update;

        let callback = move |event: rdev::Event| match event.event_type {
            // On Windows this assignment is immediately superseded by the
            // live GetAsyncKeyState resync on the next MouseMove (see
            // below); it's only load-bearing on non-Windows platforms where
            // that resync doesn't apply, hence the lint suppression here.
            #[cfg_attr(windows, allow(unused_assignments))]
            rdev::EventType::KeyPress(key) if is_shift(key) => {
                shift_held = true;
            }
            rdev::EventType::KeyRelease(key) if is_shift(key) => {
                shift_held = false;
                update(shift_held, button_held, last_x, last_y, false);
            }
            rdev::EventType::ButtonPress(rdev::Button::Left) => {
                button_held = true;
            }
            rdev::EventType::ButtonRelease(rdev::Button::Left) => {
                button_held = false;
                // Not parking here on purpose: if the drop landed on the
                // overlay, the pie menu is about to become active and must
                // stay exactly where it is until the user acts on it. The
                // next mouse move after dismissal is what parks it again.
            }
            rdev::EventType::MouseMove { x, y } => {
                last_x = x;
                last_y = y;
                // rdev's global low-level hook can occasionally miss a
                // KeyRelease for Shift (e.g. when another hook or a UAC/focus
                // transition briefly steals the event), which would leave
                // `shift_held` stuck `true` forever and pop the menu on every
                // ordinary drag afterwards. MouseMove fires continuously
                // during any drag, so resyncing from the OS's live modifier
                // state here self-heals that desync almost immediately.
                #[cfg(windows)]
                {
                    shift_held = live_shift_down();
                }
                update(shift_held, button_held, x, y, true);
            }
            _ => {}
        };

        if let Err(err) = rdev::listen(callback) {
            eprintln!("global drag watcher failed to start: {err:?}");
        }
    });
}

fn is_shift(key: rdev::Key) -> bool {
    matches!(key, rdev::Key::ShiftLeft | rdev::Key::ShiftRight)
}

#[cfg(windows)]
fn live_shift_down() -> bool {
    const VK_SHIFT: i32 = 0x10;
    unsafe extern "system" {
        fn GetAsyncKeyState(vkey: i32) -> i16;
    }
    unsafe { (GetAsyncKeyState(VK_SHIFT) as u16 & 0x8000) != 0 }
}
