# RDPDesk

A FreeRDP 3 session manager for Linux and macOS built with Tauri 2 + Rust —
create, organize, and launch RDP connection profiles, Remmina-style. The GUI is
plain HTML/CSS/JS (no Node build step); sessions run as `xfreerdp3`/`xfreerdp`
(Linux) or `sdl-freerdp3` (macOS) child processes in their own windows and are
tracked/killable from the app.

## Requirements

- **macOS (DMG release)**: Self-contained — `sdl-freerdp3` is bundled inside `RDPDesk.app` (no Homebrew or Xcode Command Line Tools needed; macOS 13+).
- **Linux**: `xfreerdp3` / `xfreerdp` (FreeRDP 3.x) on PATH; building from source also needs Rust + `tauri-cli` 2.x and `webkit2gtk-4.1` / `gtk3` dev packages.
- **macOS (building from source)**: Rust + `tauri-cli` 2.x, Xcode Command Line Tools, and either `brew install freerdp` or `bash scripts/build-macos-freerdp.sh src-tauri/macos-bundle/freerdp` (with `--config tauri.macos-release.json`).

## Run / build

```bash
cd src-tauri
cargo tauri dev                     # development
cargo tauri build                   # Linux: deb/rpm/AppImage · macOS: .app/.dmg
cargo tauri build --bundles dmg     # macOS DMG only
```

On macOS, for unsigned local builds downloaded or copied into `/Applications`,
clear the quarantine attribute once before opening:

```bash
xattr -cr /Applications/RDPDesk.app
```

Credentials are stored natively in the desktop Secret Service (KDE Wallet /
GNOME Keyring) on Linux and macOS Keychain on macOS.

## Layout

- `src-tauri/src/profile.rs` — profile data model + xfreerdp argument builder (unit-tested)
- `src-tauri/src/main.rs` — Tauri commands, launch, session tracking/kill
- `src-tauri/src/storage.rs` — profile CRUD and persistent desktop keyring storage
- `ui/` — static frontend; the editor form is generated from the field schema at the top of `ui/app.js`

## Notes

- **Tray icon**: RDPDesk sits in the system tray with active sessions (raise /
  disconnect), pinned profiles, and grouped connections as submenus. Enable
  *Close window to tray* in **Settings** (bottom of the sidebar) to hide to the
  tray on close; when exiting with active sessions running, RDPDesk asks before
  quitting. On GNOME the tray needs the
  [AppIndicator extension](https://extensions.gnome.org/extension/615/appindicator-support/);
  KDE shows it out of the box.
- **Session toolbar**: enable *Session toolbar* on the Display tab for a
  hover tab at the top of the RDP window (pin, minimize, fullscreen toggle,
  disconnect). FreeRDP applies options at connect time only — changing
  profile settings requires reconnecting the session.
- **Sizing a session**: the Display tab's *Size / resolution* dropdown offers
  percentages of your screen plus common resolutions; picking one fills in
  width/height and enables smart sizing. Hosts that build their own session
  (Windows, xrdp) open at that resolution. Servers mirroring a physical
  monitor keep their own, so RDPDesk finds the session window once the window
  manager maps it and sizes it to match, with the desktop scaled into it.
  *Dynamic resolution* is the alternative — it asks the server to resize
  instead, and xfreerdp refuses to combine the two.
- **Sessions live in the sidebar**: running sessions are listed under
  *Sessions* with their uptime; clicking one brings its window to the front,
  and the power icon disconnects it. With *Keep out of the taskbar* on the
  Display tab, the session window is hidden from the taskbar and pager
  (`_NET_WM_STATE_SKIP_TASKBAR`), so RDPDesk's list is the only place it is
  tracked. Fullscreen sessions keep their taskbar entry regardless.
- **Log**: the *Log* button at the bottom of the sidebar opens both the
  persistent application log (`rdpdesk.log`, rotated at ~1 MB) and an in-app
  viewer for the newest 30 per-session `xfreerdp` logs. Click any `full log:`
  entry in the app log to jump directly to that session's raw output. Failures
  light a red badge on the Log button (or open the log directly when you just
  clicked Connect). On disk: `~/.local/share/dev.matt.rdpdesk/logs/` (mode `0600`).
- **Changed host keys**: if a server's TLS certificate no longer matches the
  pin in `~/.config/freerdp/server/<host>_<port>.pem`, RDPDesk shows the new
  fingerprint and offers *Accept & reconnect*, which removes the stale pin so
  the next connect re-pins it. Servers that present a *different* certificate
  on a redirected connection (GNOME Remote Login's handover, some brokers) can
  never satisfy the pin — set the profile's certificate policy to *Ignore* on
  the Security tab instead.
- **Fast navigation**: use *Quick connect* for a true one-off session (or opt
  in to save it), *Import .rdp* / export to move profiles between machines, `/`
  to search connections by name/host/group/user, `Ctrl+K` for the command
  palette (searches profiles, active sessions, and actions), and `Ctrl+N` for a
  new profile. The sun/moon button switches between dark and light themes.
- Profiles are stored atomically at `~/.config/dev.matt.rdpdesk/profiles.json`
  (mode `0600`). Clicking **Save** stores each entry's connection and gateway
  passwords in the desktop Secret Service (KDE Wallet or GNOME Keyring), so they
  survive application restarts, logout, and reboot. Plaintext passwords are kept
  out of `profiles.json` and out of the WebView UI, and are passed to FreeRDP 3
  over `/args-from:stdin` so secrets do not appear in `/proc/<pid>/cmdline`.
  Click **Clear** under a password field and save to remove a saved password and
  be prompted at launch instead.
- The Advanced tab appends arbitrary `xfreerdp` arguments, so any option not
  covered by the form is still reachable.
- The footer shows the exact generated command (passwords masked).

## Adding options to the form

Add an entry to the relevant tab in `TABS` (`ui/app.js`), a field on
`Profile` (`src-tauri/src/profile.rs`) with a default, and emit the argument
in `build_args`.

## Testing password persistence

```bash
cd src-tauri
cargo test --locked
# Opt-in: creates only random synthetic test entries in your desktop keyring,
# verifies save/edit/reload/clear/delete in separate processes, then removes them.
cargo test --locked profiles_persist_across_processes -- --ignored --nocapture
```

The regular suite checks that the selected credential backend is persistent and
that an inaccessible keyring causes an error without changing the profile file.
The opt-in check uses a temporary profile file, never your saved profiles, and
never connects to a remote desktop.
