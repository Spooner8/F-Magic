// Tauri loads this window by navigating straight to /overlay (not via the
// client router), so adapter-static needs to emit a real overlay/index.html
// rather than relying on the SPA fallback - otherwise a production build
// would just serve the main window's shell here instead.
export const prerender = true;
