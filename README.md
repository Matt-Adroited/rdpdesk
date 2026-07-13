# RDPDesk

A FreeRDP session manager built with Tauri 2 + Rust — create, organize, and
launch RDP connection profiles, Remmina-style. The GUI is plain HTML/CSS/JS
rendered by WebKitGTK (no Node build step); sessions run as `xfreerdp`
child processes in their own windows and are tracked/killable from the app.

## Requirements

- Rust + `tauri-cli` 2.x (`cargo install tauri-cli`)
- `xfreerdp` (FreeRDP 3.x) on PATH
- webkit2gtk-4.1 / gtk3 dev packages

## Run / build

```bash
cd src-tauri
cargo tauri dev      # development
cargo tauri build    # produces deb/rpm/AppImage bundles
```

## Layout

- `src-tauri/src/profile.rs` — profile data model + xfreerdp argument builder (unit-tested)
- `src-tauri/src/main.rs` — Tauri commands: profile CRUD, launch, session tracking/kill
- `ui/` — static frontend; the editor form is generated from the field schema at the top of `ui/app.js`

## Notes

- Profiles are stored at `~/.config/dev.matt.rdpdesk/profiles.json`.
  **Passwords are stored in plain text** — leave the password field empty to
  be prompted at launch instead.
- The Advanced tab appends arbitrary `xfreerdp` arguments, so any option not
  covered by the form is still reachable.
- The footer shows the exact generated command (passwords masked).

## Adding options to the form

Add an entry to the relevant tab in `TABS` (`ui/app.js`), a field on
`Profile` (`src-tauri/src/profile.rs`) with a default, and emit the argument
in `build_args`.
