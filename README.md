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

- **Tray icon**: RDPDesk sits in the system tray with your profiles in the
  menu (groups become submenus). Closing the main window minimizes to the
  tray — use *Quit* in the tray menu to exit. On GNOME the tray needs the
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
- **Log**: the *☰ Log* button at the bottom of the sidebar opens a persistent
  application log — every launch (command shown with masked password), session
  end, and failure including the xfreerdp error lines. Failures don't toast —
  they light a red badge on the Log button (or open the log directly when you
  just clicked Launch). On disk: `~/.local/share/dev.matt.rdpdesk/logs/`
  (`rdpdesk.log`, rotated at ~1 MB; the newest 30 per-session xfreerdp logs
  are kept).
- **Changed host keys**: if a server's TLS certificate no longer matches the
  pin in `~/.config/freerdp/server/<host>_<port>.pem`, RDPDesk shows the new
  fingerprint and offers *Accept & reconnect*, which removes the stale pin so
  the next connect re-pins it. Servers that present a *different* certificate
  on a redirected connection (GNOME Remote Login's handover, some brokers) can
  never satisfy the pin — set the profile's certificate policy to *Ignore* on
  the Security tab instead.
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
