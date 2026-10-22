// Same reasoning as the overlay window: Tauri navigates straight to
// /settings, so this route needs a real settings/index.html in the static
// build, not just the SPA fallback.
export const prerender = true;
