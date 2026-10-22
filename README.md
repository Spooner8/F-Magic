# F-Magic

F-Magic is a small desktop file converter that lives in the system tray.
**Hold Shift while dragging a file** and a menu pops up with matching target formats and tools.
This works on the desktop.

Built with [Tauri 2](https://v2.tauri.app/), [SvelteKit](https://svelte.dev/docs/kit) and Rust.

> The user interface is currently in German.

## Features

**Conversion**

| Category       | Formats                                                   | Requires                  |
| -------------- | --------------------------------------------------------- | ------------------------- |
| Images         | png, jpg, webp, bmp, tiff, gif                            | ffmpeg (bundled)          |
| Audio / video  | mp3, wav, flac, ogg, aac, m4a, mp4, mkv, webm, mov, avi   | ffmpeg (bundled)          |
| Documents      | md, html, docx, odt, rtf, epub, tex, txt                  | pandoc (bundled)          |
| Archives       | zip, tar, gz, tgz, xz                                     | the OS's `tar`            |
| Office         | docx/odt/rtf, xlsx/ods/csv, pptx/odp → PDF and more; PDF → docx/odt | LibreOffice (optional) |
| Vector graphics | svg → png/pdf/eps, image → svg, PDF → png/svg (first page) | Inkscape (optional)   |

**PDF and image tools:** merge PDFs, split into single pages, rotate or remove pages, extract images,
compress, and combine images into a PDF or a collage. With LibreOffice installed, several Office
documents can also be merged into one PDF.

If LibreOffice or Inkscape is missing, F-Magic simply hides the formats that need them.

## Platforms

| System                     | Status             | Shift+drag overlay        |
| -------------------------- | ------------------ | ------------------------- |
| Windows 11                 | ✅                 | ✅                        |
| Windows 10 (1803 or later) | ✅                 | ✅                        |
| Linux, X11 session         | ✅                 | ✅                        |
| Linux, Wayland session     | ✅                 | ❌, drop window only      |
| macOS                      | ❌ not supported   | –                         |

Only **x86_64 (64-bit)** is supported, because the sidecar scripts only fetch those builds of ffmpeg and pandoc.

> **Wayland:** System-wide shift+drag detection requires X11. Under Wayland the overlay does not
> appear, but you can still drop files onto the main window. If you need the overlay, log in with an
> X11 session (e.g. "Ubuntu on Xorg" / "GNOME on Xorg" on the login screen).

---

## Installing on Windows

### 1. Prerequisites

| Component | Windows 11 | Windows 10 |
| --- | --- | --- |
| Microsoft C++ Build Tools ("Desktop development with C++") | required | required |
| WebView2 Runtime | preinstalled | usually present, otherwise install it |
| Rust (stable, ≥ 1.85) | required | required |
| Node.js (≥ 20.19, 22 LTS recommended) | required | required |
| Git | required | required |

The quickest way is `winget` in **PowerShell**. `winget` ships with Windows 11 and current Windows 10
releases; otherwise install "App Installer" from the Microsoft Store.

```powershell
# C++ Build Tools including the Windows SDK
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"

# Rust, Node.js, Git
winget install Rustlang.Rustup
winget install OpenJS.NodeJS.LTS
winget install Git.Git

# Windows 10 only, if WebView2 is missing
winget install Microsoft.EdgeWebView2Runtime
```

Then **open a new terminal** so `cargo`, `node` and `git` are on your `PATH`, and check:

```powershell
rustup default stable-msvc
rustc --version
node --version
```

Without `winget` you can install everything manually:
[Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) ·
[Rust](https://rustup.rs/) · [Node.js](https://nodejs.org/) · [Git](https://git-scm.com/download/win) ·
[WebView2](https://developer.microsoft.com/microsoft-edge/webview2/)

### 2. Optional tools

```powershell
winget install TheDocumentFoundation.LibreOffice   # Office formats, PDF → Word
winget install Inkscape.Inkscape                   # SVG, PDF → image
```

### 3. Set up the project

```powershell
git clone <repo-url> F-Magic
cd F-Magic
npm install

# Download ffmpeg + pandoc into src-tauri\binaries\ (once, about 400 MB)
powershell -ExecutionPolicy Bypass -File scripts\fetch-sidecars.ps1
```

### 4. Run or build

```powershell
npm run tauri dev      # development mode with hot reload
npm run tauri build    # release build with installers
```

The installers end up in `src-tauri\target\release\bundle\`:

- `nsis\F-Magic_<version>_x64-setup.exe`: per-user installer, no admin rights needed
- `msi\F-Magic_<version>_x64_en-US.msi`: MSI package, e.g. for deployment via GPO or Intune

---

## Installing on Linux

### 1. System packages

Tauri 2 needs **WebKitGTK 4.1**. Older distributions such as Ubuntu 20.04 or Debian 11 don't ship it
and are therefore not supported.

<details open>
<summary><b>Ubuntu 22.04 / 24.04 and later · Debian 12 / 13 · Linux Mint 21+ · Pop!_OS 22.04+</b></summary>

```bash
sudo apt update
sudo apt install -y build-essential curl wget file git \
  libwebkit2gtk-4.1-dev libssl-dev libxdo-dev \
  libayatana-appindicator3-dev librsvg2-dev \
  libx11-dev libxtst-dev
```

</details>

<details>
<summary><b>Fedora 40 / 41 / 42 and later</b></summary>

```bash
sudo dnf check-update
sudo dnf install -y webkit2gtk4.1-devel openssl-devel curl wget file git \
  libappindicator-gtk3-devel librsvg2-devel libxdo-devel \
  libX11-devel libXtst-devel

# Compiler toolchain (Fedora 41+)
sudo dnf group install -y development-tools c-development
# Fedora 40:
# sudo dnf group install -y "C Development Tools and Libraries"
```

</details>

<details>
<summary><b>Arch Linux · Manjaro · EndeavourOS</b></summary>

```bash
sudo pacman -Syu --needed base-devel curl wget file git openssl \
  webkit2gtk-4.1 appmenu-gtk-module libappindicator-gtk3 librsvg \
  xdotool libxtst
```

</details>

<details>
<summary><b>openSUSE Tumbleweed / Leap 15.6</b></summary>

```bash
sudo zypper in -y webkit2gtk3-devel libopenssl-devel curl wget file git \
  libappindicator3-1 librsvg-devel libX11-devel libXtst-devel
sudo zypper in -y -t pattern devel_basis
```

</details>

### 2. Rust and Node.js

```bash
# Rust (stable, ≥ 1.85)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"

# Node.js 22 LTS via nvm, independent of the distribution
curl -o- https://raw.githubusercontent.com/nvm-sh/nvm/v0.40.3/install.sh | bash
source ~/.nvm/nvm.sh
nvm install 22
```

Your distribution's Node.js packages work too, as long as they are at least version 20.19
(check with `node --version`).

### 3. Optional tools

```bash
sudo apt install libreoffice inkscape        # Debian / Ubuntu
sudo dnf install libreoffice inkscape        # Fedora
sudo pacman -S libreoffice-fresh inkscape    # Arch
sudo zypper in libreoffice inkscape          # openSUSE
```

F-Magic finds both programs on the `PATH` and under `/usr/bin`, `/opt/libreoffice` and `/snap/bin`.
Flatpak installations are **not** detected.

### 4. Set up the project

```bash
git clone <repo-url> F-Magic
cd F-Magic
npm install

# Download ffmpeg + pandoc into src-tauri/binaries/ (once)
bash scripts/fetch-sidecars.sh
```

### 5. Run or build

```bash
npm run tauri dev      # development mode
npm run tauri build    # release build
```

The packages end up in `src-tauri/target/release/bundle/`:

```bash
# Debian / Ubuntu
sudo apt install ./src-tauri/target/release/bundle/deb/F-Magic_*_amd64.deb

# Fedora / openSUSE
sudo dnf install ./src-tauri/target/release/bundle/rpm/F-Magic-*.x86_64.rpm
sudo zypper in ./src-tauri/target/release/bundle/rpm/F-Magic-*.x86_64.rpm

# Any distribution (portable)
chmod +x src-tauri/target/release/bundle/appimage/F-Magic_*_amd64.AppImage
./src-tauri/target/release/bundle/appimage/F-Magic_*_amd64.AppImage
```

### Tray icon on GNOME

GNOME doesn't show tray icons by default. Install the
[AppIndicator and KStatusNotifierItem Support](https://extensions.gnome.org/extension/615/appindicator-support/)
extension. Ubuntu already has it enabled. KDE Plasma, XFCE and Cinnamon need nothing extra.

---

## Usage

1. Start F-Magic. It appears in the system tray.
2. Drag a file **while holding Shift**. The format menu appears.
3. Drop it on the target format or tool. The result is saved.

The tray menu (**Fenster öffnen**, **Einstellungen**, **Beenden**) gives you access to:

- **Output folder:** next to the original file or in a fixed folder
- **Autostart:** start F-Magic automatically when you log in

Closing the main window keeps F-Magic running in the tray. To quit, use the tray menu.

## Project structure

```
F-Magic/
├── src/                     SvelteKit frontend (main window, overlay, settings)
├── src-tauri/
│   ├── src/
│   │   ├── conversion/      format routing and engines (ffmpeg, pandoc, tar, LibreOffice, Inkscape)
│   │   ├── file_tools.rs    PDF and image tools
│   │   ├── global_drag_watcher.rs   shift+drag detection
│   │   └── platform.rs      platform checks (X11/Wayland)
│   ├── binaries/            ffmpeg + pandoc sidecars (not in git, fetched by script)
│   └── tauri.conf.json
└── scripts/
    ├── fetch-sidecars.ps1   fetch sidecars for Windows
    └── fetch-sidecars.sh    fetch sidecars for Linux
```

## Troubleshooting

| Problem | Solution |
| --- | --- |
| `resource path binaries/ffmpeg-… doesn't exist` | Run the sidecar script for your system (see above). |
| Windows: `link.exe not found` | The C++ Build Tools are missing or Rust uses the GNU toolchain: `rustup default stable-msvc`. |
| Windows: script is blocked | Run it with `powershell -ExecutionPolicy Bypass -File …`. |
| Linux: `webkit2gtk-4.1 not found` | Install the system packages from step 1, or upgrade a distribution that is too old. |
| Linux: overlay doesn't appear | Are you on Wayland? Check `echo $XDG_SESSION_TYPE`. The overlay requires X11. |
| Office/SVG formats missing from the menu | Install LibreOffice or Inkscape and restart F-Magic. |
| Port 1420 in use (`tauri dev`) | Stop the other Vite process; the port is fixed. |

## License

MIT
