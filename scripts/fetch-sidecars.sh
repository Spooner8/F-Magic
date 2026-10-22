#!/usr/bin/env bash
# Downloads ffmpeg + pandoc and places them as Tauri sidecar binaries in
# src-tauri/binaries/ with the platform target-triple suffix Tauri expects.
# Run once after cloning, or whenever src-tauri/binaries/ is empty.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
bin_dir="$root/src-tauri/binaries"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$bin_dir"

triple="x86_64-unknown-linux-gnu"

echo "==> ffmpeg ($triple)"
curl -fL "https://github.com/BtbN/FFmpeg-Builds/releases/latest/download/ffmpeg-master-latest-linux64-gpl.tar.xz" \
  -o "$tmp/ffmpeg.tar.xz"
mkdir -p "$tmp/ffmpeg"
tar -xf "$tmp/ffmpeg.tar.xz" -C "$tmp/ffmpeg" --strip-components=1
ffmpeg_bin="$(find "$tmp/ffmpeg" -type f -name ffmpeg | head -n1)"
cp "$ffmpeg_bin" "$bin_dir/ffmpeg-$triple"
chmod +x "$bin_dir/ffmpeg-$triple"

echo "==> pandoc ($triple)"
asset_url="$(curl -fsSL https://api.github.com/repos/jgm/pandoc/releases/latest \
  | grep -o '"browser_download_url": *"[^"]*linux-amd64\.tar\.gz"' \
  | head -n1 | sed -E 's/.*"(https:[^"]+)"/\1/')"
curl -fL "$asset_url" -o "$tmp/pandoc.tar.gz"
mkdir -p "$tmp/pandoc"
tar -xzf "$tmp/pandoc.tar.gz" -C "$tmp/pandoc" --strip-components=1
pandoc_bin="$(find "$tmp/pandoc" -type f -name pandoc | head -n1)"
cp "$pandoc_bin" "$bin_dir/pandoc-$triple"
chmod +x "$bin_dir/pandoc-$triple"

echo "Done. Sidecars in $bin_dir:"
ls -la "$bin_dir"
