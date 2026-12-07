# isolix

Isometric architecture diagrams for Windows, Linux and macOS: put 3D blocks on a grid, link them, group them in zones, write on the floor, and export the result as SVG or PNG. A single native binary written in Rust with [egui](https://github.com/emilk/egui), with no account, no telemetry and no network access.

## Download

| System | File | Install |
|---|---|---|
| Windows 10 and 11 | [`isolix-windows-setup.exe`](https://github.com/org-helix/isolix/releases/latest/download/isolix-windows-setup.exe) | Run it: isolix installs for the current user, no administrator rights. |
| macOS 11 or later (Apple Silicon and Intel) | [`isolix-macos.dmg`](https://github.com/org-helix/isolix/releases/latest/download/isolix-macos.dmg) | Open it and drag isolix to Applications. |
| Linux (x86-64) | [`isolix-linux.AppImage`](https://github.com/org-helix/isolix/releases/latest/download/isolix-linux.AppImage) | `chmod +x isolix-linux.AppImage`, then run it. |

isolix is not code-signed yet: the first time, Windows SmartScreen asks to confirm (**More info → Run anyway**) and macOS asks you to allow it in **System Settings → Privacy & Security → Open Anyway**.

## Features

- **Blocks**: service, server, database, storage, function, API gateway, load balancer, message queue, container, cloud, user, authentication, sensor, pipeline, monitoring, mobile. Each has a name, a colour and a size (1×1 to 3×3). They are generic shapes: no vendor logos.
- **Links** follow the grid axes: solid or dashed, with no, one or two arrow heads, and a label.
- **Zones** group blocks; **floor texts** make titles.
- **Editing**: select one or many, drag, duplicate, copy and paste (also between two windows), undo and redo.
- **Views**: isometric or from above.
- **Files**: `.isolix` (JSON). **Export** to PNG or SVG, with text turned into paths, or copy the picture to the clipboard.
- French and English, dark and light.

## Shortcuts

| Shortcut | Action |
|---|---|
| `V`, `L`, `Z`, `T` | Select, link, zone, floor text (`L` with two blocks selected links them) |
| `Enter` | Place the chosen block, or rename the selection |
| Arrows | Move the selection |
| `Page Up`, `Page Down` | Select the previous or next element |
| `F`, `I` | Show everything, switch between isometric and top view |
| `Ctrl+Z`, `Ctrl+Y` | Undo, redo |
| `Ctrl+C`, `Ctrl+X`, `Ctrl+V`, `Ctrl+D` | Copy, cut, paste, duplicate |
| `Ctrl+N`, `Ctrl+O`, `Ctrl+S`, `Ctrl+Shift+S` | New, open, save, save as |
| `Ctrl+E` | Export as PNG |
| `Ctrl+Shift+C` | Copy the diagram as an image |

Scroll to zoom, drag with the right or middle button (or `Space` + drag) to pan, and click the same spot again with the Select tool to cycle through overlapping links.

## Development

```sh
cargo run --release
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

On Linux, building needs `libxkbcommon-dev libwayland-dev libgl1-mesa-dev` and the `libxcb-*` headers (see `.github/workflows/ci.yml`).

`ISOLIX_SAMPLE=some/dir cargo test write_sample` writes the built-in example as images, to check the drawing.

Code map: `model.rs` (the diagram), `iso.rs` (projection), `scene.rs` (diagram to flat shapes), `shapes.rs` (the blocks), `canvas.rs` (painting and mouse), `export.rs` (SVG and PNG), `app.rs` (state, menus, shortcuts), `panels.rs` (library and properties), `io.rs`, `history.rs`, `example.rs`, `theme.rs`, `titlebar.rs`, `i18n.rs`. The plan is in [docs/PLAN.md](docs/PLAN.md).

### Android (in progress, not released)

`bash packaging/android/build-apk.sh` builds `dist/isolix-android.apk` (arm64, Android 11 or later, debug-signed) with the SDK, the NDK and `rustup target add aarch64-linux-android`. Diagrams and exports go to `Download/isolix`.

## Releasing

Raise `version` in `Cargo.toml`, write `docs/releases/vX.Y.Z.md`, push a `vX.Y.Z` tag: `.github/workflows/release.yml` builds the Windows installer, the macOS disk image and the Linux AppImage.

## Licence

isolix is free software, released under the [GNU General Public License, version 3](LICENSE). The bundled fonts keep their own licence (SIL Open Font License); icons are from [Lucide](https://lucide.dev) (ISC).

Questions, ideas and bug reports are welcome in the [issues](https://github.com/org-helix/isolix/issues). Before sending a change, read the [Helix contributing guide](https://github.com/org-helix/.github/blob/main/CONTRIBUTING.md); to report a security problem, follow the [security policy](https://github.com/org-helix/.github/blob/main/SECURITY.md).
