const { invoke } = window.__TAURI__.core;

/* ---------------- field schema: drives the whole editor ---------------- */
const TABS = [
  {
    id: "connection", label: "Connection",
    fields: [
      { key: "host", label: "Host", type: "text", ph: "server.example.com" },
      { key: "port", label: "Port", type: "number", min: 1, max: 65535 },
      { key: "username", label: "Username", type: "text" },
      { key: "domain", label: "Domain", type: "text" },
      { key: "password", label: "Password", type: "password",
        hint: "Stored in the desktop keyring and never kept in the UI. Leave unset to be asked when connecting." },
      { key: "group", label: "Group", type: "text", ph: "e.g. Work", list: "group-suggestions",
        hint: "Sorts the connection into a collapsible folder in the sidebar." },
      { key: "envTag", label: "Environment badge", type: "select",
        options: [["", "None"], ["prod", "Production"], ["staging", "Staging"], ["dev", "Development"], ["lab", "Lab"], ["personal", "Personal"]],
        hint: "Optional color-coded tag to distinguish sensitive hosts at a glance." },
      { key: "adminConsole", label: "Connect to the console session", type: "check" },
      { key: "autoReconnect", label: "Automatically reconnect on drop", type: "check",
        hint: "Recovers the session automatically if your VPN or Wi-Fi blips." },
      { key: "autoReconnectRetries", label: "Max reconnect retries", type: "number", min: 0, max: 1000,
        hint: "0 uses FreeRDP's default retry behavior." },
      { key: "timeoutMs", label: "Connection timeout (ms)", type: "number", min: 0, max: 120000,
        hint: "0 uses default (9000 ms). Increase for slow VPNs or waking servers." },
      { key: "remoteApp", label: "RemoteApp program", type: "text", ph: "e.g. ||calc or C:\\Program Files\\...",
        hint: "Optional: launch a single remote application seamlessly instead of a full desktop." },
      { key: "remoteAppArgs", label: "RemoteApp arguments", type: "text", ph: "optional command-line args" },
    ],
  },
  {
    id: "display", label: "Display",
    fields: [
      { key: "fullscreen", label: "Open fullscreen", type: "check" },
      { key: "workarea", label: "Fill available work area", type: "check",
        hint: "Opens sized to the usable screen space while keeping your local panel/taskbar visible." },
      { key: "decorations", label: "Show window titlebar & border", type: "check",
        hint: "Turn off for a borderless windowed session." },
      { key: "multimon", label: "Use all monitors", type: "check" },
      { key: "span", label: "Span across monitors", type: "check",
        hint: "Treats multiple monitors as one single continuous desktop surface." },
      { key: "monitors", label: "Specific monitor IDs", type: "monitors",
        hint: "Restrict fullscreen/multimon to chosen displays (e.g. 0,1). Click Detect to query FreeRDP." },
      { key: "windowSize", label: "Size / resolution", type: "sizepreset",
        hint: "Asks the server for this size. If it keeps its own resolution instead, RDPDesk sizes the window to match and scales the desktop into it." },
      { key: "width", label: "Width and height", type: "wh",
        hint: "Requested from the server. Leave empty to keep the remote resolution." },
      { key: "dynamicResolution", label: "Resize the desktop with the window", type: "check",
        hint: "The server follows the window size. Automatically disabled while scaling is on." },
      { key: "smartSizing", label: "Scale the desktop to the window", type: "check",
        hint: "For servers that hold a fixed resolution, like GNOME mirroring a monitor. Cannot be combined with dynamic resolution." },
      { key: "hideFromTaskbar", label: "Keep out of the taskbar", type: "check",
        hint: "The session window stays off the taskbar; raise it by clicking it under Sessions instead. Ignored for fullscreen sessions." },
      { key: "floatbar", label: "Show the session toolbar", type: "check",
        hint: "A hover tab at the top of the session window: pin, minimise, fullscreen, disconnect." },
      { key: "scale", label: "Desktop scale", type: "select",
        options: [
          ["0", "Default"], ["100", "100 %"], ["125", "125 %"], ["140", "140 %"],
          ["150", "150 %"], ["175", "175 %"], ["180", "180 %"], ["200", "200 %"],
          ["250", "250 %"], ["300", "300 %"],
        ],
        hint: "100/140/180% emit /scale; other percentages use FreeRDP 3 /scale-desktop for HiDPI Windows hosts." },
      { key: "bpp", label: "Color depth", type: "select",
        options: [["0", "Default"], ["32", "32 bpp"], ["24", "24 bpp"], ["16", "16 bpp"], ["15", "15 bpp"], ["8", "8 bpp"]] },
      { key: "grabKeyboard", label: "Capture system shortcuts (Alt+Tab, Super)", type: "check",
        hint: "When off, local desktop shortcuts stay on your host instead of being sent to the remote machine." },
      { key: "deferAlt", label: "Defer Alt key until another key is pressed", type: "check",
        hint: "Helps avoid accidentally triggering remote menus when Alt-tabbing." },
      { key: "preventSessionLock", label: "Prevent remote idle lock", type: "select",
        options: [["0", "Off"], ["60", "Every 1 min"], ["180", "Every 3 min"], ["300", "Every 5 min"]],
        hint: "Periodically nudges input so the remote desktop doesn't lock while open." },
    ],
  },
  {
    id: "devices", label: "Audio & Devices",
    fields: [
      { key: "audioMode", label: "Audio output", type: "select",
        options: [["redirect", "Play on this computer"], ["server", "Leave on remote computer"], ["none", "Mute / do not play"]],
        hint: "Controls FreeRDP /audio-mode (0 = local, 1 = remote speakers, 2 = muted)." },
      { key: "microphone", label: "Redirect microphone", type: "check" },
      { key: "clipboard", label: "Share clipboard", type: "check" },
      { key: "printers", label: "Redirect printers", type: "check" },
      { key: "smartcard", label: "Redirect smartcards", type: "check" },
      { key: "sshAgent", label: "Forward SSH agent", type: "check",
        hint: "Enables FreeRDP's +ssh-agent channel for remote SSH authentication." },
      { key: "homeDrive", label: "Share my home folder", type: "check" },
      { key: "hotplugDrives", label: "Auto-share mounted removable drives", type: "check",
        hint: "Forwards USB sticks and newly mounted drives (/drive:hotplug,*)." },
      { key: "drives", label: "Shared folders", type: "drives" },
    ],
  },
  {
    id: "performance", label: "Performance",
    fields: [
      { key: "networkType", label: "Connection type", type: "select",
        options: [
          ["", "Not set"], ["auto", "Auto detect"], ["modem", "Modem"],
          ["broadband-low", "Broadband (low)"], ["broadband", "Broadband"],
          ["broadband-high", "Broadband (high)"], ["wan", "WAN / VPN"], ["lan", "LAN"],
        ] },
      { key: "gfx", label: "Graphics pipeline", type: "select",
        options: [["", "Default"], ["progressive", "Progressive"], ["RFX", "RemoteFX"], ["AVC420", "H.264 AVC420"], ["AVC444", "H.264 AVC444"]] },
      { key: "gdi", label: "GDI renderer", type: "select",
        options: [["", "Default"], ["hw", "Hardware (GPU)"], ["sw", "Software (CPU)"]],
        hint: "Switch to Software if you encounter graphical artifacts under XWayland or older drivers." },
      { key: "video", label: "Video-optimized remoting (+video)", type: "check",
        hint: "Improves smoothness for video playback and animations over RDP." },
      { key: "compression", label: "Compression", type: "check" },
      { key: "fonts", label: "Font smoothing", type: "check" },
      { key: "wallpaper", label: "Show wallpaper", type: "check" },
      { key: "themes", label: "Themes", type: "check" },
      { key: "aero", label: "Desktop composition (Aero)", type: "check" },
      { key: "windowDrag", label: "Full window drag", type: "check" },
      { key: "menuAnims", label: "Menu animations", type: "check" },
    ],
  },
  {
    id: "security", label: "Security",
    fields: [
      { key: "security", label: "Protocol security", type: "select",
        options: [
          ["", "Negotiate (default)"], ["nla", "NLA"], ["tls", "TLS"],
          ["rdp", "RDP"], ["ext", "NLA extended"], ["aad", "Azure AD / Entra ID"],
        ] },
      { key: "certPolicy", label: "Certificate policy", type: "select",
        options: [
          ["tofu", "Trust on first use (recommended)"],
          ["deny", "Verify strict CA only"],
          ["ignore", "Ignore (insecure)"],
        ],
        hint: "Non-interactive sessions cannot prompt on stdin — Trust on first use pins new hosts and warns on changes." },
      { key: "certName", label: "Expected certificate hostname", type: "text", ph: "e.g. winbox.corp.local",
        hint: "Optional /cert:name override when connecting by IP address or SSH tunnel." },
      { key: "restrictedAdmin", label: "Restricted Admin mode", type: "check",
        hint: "Connects without sending reusable credentials to the remote host (+restricted-admin)." },
    ],
  },
  {
    id: "gateway", label: "Gateway",
    fields: [
      { key: "gatewayHost", label: "Gateway host", type: "text", ph: "empty = no gateway" },
      { key: "gatewayPort", label: "Gateway port", type: "number", min: 0, max: 65535 },
      { key: "gatewayType", label: "Transport type", type: "select",
        options: [["", "Default"], ["auto", "Auto"], ["http", "HTTP / WebSockets"], ["rpc", "RPC over HTTP"]],
        hint: "Set explicitly if your corporate RD Gateway hangs during negotiation." },
      { key: "gatewayUser", label: "Gateway username", type: "text" },
      { key: "gatewayDomain", label: "Gateway domain", type: "text" },
      { key: "gatewayPassword", label: "Gateway password", type: "password",
        hint: "Stored in the desktop keyring." },
    ],
  },
  {
    id: "advanced", label: "Advanced",
    fields: [
      { key: "wmClass", label: "Window class (WM_CLASS)", type: "text", ph: "e.g. rdpdesk-work",
        hint: "Optional custom WM_CLASS so window manager rules (KWin, i3, Hyprland) can target this profile." },
      { key: "customArgs", label: "Extra xfreerdp arguments", type: "textarea",
        ph: "/kbd:layout:0x409 /timezone:America/New_York",
        hint: "Appended verbatim. Shell-style quoting works. Secrets like /p: are automatically redacted in previews and logs." },
    ],
  },
];

const FIELD_SECTIONS = {
  host: ["Endpoint", "Where the remote desktop lives."],
  port: ["Endpoint", "Where the remote desktop lives."],
  username: ["Sign-in", "Credentials used for the remote session."],
  domain: ["Sign-in", "Credentials used for the remote session."],
  password: ["Sign-in", "Credentials used for the remote session."],
  group: ["Profile details", "Organize and label this connection."],
  envTag: ["Profile details", "Organize and label this connection."],
  adminConsole: ["Profile details", "Organize and label this connection."],
  autoReconnect: ["Reliability", "Keep the session alive across network blips."],
  autoReconnectRetries: ["Reliability", "Keep the session alive across network blips."],
  timeoutMs: ["Reliability", "Keep the session alive across network blips."],
  remoteApp: ["RemoteApp", "Launch a single remote program instead of a full desktop."],
  remoteAppArgs: ["RemoteApp", "Launch a single remote program instead of a full desktop."],
  fullscreen: ["Session window", "How the remote desktop opens."],
  workarea: ["Session window", "How the remote desktop opens."],
  decorations: ["Session window", "How the remote desktop opens."],
  multimon: ["Monitors", "Control multi-display layout."],
  span: ["Monitors", "Control multi-display layout."],
  monitors: ["Monitors", "Control multi-display layout."],
  windowSize: ["Geometry", "Choose the remote desktop size."],
  width: ["Geometry", "Choose the remote desktop size."],
  height: ["Geometry", "Choose the remote desktop size."],
  dynamicResolution: ["Window behavior", "How the session responds when resized."],
  smartSizing: ["Window behavior", "How the session responds when resized."],
  hideFromTaskbar: ["Window behavior", "How the session responds when resized."],
  floatbar: ["Window behavior", "How the session responds when resized."],
  scale: ["Rendering", "HiDPI scaling and color depth."],
  bpp: ["Rendering", "HiDPI scaling and color depth."],
  grabKeyboard: ["Input & idle", "Keyboard focus and idle lock behavior."],
  deferAlt: ["Input & idle", "Keyboard focus and idle lock behavior."],
  preventSessionLock: ["Input & idle", "Keyboard focus and idle lock behavior."],
  audioMode: ["Audio", "Sound routing and microphone capture."],
  microphone: ["Audio", "Sound routing and microphone capture."],
  clipboard: ["Forwarding", "Clipboard, devices, and SSH forwarding."],
  printers: ["Forwarding", "Clipboard, devices, and SSH forwarding."],
  smartcard: ["Forwarding", "Clipboard, devices, and SSH forwarding."],
  sshAgent: ["Forwarding", "Clipboard, devices, and SSH forwarding."],
  homeDrive: ["Drives & folders", "Share local storage with the remote machine."],
  hotplugDrives: ["Drives & folders", "Share local storage with the remote machine."],
  drives: ["Drives & folders", "Share local storage with the remote machine."],
  networkType: ["Network & pipeline", "Tune transport and rendering for the link."],
  gfx: ["Network & pipeline", "Tune transport and rendering for the link."],
  gdi: ["Network & pipeline", "Tune transport and rendering for the link."],
  video: ["Network & pipeline", "Tune transport and rendering for the link."],
  compression: ["Network & pipeline", "Tune transport and rendering for the link."],
  fonts: ["Experience", "Balance visual fidelity and responsiveness."],
  wallpaper: ["Experience", "Balance visual fidelity and responsiveness."],
  themes: ["Experience", "Balance visual fidelity and responsiveness."],
  aero: ["Experience", "Balance visual fidelity and responsiveness."],
  windowDrag: ["Experience", "Balance visual fidelity and responsiveness."],
  menuAnims: ["Experience", "Balance visual fidelity and responsiveness."],
  security: ["Trust & transport", "Choose how the session is authenticated and verified."],
  certPolicy: ["Trust & transport", "Choose how the session is authenticated and verified."],
  certName: ["Trust & transport", "Choose how the session is authenticated and verified."],
  restrictedAdmin: ["Trust & transport", "Choose how the session is authenticated and verified."],
  gatewayHost: ["Gateway endpoint", "Route the session through an RD Gateway."],
  gatewayPort: ["Gateway endpoint", "Route the session through an RD Gateway."],
  gatewayType: ["Gateway endpoint", "Route the session through an RD Gateway."],
  gatewayUser: ["Gateway sign-in", "Credentials for the gateway."],
  gatewayDomain: ["Gateway sign-in", "Credentials for the gateway."],
  gatewayPassword: ["Gateway sign-in", "Credentials for the gateway."],
  wmClass: ["Advanced options", "Window manager rules and expert FreeRDP arguments."],
  customArgs: ["Advanced options", "Window manager rules and expert FreeRDP arguments."],
};

const PERF_PRESETS = [
  {
    id: "lan",
    label: "LAN · Crisp",
    desc: "AVC444, video, fonts, themes & wallpaper",
    apply: {
      networkType: "lan", gfx: "AVC444", video: true, compression: true,
      fonts: true, wallpaper: true, themes: true, aero: true, windowDrag: true, menuAnims: true,
    },
  },
  {
    id: "vpn",
    label: "VPN · Balanced",
    desc: "Auto link, AVC420, smooth fonts, clean chrome",
    apply: {
      networkType: "wan", gfx: "AVC420", video: false, compression: true,
      fonts: true, wallpaper: false, themes: true, aero: false, windowDrag: false, menuAnims: false,
    },
  },
  {
    id: "low",
    label: "Low bandwidth",
    desc: "Broadband-low, progressive, minimal effects",
    apply: {
      networkType: "broadband-low", gfx: "progressive", video: false, compression: true,
      fonts: true, wallpaper: false, themes: false, aero: false, windowDrag: false, menuAnims: false,
    },
  },
];

const ENV_LABELS = {
  prod: "PROD",
  staging: "STAGE",
  dev: "DEV",
  lab: "LAB",
  personal: "HOME",
};

/* ---------------- state ---------------- */
let defaultProfile = null;
let profiles = [];
let current = null;
let savedSnapshot = "";
let secretState = {
  password: { mode: "keep", value: "" },
  gatewayPassword: { mode: "keep", value: "" },
};
let activeTab = "connection";
let sidebarFilter = "all"; // "all" | "pinned" | "live"
let running = [];
let adHocProfiles = new Map(); // sessionId -> ad-hoc Profile snapshot (for "Save as profile")
let logLines = [];
let sessionLogLines = [];
let sessionLogs = [];
let logMode = "app"; // "app" | "sessions"
let activeSessionLog = "";
let logTailTimer = null;
let logOpen = false;
let commandIndex = 0;
let appSettings = { minimizeToTray: false, freerdpPath: "", theme: "system" };
let diagInfo = null;
let detectedMonitors = null;
let probeState = { status: "idle", label: "Check", title: "Check TCP reachability" };
let collapsedGroups = new Set();

try {
  collapsedGroups = new Set(JSON.parse(localStorage.getItem("rdpdesk-collapsed-groups") || "[]"));
} catch {
  collapsedGroups = new Set();
}

function saveCollapsedGroups() {
  localStorage.setItem("rdpdesk-collapsed-groups", JSON.stringify([...collapsedGroups]));
}

const $ = (id) => document.getElementById(id);

const isMac = () =>
  diagInfo?.platform === "macos" || /mac/i.test(navigator.platform || navigator.userAgent);

function applyMacShortcutLabels() {
  if (!isMac()) return;
  const cmdBtnKbd = $("btn-command")?.querySelector("kbd");
  if (cmdBtnKbd) cmdBtnKbd.textContent = "⌘ K";
  for (const el of document.querySelectorAll("#shortcuts-dialog kbd, #placeholder .welcome-stats strong")) {
    el.textContent = el.textContent
      .replace("Ctrl Alt Enter", "⌘ ⌥ Return")
      .replace(/\bCtrl\b/g, "⌘");
  }
  $("btn-new").title = "New connection (⌘N)";
  $("btn-command").title = "Open command palette (⌘K)";
  $("btn-save").title = "Save (⌘S)";
}

function resetSecretState() {
  secretState = {
    password: { mode: "keep", value: "" },
    gatewayPassword: { mode: "keep", value: "" },
  };
}

function canonicalProfile(p) {
  if (!p) return "";
  const copy = structuredClone(p);
  delete copy.hasPassword;
  delete copy.hasGatewayPassword;
  copy.password = "";
  copy.gatewayPassword = "";
  return JSON.stringify(copy);
}

function isDirty() {
  if (!current) return false;
  if (!current.id) return true;
  if (secretState.password.mode !== "keep" || secretState.gatewayPassword.mode !== "keep") {
    return true;
  }
  return canonicalProfile(current) !== savedSnapshot;
}

function updateDirtyUI() {
  const dirty = isDirty();
  const saveBtn = $("btn-save");
  const dot = $("save-dot");
  if (dot) dot.hidden = !dirty;
  if (saveBtn) {
    saveBtn.classList.toggle("dirty", dirty);
    saveBtn.disabled = !current || (!dirty && !!current.id);
  }
  const delBtn = $("btn-delete");
  if (delBtn) delBtn.disabled = !current || !current.id;
  const pinBtn = $("btn-pin");
  if (pinBtn && current) {
    pinBtn.classList.toggle("pinned", !!current.pinned);
    pinBtn.setAttribute("aria-pressed", String(!!current.pinned));
    pinBtn.title = current.pinned ? "Unpin from top" : "Pin to top";
  }
}

function confirmDiscardIfDirty(nextAction) {
  if (!current || !isDirty()) {
    nextAction();
    return;
  }
  const dlg = $("unsaved-dialog");
  const label = current.name?.trim() || "this connection";
  $("unsaved-msg").textContent = `"${label}" has unsaved changes. Save them before switching?`;
  dlg.onclose = async () => {
    const choice = dlg.returnValue;
    if (choice === "save") {
      const id = await saveCurrent();
      if (id) nextAction();
    } else if (choice === "discard") {
      nextAction();
    }
  };
  dlg.showModal();
}

function resolveTheme(mode) {
  if (mode === "light" || mode === "dark") return mode;
  return window.matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark";
}

function applyTheme(mode) {
  const effective = resolveTheme(mode);
  if (effective === "light") document.body.dataset.theme = "light";
  else delete document.body.dataset.theme;
  localStorage.setItem("rdpdesk-theme", effective);
  const light = effective === "light";
  $("btn-theme").title = light ? "Use dark theme" : "Use light theme";
  $("btn-theme").setAttribute("aria-label", light ? "Use dark theme" : "Use light theme");
}

async function toggleTheme() {
  const next = document.body.dataset.theme === "light" ? "dark" : "light";
  applyTheme(next);
  appSettings.theme = next;
  try {
    await invoke("update_settings", { settings: appSettings });
  } catch { /* non-fatal */ }
}

function focusSearch() {
  closeCommandPalette();
  $("search").focus();
  $("search").select();
}

const MONO_KEYS = new Set([
  "host", "port", "username", "domain", "width", "height", "monitors",
  "autoReconnectRetries", "timeoutMs", "remoteApp", "remoteAppArgs",
  "certName", "gatewayHost", "gatewayPort", "gatewayUser", "gatewayDomain",
  "wmClass", "customArgs",
]);

const SVG_NS = "http://www.w3.org/2000/svg";
function icon(id, cls = "ic") {
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("class", cls);
  const use = document.createElementNS(SVG_NS, "use");
  use.setAttribute("href", "#" + id);
  svg.appendChild(use);
  return svg;
}

function wirePasswordToggle(input, btn) {
  btn.onclick = () => {
    const showing = input.type === "text";
    input.type = showing ? "password" : "text";
    btn.title = showing ? "Show password" : "Hide password";
    btn.setAttribute("aria-label", showing ? "Show password" : "Hide password");
    btn.innerHTML = "";
    btn.appendChild(icon(showing ? "i-eye" : "i-eye-off"));
    input.focus();
  };
}

function fmtUptime(startedSecs) {
  const total = Math.max(0, Math.floor(Date.now() / 1000) - startedSecs);
  const pad = (n) => String(n).padStart(2, "0");
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  return h ? `${h}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
}

function fmtRelativeTime(epochSecs) {
  if (!epochSecs) return "";
  const diff = Math.max(0, Math.floor(Date.now() / 1000) - epochSecs);
  if (diff < 60) return "just now";
  if (diff < 3600) return `${Math.floor(diff / 60)}m ago`;
  if (diff < 86400) return `${Math.floor(diff / 3600)}h ago`;
  if (diff < 86400 * 30) return `${Math.floor(diff / 86400)}d ago`;
  return new Date(epochSecs * 1000).toLocaleDateString();
}

const liveSession = (profileId) => running.find((r) => r.profileId === profileId);

function updateUptimes() {
  for (const el of document.querySelectorAll("[data-started]")) {
    el.textContent = fmtUptime(Number(el.dataset.started));
  }
}

function refreshGroupSuggestions() {
  const dl = $("group-suggestions");
  dl.innerHTML = "";
  const seen = new Map();
  for (const p of profiles) {
    const g = (p.group || "").trim();
    if (!g) continue;
    const key = g.toLowerCase();
    if (!seen.has(key)) seen.set(key, g);
  }
  for (const g of [...seen.values()].sort((a, b) => a.localeCompare(b))) {
    const opt = document.createElement("option");
    opt.value = g;
    dl.appendChild(opt);
  }
}

/* ---------------- sidebar resizer ---------------- */
function initSidebarResizer() {
  const sidebar = $("sidebar");
  const handle = $("sidebar-resizer");
  const saved = Number(localStorage.getItem("rdpdesk-sidebar-width"));
  if (saved >= 220 && saved <= 420) {
    sidebar.style.width = `${saved}px`;
    sidebar.style.minWidth = `${saved}px`;
  }
  let dragging = false;
  handle.addEventListener("mousedown", (e) => {
    e.preventDefault();
    dragging = true;
    handle.classList.add("active");
    document.body.classList.add("resizing");
  });
  window.addEventListener("mousemove", (e) => {
    if (!dragging) return;
    const w = Math.max(220, Math.min(420, e.clientX));
    sidebar.style.width = `${w}px`;
    sidebar.style.minWidth = `${w}px`;
  });
  window.addEventListener("mouseup", () => {
    if (!dragging) return;
    dragging = false;
    handle.classList.remove("active");
    document.body.classList.remove("resizing");
    localStorage.setItem("rdpdesk-sidebar-width", String(Math.round(sidebar.getBoundingClientRect().width)));
  });
}

/* ---------------- right-click context menu ---------------- */
function closeContextMenu() {
  const menu = $("ctx-menu");
  menu.hidden = true;
  menu.innerHTML = "";
}

function openContextMenu(e, profile) {
  e.preventDefault();
  e.stopPropagation();
  const menu = $("ctx-menu");
  menu.innerHTML = "";

  const items = [
    { label: "Connect", icon: "i-connect", run: () => launch(profile.id) },
    { label: "Connect as…", icon: "i-user", run: () => openConnectAs(profile) },
    { sep: true },
    { label: profile.pinned ? "Unpin" : "Pin to top", icon: "i-star", run: () => togglePinProfile(profile.id) },
    { label: "Copy xfreerdp command", icon: "i-copy", run: () => copyProfileCommand(profile) },
    { label: "Export .rdp file", icon: "i-download", run: () => exportProfileRdp(profile) },
    { label: "Duplicate", icon: "i-duplicate", run: () => duplicateProfileById(profile.id) },
    { sep: true },
    { label: "Delete", icon: "i-trash", danger: true, run: () => deleteProfileById(profile.id) },
  ];

  for (const it of items) {
    if (it.sep) {
      const hr = document.createElement("div");
      hr.className = "ctx-sep";
      menu.appendChild(hr);
      continue;
    }
    const b = document.createElement("button");
    b.type = "button";
    b.role = "menuitem";
    b.className = "ctx-item" + (it.danger ? " danger" : "");
    b.append(icon(it.icon), Object.assign(document.createElement("span"), { textContent: it.label }));
    b.onclick = () => {
      closeContextMenu();
      it.run();
    };
    menu.appendChild(b);
  }

  menu.hidden = false;
  const rect = menu.getBoundingClientRect();
  const x = Math.min(e.clientX, window.innerWidth - rect.width - 8);
  const y = Math.min(e.clientY, window.innerHeight - rect.height - 8);
  menu.style.left = `${Math.max(8, x)}px`;
  menu.style.top = `${Math.max(8, y)}px`;
}

async function copyProfileCommand(p) {
  try {
    const cmd = await invoke("preview_command", {
      profile: p,
      hasPassword: !!p.hasPassword,
      hasGatewayPassword: !!p.hasGatewayPassword,
    });
    await navigator.clipboard.writeText(cmd);
    toast(`Copied command for ${p.name}`);
  } catch (e) {
    toast(String(e), true);
  }
}

async function togglePinProfile(id) {
  const p = profiles.find((x) => x.id === id);
  if (!p) return;
  const updated = structuredClone(p);
  updated.pinned = !updated.pinned;
  try {
    const res = await invoke("save_profile", {
      profile: updated,
      passwordChange: { mode: "keep" },
      gatewayPasswordChange: { mode: "keep" },
    });
    profiles = res.profiles;
    if (current && current.id === id) {
      current.pinned = updated.pinned;
      if (!isDirty()) savedSnapshot = canonicalProfile(current);
      updateDirtyUI();
    }
    renderList();
  } catch (e) {
    toast(String(e), true);
  }
}

function openConnectAs(p) {
  const dlg = $("connect-as-dialog");
  $("ca-title").textContent = `Connect to ${p.name} as…`;
  $("ca-user").value = p.username || "";
  $("ca-domain").value = p.domain || "";
  const pw = $("ca-password");
  pw.value = "";
  pw.type = "password";
  $("ca-pw-toggle").innerHTML = "";
  $("ca-pw-toggle").appendChild(icon("i-eye"));
  dlg.onclose = async () => {
    if (dlg.returnValue !== "ok") return;
    try {
      await invoke("launch_session_override", {
        id: p.id,
        username: $("ca-user").value.trim() || null,
        domain: $("ca-domain").value.trim() || null,
        password: pw.value || null,
      });
      toast(`Launched ${p.name}`);
    } catch {
      openLog();
    }
  };
  dlg.showModal();
  $("ca-user").focus();
}

/* ---------------- sidebar ---------------- */
function makeConnRow(p) {
  const live = liveSession(p.id);
  const item = document.createElement("div");
  item.className = "conn" +
    (current && current.id === p.id ? " selected" : "") +
    (live ? " live" : "");
  item.tabIndex = 0;
  item.dataset.id = p.id;
  item.title = live ? "Connected — double-click to open another session" : "Double-click to connect · Right-click for options";

  const name = document.createElement("div");
  name.className = "conn-name";
  const nameTxt = document.createElement("span");
  nameTxt.className = "conn-name-text";
  nameTxt.textContent = p.name;
  name.appendChild(nameTxt);
  if (p.envTag && ENV_LABELS[p.envTag]) {
    const tag = document.createElement("span");
    tag.className = `env-dot env-${p.envTag}`;
    tag.title = ENV_LABELS[p.envTag];
    name.appendChild(tag);
  }

  const host = document.createElement("div");
  host.className = "conn-host";
  host.textContent = p.host ? (p.username ? `${p.username}@${p.host}` : p.host) : "no address";
  item.append(name, host);

  const right = document.createElement("div");
  right.className = "conn-right";

  if (live) {
    const up = document.createElement("div");
    up.className = "conn-uptime";
    up.dataset.started = live.startedSecs;
    up.textContent = fmtUptime(live.startedSecs);
    right.appendChild(up);
  }

  const play = document.createElement("button");
  play.type = "button";
  play.className = "conn-play icon-btn";
  play.title = `Connect to ${p.name}`;
  play.setAttribute("aria-label", `Connect to ${p.name}`);
  play.appendChild(icon("i-connect"));
  play.onclick = (e) => {
    e.stopPropagation();
    launch(p.id);
  };
  right.appendChild(play);
  item.appendChild(right);

  item.onclick = () => selectProfile(p.id);
  item.ondblclick = () => launch(p.id);
  item.oncontextmenu = (e) => openContextMenu(e, p);
  item.onkeydown = (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      if (e.shiftKey) launch(p.id);
      else selectProfile(p.id);
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const rows = [...$("profile-list").querySelectorAll(".conn")];
      const idx = rows.indexOf(item);
      if (idx === -1) return;
      const next = rows[(idx + (e.key === "ArrowDown" ? 1 : -1) + rows.length) % rows.length];
      next?.focus();
    }
  };
  return item;
}

function renderList() {
  const list = $("profile-list");
  const q = $("search").value.trim().toLowerCase();
  $("profile-count").textContent = String(profiles.length);
  $("stat-profiles").textContent = String(profiles.length);
  list.innerHTML = "";

  const filtered = profiles.filter((p) => {
    if (sidebarFilter === "pinned" && !p.pinned) return false;
    if (sidebarFilter === "live" && !liveSession(p.id)) return false;
    if (!q) return true;
    return (
      p.name.toLowerCase().includes(q) ||
      p.host.toLowerCase().includes(q) ||
      (p.group || "").toLowerCase().includes(q) ||
      (p.username || "").toLowerCase().includes(q) ||
      (p.envTag || "").toLowerCase().includes(q)
    );
  });

  if (!filtered.length) {
    const empty = document.createElement("div");
    empty.className = "list-empty";
    empty.textContent = q
      ? "Nothing matches that search."
      : sidebarFilter === "pinned"
        ? "No pinned connections yet."
        : sidebarFilter === "live"
          ? "No active sessions."
          : "No connections yet.";
    list.appendChild(empty);
    return;
  }

  const pinned = filtered.filter((p) => p.pinned);
  const rest = filtered.filter((p) => !p.pinned);

  const renderSection = (key, label, items, isPinned = false) => {
    if (!items.length) return;
    const isCollapsed = !q && sidebarFilter === "all" && collapsedGroups.has(key);
    const header = document.createElement("button");
    header.type = "button";
    header.className = "group-label micro" + (isCollapsed ? " collapsed" : "");
    header.setAttribute("aria-expanded", String(!isCollapsed));
    header.appendChild(icon("i-chevron", "ic chevron"));
    if (isPinned) header.appendChild(icon("i-star", "ic pin-ic"));
    const title = document.createElement("span");
    title.textContent = label;
    const cnt = document.createElement("span");
    cnt.className = "group-count";
    cnt.textContent = String(items.length);
    header.append(title, cnt);
    header.onclick = () => {
      if (collapsedGroups.has(key)) collapsedGroups.delete(key);
      else collapsedGroups.add(key);
      saveCollapsedGroups();
      renderList();
    };
    list.appendChild(header);

    if (!isCollapsed) {
      for (const p of items) list.appendChild(makeConnRow(p));
    }
  };

  if (pinned.length) renderSection("__pinned__", "Pinned", pinned, true);

  const groups = [];
  for (const p of rest) {
    const display = (p.group || "").trim() || "Ungrouped";
    const key = display.toLowerCase();
    const last = groups[groups.length - 1];
    if (last && last.key === key) last.items.push(p);
    else groups.push({ key, display, items: [p] });
  }
  for (const g of groups) {
    renderSection(`g:${g.key}`, g.display, g.items, false);
  }
}

function renderRunning() {
  const box = $("running-list");
  const count = $("session-count");
  box.innerHTML = "";
  count.textContent = String(running.length);
  $("stat-running").textContent = String(running.length);
  count.classList.toggle("on", running.length > 0);
  document.querySelector(".brand-mark").classList.toggle("live", running.length > 0);

  // Clean up ad-hoc snapshots for sessions that ended
  const liveIds = new Set(running.map((r) => r.sessionId));
  for (const sid of adHocProfiles.keys()) {
    if (!liveIds.has(sid)) adHocProfiles.delete(sid);
  }

  if (!running.length) {
    const empty = document.createElement("div");
    empty.className = "sessions-empty";
    empty.textContent = "Nothing connected";
    box.appendChild(empty);
    return;
  }
  for (const r of running) {
    const row = document.createElement("div");
    row.className = "session";

    const name = document.createElement("button");
    name.type = "button";
    name.className = "session-name";
    name.textContent = r.profileName;
    name.title = r.hasWindow ? "Bring this session to the front" : "Waiting for the session window";
    name.disabled = !r.hasWindow;
    name.onclick = () => invoke("focus_session", { sessionId: r.sessionId })
      .catch((e) => toast(String(e), true));

    const time = document.createElement("span");
    time.className = "session-time";
    time.dataset.started = r.startedSecs;
    time.textContent = fmtUptime(r.startedSecs);

    const logBtn = document.createElement("button");
    logBtn.type = "button";
    logBtn.className = "icon-btn session-log-btn";
    logBtn.title = "View live xfreerdp log";
    logBtn.setAttribute("aria-label", `View log for ${r.profileName}`);
    logBtn.appendChild(icon("i-log"));
    logBtn.onclick = () => openSessionLog(r.logName);

    const kill = document.createElement("button");
    kill.className = "icon-btn danger";
    kill.title = "Disconnect";
    kill.setAttribute("aria-label", `Disconnect ${r.profileName}`);
    kill.appendChild(icon("i-power"));
    kill.onclick = async () => {
      try {
        await invoke("kill_session", { sessionId: r.sessionId });
      } catch (e) {
        toast(String(e), true);
      }
    };

    row.append(name, time);
    if (!r.profileId && adHocProfiles.has(r.sessionId)) {
      const saveBtn = document.createElement("button");
      saveBtn.type = "button";
      saveBtn.className = "icon-btn session-log-btn";
      saveBtn.title = "Save Quick Connect as profile";
      saveBtn.setAttribute("aria-label", `Save ${r.profileName} as profile`);
      saveBtn.appendChild(icon("i-save"));
      saveBtn.onclick = () => promoteAdHocSession(r.sessionId);
      row.appendChild(saveBtn);
    }
    row.append(logBtn, kill);
    box.appendChild(row);
  }
}

/* ---------------- Home View ---------------- */
function showHome() {
  confirmDiscardIfDirty(() => {
    current = null;
    savedSnapshot = "";
    resetSecretState();
    logOpen = false;
    stopLogTail();
    $("logview").hidden = true;
    $("editor").hidden = true;
    $("placeholder").hidden = false;
    $("workspace-heading").textContent = "Connections";
    renderList();
  });
}

function promoteAdHocSession(sessionId) {
  const snap = adHocProfiles.get(sessionId);
  if (!snap) return;
  confirmDiscardIfDirty(() => {
    current = { ...structuredClone(snap), id: "", hasPassword: false, hasGatewayPassword: false };
    resetSecretState();
    if (snap.password) {
      secretState.password = { mode: "set", value: snap.password };
      current.password = "";
    }
    savedSnapshot = "";
    activeTab = "connection";
    showEditor();
    toast("Review and save to keep this Quick Connect profile");
  });
}

/* ---------------- TCP reachability probe ---------------- */
function resetProbeUI() {
  probeState = { status: "idle", label: "Check", title: "Check TCP reachability" };
  renderProbeUI();
}

function renderProbeUI() {
  const btn = $("btn-probe");
  const lbl = $("probe-label");
  if (!btn || !lbl) return;
  btn.className = `probe-pill ${probeState.status}`;
  btn.title = probeState.title;
  btn.disabled = !current?.host?.trim() || probeState.status === "checking";
  lbl.textContent = probeState.label;
}

async function runProbe() {
  if (!current || !current.host?.trim()) return;
  const host = current.host.trim();
  const port = Number(current.port || 3389);
  probeState = { status: "checking", label: "Checking…", title: `Probing ${host}:${port}` };
  renderProbeUI();
  try {
    const res = await invoke("probe_host", { host, port });
    if (current?.host?.trim() !== host) return;
    if (res.reachable) {
      probeState = {
        status: "ok",
        label: `${res.latencyMs} ms`,
        title: `Reachable (${res.resolvedIp || host}:${port})`,
      };
    } else {
      probeState = {
        status: "fail",
        label: "Unreachable",
        title: res.error || "Connection timed out",
      };
    }
  } catch (e) {
    probeState = { status: "fail", label: "Error", title: String(e) };
  }
  renderProbeUI();
}

/* ---------------- editor header & tab badges ---------------- */
function updateHead() {
  if (!current) return;
  const p = profiles.find((x) => x.id === current.id);
  const target = [
    current.username ? `${current.username}@` : "",
    current.host || "no address",
    current.port && current.port !== 3389 ? `:${current.port}` : "",
  ].join("");
  $("meta-target").textContent = target;
  $("workspace-heading").textContent = current.name?.trim() || "New connection";

  const envEl = $("meta-env");
  if (current.envTag && ENV_LABELS[current.envTag]) {
    envEl.textContent = ENV_LABELS[current.envTag];
    envEl.className = `env-badge env-${current.envTag}`;
    envEl.hidden = false;
  } else {
    envEl.hidden = true;
  }

  const lastEl = $("meta-last");
  const lastTs = current.lastConnected || p?.lastConnected;
  if (lastTs) {
    lastEl.textContent = `Last connected ${fmtRelativeTime(lastTs)}`;
    lastEl.title = new Date(lastTs * 1000).toLocaleString();
    lastEl.hidden = false;
  } else {
    lastEl.hidden = true;
  }

  const live = p ? liveSession(p.id) : null;
  const chip = $("live-chip");
  chip.hidden = !live;
  if (live) {
    const up = $("live-uptime");
    up.dataset.started = live.startedSecs;
    up.textContent = fmtUptime(live.startedSecs);
  }
  renderProbeUI();
  updateDirtyUI();
}

function tabBadge(tabId) {
  if (!current) return null;
  if (tabId === "display") {
    if (current.fullscreen) return current.multimon ? "FS·All" : "FS";
    if (current.workarea) return "Work";
    if (current.smartSizing) return "Scaled";
    return null;
  }
  if (tabId === "devices") {
    const folders = (current.drives || []).filter((d) => d.path).length + (current.homeDrive ? 1 : 0) + (current.hotplugDrives ? 1 : 0);
    if (folders > 0) return `${folders} dir`;
    if (current.sshAgent || current.smartcard || current.printers || current.microphone) return "On";
    return null;
  }
  if (tabId === "performance") {
    if (current.gfx) return current.gfx;
    if (current.video) return "Video";
    return null;
  }
  if (tabId === "security") {
    if (current.certPolicy === "ignore") return { text: "Ignore", warn: true };
    if (current.security) return current.security.toUpperCase();
    if (current.restrictedAdmin || current.certName) return "Custom";
    return null;
  }
  if (tabId === "gateway") {
    return current.gatewayHost?.trim() ? "On" : null;
  }
  if (tabId === "advanced") {
    return current.customArgs?.trim() || current.wmClass?.trim() ? "Custom" : null;
  }
  return null;
}

/* ---------------- editor ---------------- */
function selectProfile(id) {
  if (current && current.id === id && !logOpen) return;
  const p = profiles.find((x) => x.id === id);
  if (!p) return;
  confirmDiscardIfDirty(() => {
    current = structuredClone(p);
    resetSecretState();
    savedSnapshot = canonicalProfile(current);
    resetProbeUI();
    showEditor();
  });
}

function newProfile() {
  confirmDiscardIfDirty(() => {
    current = structuredClone(defaultProfile);
    current.name = "New profile";
    current.hasPassword = false;
    current.hasGatewayPassword = false;
    resetSecretState();
    savedSnapshot = "";
    activeTab = "connection";
    resetProbeUI();
    showEditor();
    $("f-name").focus();
    $("f-name").select();
  });
}

function showEditor() {
  logOpen = false;
  stopLogTail();
  $("logview").hidden = true;
  $("placeholder").hidden = true;
  $("editor").hidden = false;
  $("f-name").value = current.name;
  renderTabs();
  renderForm(false);
  renderList();
  updateHead();
  updatePreview();
}

function renderTabs() {
  const nav = $("tabs");
  nav.innerHTML = "";
  for (const t of TABS) {
    const b = document.createElement("button");
    b.className = "tab" + (t.id === activeTab ? " active" : "");
    b.type = "button";
    b.role = "tab";
    b.setAttribute("aria-selected", String(t.id === activeTab));
    b.append(document.createTextNode(t.label));
    const badge = tabBadge(t.id);
    if (badge) {
      const span = document.createElement("span");
      const info = typeof badge === "string" ? { text: badge, warn: false } : badge;
      span.className = "tab-badge" + (info.warn ? " warn" : "");
      span.textContent = info.text;
      b.appendChild(span);
    }
    b.onclick = () => { activeTab = t.id; renderTabs(); renderForm(false); };
    nav.appendChild(b);
  }
}

function isFieldDisabled(key) {
  if (!current) return false;
  if (current.fullscreen && ["workarea", "decorations", "windowSize", "width", "hideFromTaskbar"].includes(key)) {
    return true;
  }
  if (!current.fullscreen && current.workarea && ["windowSize", "width"].includes(key)) {
    return true;
  }
  if (current.smartSizing && key === "dynamicResolution") {
    return true;
  }
  if (!current.autoReconnect && key === "autoReconnectRetries") {
    return true;
  }
  if (!current.remoteApp?.trim() && key === "remoteAppArgs") {
    return true;
  }
  return false;
}

function buildDisplayPreview() {
  const card = document.createElement("div");
  card.className = "display-preview";

  const frame = document.createElement("div");
  frame.className = "dp-monitor" +
    (current.fullscreen ? " fs" : current.workarea ? " work" : "") +
    (current.multimon || current.span ? " multi" : "");

  const modeLabel = current.fullscreen
    ? (current.multimon ? "Fullscreen · All monitors" : current.span ? "Fullscreen · Span" : "Fullscreen")
    : current.workarea
      ? "Available work area"
      : (current.width > 0 && current.height > 0 ? `${current.width} × ${current.height}` : "Remote resolution");

  const behaviorLabel = current.smartSizing
    ? "Smart scaling"
    : current.dynamicResolution
      ? "Dynamic resize"
      : "Fixed desktop";

  const extras = [];
  if (current.scale > 0) extras.push(`${current.scale}% scale`);
  if (current.monitors?.trim()) extras.push(`Monitors ${current.monitors.trim()}`);
  if (!current.grabKeyboard) extras.push("Local shortcuts kept");
  if (current.floatbar) extras.push("Toolbar");
  if (current.hideFromTaskbar && !current.fullscreen) extras.push("Hidden from taskbar");

  frame.innerHTML = `<div class="dp-screen"><span>${modeLabel}</span></div><div class="dp-stand"></div>`;

  const info = document.createElement("div");
  info.className = "dp-info";
  info.innerHTML = `
    <span class="micro">Session geometry</span>
    <strong>${modeLabel}</strong>
    <p>${behaviorLabel}${extras.length ? " · " + extras.join(" · ") : ""}</p>
  `;

  card.append(frame, info);
  return card;
}

function buildPerfPresetsBar() {
  const bar = document.createElement("div");
  bar.className = "preset-bar";
  const label = document.createElement("span");
  label.className = "micro";
  label.textContent = "Quick presets";
  const btns = document.createElement("div");
  btns.className = "preset-btns";
  for (const preset of PERF_PRESETS) {
    const b = document.createElement("button");
    b.type = "button";
    b.className = "preset-btn";
    b.title = preset.desc;
    b.innerHTML = `<strong>${preset.label}</strong><small>${preset.desc}</small>`;
    b.onclick = () => {
      Object.assign(current, preset.apply);
      renderForm(true);
      renderTabs();
      updateDirtyUI();
      updatePreview();
      toast(`Applied ${preset.label} preset`);
    };
    btns.appendChild(b);
  }
  bar.append(label, btns);
  return bar;
}

function renderForm(preserveScroll = false) {
  const tab = TABS.find((t) => t.id === activeTab);
  const form = $("form");
  const prevScroll = preserveScroll ? form.scrollTop : 0;
  form.innerHTML = "";

  if (activeTab === "display") {
    if (diagInfo?.sessionType === "wayland") {
      const note = document.createElement("div");
      note.className = "inline-note";
      note.textContent = "Wayland session detected: X11 window resizing and taskbar hiding depend on XWayland and may be limited by your compositor.";
      form.appendChild(note);
    }
    form.appendChild(buildDisplayPreview());
  }

  if (activeTab === "performance") {
    form.appendChild(buildPerfPresetsBar());
  }

  const list = document.createElement("div");
  list.className = "settings";
  let activeSection = null;
  for (const f of tab.fields) {
    if (isMac() && ["hideFromTaskbar", "floatbar", "wmClass"].includes(f.key)) {
      continue;
    }
    const [title, description] = FIELD_SECTIONS[f.key] || [tab.label, "Connection settings."];
    if (!activeSection || activeSection.dataset.section !== title) {
      activeSection = document.createElement("section");
      activeSection.className = "settings-section";
      activeSection.dataset.section = title;
      const head = document.createElement("header");
      head.className = "settings-section-head";
      const h = document.createElement("h3");
      h.textContent = title;
      const p = document.createElement("p");
      p.textContent = description;
      head.append(h, p);
      activeSection.appendChild(head);
      list.appendChild(activeSection);
    }
    activeSection.appendChild(buildRow(f));
  }
  form.appendChild(list);
  form.scrollTop = prevScroll;
}

function buildRow(f) {
  const stacked = f.type === "textarea" || f.type === "drives" || f.type === "monitors";
  const disabled = isFieldDisabled(f.key);
  const row = document.createElement("div");
  row.className = "row" +
    (stacked ? " stack" : "") +
    (f.type === "number" ? " narrow" : "") +
    (disabled ? " disabled" : "");

  const text = document.createElement("div");
  text.className = "row-text";
  const label = document.createElement("label");
  label.htmlFor = "fld-" + f.key;
  label.textContent = f.label;
  text.appendChild(label);
  if (f.hint) {
    const hint = document.createElement("p");
    hint.className = "hint";
    hint.textContent =
      f.key === "customArgs" && isMac()
        ? f.hint.replace("xfreerdp", "sdl-freerdp3")
        : f.hint;
    text.appendChild(hint);
  }

  const control = document.createElement("div");
  control.className = "row-control";
  control.appendChild(buildControl(f, disabled));

  row.append(text, control);
  return row;
}

function buildMonitorsControl(id) {
  const wrap = document.createElement("div");
  wrap.className = "monitors-wrap";

  const top = document.createElement("div");
  top.className = "monitors-row";
  const input = document.createElement("input");
  input.type = "text";
  input.id = id;
  input.className = "mono";
  input.placeholder = "e.g. 0,1 (blank = default)";
  input.value = current.monitors || "";
  input.oninput = () => {
    current.monitors = input.value;
    renderMonitorChips();
    updateDirtyUI();
    updatePreview();
  };

  const detect = document.createElement("button");
  detect.type = "button";
  detect.className = "btn small";
  detect.append(icon("i-monitor"), Object.assign(document.createElement("span"), { textContent: "Detect" }));
  detect.onclick = async () => {
    detect.disabled = true;
    try {
      detectedMonitors = await invoke("list_monitors");
      if (!detectedMonitors.length) {
        toast("FreeRDP reported no monitors (are you on X11/XWayland?)", true);
      }
      renderMonitorChips();
    } catch (e) {
      toast(String(e), true);
    } finally {
      detect.disabled = false;
    }
  };
  top.append(input, detect);
  wrap.appendChild(top);

  const chips = document.createElement("div");
  chips.className = "monitor-chips";
  wrap.appendChild(chips);

  function selectedSet() {
    return new Set(
      (current.monitors || "")
        .split(",")
        .map((s) => s.trim())
        .filter(Boolean)
    );
  }

  function renderMonitorChips() {
    chips.innerHTML = "";
    if (!detectedMonitors || !detectedMonitors.length) return;
    const sel = selectedSet();
    for (const m of detectedMonitors) {
      const chip = document.createElement("button");
      chip.type = "button";
      chip.className = "mon-chip" + (sel.has(m.id) ? " active" : "");
      chip.textContent = m.label;
      chip.onclick = () => {
        const next = selectedSet();
        if (next.has(m.id)) next.delete(m.id);
        else next.add(m.id);
        current.monitors = [...next].sort((a, b) => Number(a) - Number(b)).join(",");
        input.value = current.monitors;
        renderMonitorChips();
        updateDirtyUI();
        updatePreview();
      };
      chips.appendChild(chip);
    }
  }

  renderMonitorChips();
  return wrap;
}

function buildPasswordControl(f, id) {
  const isGw = f.key === "gatewayPassword";
  const hasSaved = isGw ? !!current.hasGatewayPassword : !!current.hasPassword;
  const st = isGw ? secretState.gatewayPassword : secretState.password;

  const col = document.createElement("div");
  col.className = "pw-field";

  const wrap = document.createElement("div");
  wrap.className = "pw-wrap";

  const input = document.createElement("input");
  input.type = "password";
  input.id = id;
  input.autocomplete = "new-password";
  input.value = st.mode === "set" ? st.value : "";
  input.placeholder =
    st.mode === "clear"
      ? "Saved password will be removed on save"
      : hasSaved
        ? "Saved in keyring — type to replace"
        : "Leave empty to prompt at connect";
  input.oninput = () => {
    const v = input.value;
    if (v.length > 0) {
      st.mode = "set";
      st.value = v;
    } else {
      st.mode = "keep";
      st.value = "";
    }
    updateSecretStatus();
    updateDirtyUI();
    updatePreview();
  };

  const eye = document.createElement("button");
  eye.type = "button";
  eye.className = "icon-btn pw-eye";
  eye.title = "Show password";
  eye.setAttribute("aria-label", "Show password");
  eye.appendChild(icon("i-eye"));
  wirePasswordToggle(input, eye);

  wrap.append(input, eye);
  col.appendChild(wrap);

  const meta = document.createElement("div");
  meta.className = "pw-meta";
  col.appendChild(meta);

  function updateSecretStatus() {
    meta.innerHTML = "";
    if (st.mode === "clear") {
      const pill = document.createElement("span");
      pill.className = "pw-pill warn";
      pill.textContent = "Will clear on save";
      const undo = document.createElement("button");
      undo.type = "button";
      undo.className = "link-btn";
      undo.textContent = "Undo";
      undo.onclick = () => {
        st.mode = "keep";
        st.value = "";
        input.placeholder = "Saved in keyring — type to replace";
        updateSecretStatus();
        updateDirtyUI();
        updatePreview();
      };
      meta.append(pill, undo);
    } else if (st.mode === "set") {
      const pill = document.createElement("span");
      pill.className = "pw-pill";
      pill.textContent = hasSaved ? "Replacing saved password" : "Will save to keyring";
      meta.appendChild(pill);
    } else if (hasSaved) {
      const pill = document.createElement("span");
      pill.className = "pw-pill saved";
      pill.textContent = "Saved in keyring";
      const clr = document.createElement("button");
      clr.type = "button";
      clr.className = "link-btn danger";
      clr.textContent = "Clear";
      clr.onclick = () => {
        st.mode = "clear";
        st.value = "";
        input.value = "";
        input.placeholder = "Saved password will be removed on save";
        updateSecretStatus();
        updateDirtyUI();
        updatePreview();
      };
      meta.append(pill, clr);
    }
  }

  updateSecretStatus();
  return col;
}

function buildControl(f, disabled) {
  const id = "fld-" + f.key;

  if (f.type === "password") return buildPasswordControl(f, id);
  if (f.type === "monitors") return buildMonitorsControl(id);

  if (f.type === "check") {
    const input = document.createElement("input");
    input.type = "checkbox";
    input.className = "switch";
    input.id = id;
    input.disabled = disabled;
    input.checked = f.key === "dynamicResolution" && current.smartSizing ? false : !!current[f.key];
    input.onchange = () => {
      current[f.key] = input.checked;
      if (f.key === "smartSizing" && input.checked) current.dynamicResolution = false;
      if (f.key === "fullscreen" && input.checked) current.workarea = false;
      if (f.key === "workarea" && input.checked) current.fullscreen = false;
      const needsRerender = [
        "fullscreen", "workarea", "smartSizing", "dynamicResolution",
        "multimon", "span", "floatbar", "hideFromTaskbar", "grabKeyboard",
        "autoReconnect",
      ].includes(f.key);
      if (needsRerender) renderForm(true);
      renderTabs();
      updateDirtyUI();
      updatePreview();
    };
    return input;
  }

  if (f.type === "select") {
    const sel = document.createElement("select");
    sel.id = id;
    sel.disabled = disabled;
    for (const [val, text] of f.options) {
      const o = document.createElement("option");
      o.value = val;
      o.textContent = text;
      sel.appendChild(o);
    }
    sel.value = String(current[f.key] ?? "");
    sel.onchange = () => {
      const isNum = typeof defaultProfile[f.key] === "number";
      current[f.key] = isNum ? Number(sel.value) : sel.value;
      if (f.key === "audioMode") current.sound = sel.value === "redirect";
      if (f.key === "envTag") updateHead();
      if (f.key === "scale") renderForm(true);
      renderTabs();
      updateDirtyUI();
      updatePreview();
    };
    return sel;
  }

  if (f.type === "textarea") {
    const ta = document.createElement("textarea");
    ta.id = id;
    ta.className = "mono";
    ta.value = current[f.key] || "";
    if (f.ph) ta.placeholder = f.ph;
    ta.oninput = () => {
      current[f.key] = ta.value;
      renderTabs();
      updateDirtyUI();
      updatePreview();
    };
    return ta;
  }

  if (f.type === "sizepreset") return buildSizePreset(id, disabled);
  if (f.type === "drives") return buildDrivesEditor();
  if (f.type === "wh") return buildWidthHeight(disabled);

  const input = document.createElement("input");
  input.type = f.type;
  input.id = id;
  input.disabled = disabled;
  if (MONO_KEYS.has(f.key)) input.className = "mono";
  if (f.ph) input.placeholder = f.ph;
  if (f.list) input.setAttribute("list", f.list);
  if (f.min !== undefined) input.min = f.min;
  if (f.max !== undefined) input.max = f.max;
  input.value = current[f.key] ?? "";
  input.oninput = () => {
    const prevEmpty = !String(current[f.key] || "").trim();
    current[f.key] = f.type === "number" ? Number(input.value || 0) : input.value;
    const nowEmpty = !String(current[f.key] || "").trim();
    if (f.key === "host" || f.key === "port") resetProbeUI();
    if (f.key === "host" || f.key === "username" || f.key === "port") updateHead();
    else updateDirtyUI();
    if (f.key === "remoteApp" && prevEmpty !== nowEmpty) renderForm(true);
    if (["gatewayHost", "certName", "wmClass"].includes(f.key)) renderTabs();
    updatePreview();
  };
  return input;
}

function syncSizePresetControl() {
  const sel = $("fld-windowSize");
  if (!sel) return;
  if (current.width > 0 && current.height > 0) {
    const val = `${current.width}x${current.height}`;
    if (!sel.querySelector(`option[value="${val}"]`)) {
      let custom = sel.querySelector('optgroup[label="Custom"]');
      if (!custom) {
        custom = document.createElement("optgroup");
        custom.label = "Custom";
        sel.appendChild(custom);
      }
      custom.innerHTML = "";
      const o = document.createElement("option");
      o.value = val;
      o.textContent = `${current.width} × ${current.height}`;
      custom.appendChild(o);
    }
    sel.value = val;
  } else {
    sel.value = "";
  }
}

function buildWidthHeight(disabled) {
  const box = document.createElement("div");
  box.className = "wh";
  const make = (key, ph) => {
    const i = document.createElement("input");
    i.type = "number";
    i.id = "fld-" + key;
    i.className = "mono";
    i.disabled = disabled;
    i.min = 0; i.max = 8192;
    i.placeholder = ph;
    i.value = current[key] || "";
    i.oninput = () => {
      current[key] = Number(i.value || 0);
      syncSizePresetControl();
      const dp = $("form").querySelector(".display-preview");
      if (dp) dp.replaceWith(buildDisplayPreview());
      updateDirtyUI();
      updatePreview();
    };
    return i;
  };
  const by = document.createElement("span");
  by.className = "by";
  by.textContent = "×";
  box.append(make("width", "auto"), by, make("height", "auto"));
  return box;
}

const SIZE_PCTS = [90, 80, 70, 60, 50];

const RESOLUTIONS = [
  ["16:9", [[1280, 720], [1600, 900], [1920, 1080], [2560, 1440], [3200, 1800], [3840, 2160]]],
  ["16:10", [[1280, 800], [1440, 900], [1680, 1050], [1920, 1200], [2560, 1600], [2880, 1800]]],
  ["Ultrawide", [[2560, 1080], [3440, 1440], [3840, 1600], [5120, 1440]]],
  ["Laptop / netbook", [[1366, 768], [1536, 864], [2256, 1504]]],
  ["4:3 and 5:4", [[1024, 768], [1152, 864], [1280, 1024], [1400, 1050], [1600, 1200]]],
  ["High DPI", [[3072, 1728], [4096, 2160], [5120, 2880], [3840, 2400]]],
];

function screenPixels() {
  const dpr = window.devicePixelRatio || 1;
  return [Math.round(window.screen.width * dpr), Math.round(window.screen.height * dpr)];
}

function sizeForPct(pct) {
  const [sw, sh] = screenPixels();
  return [Math.floor((sw * pct) / 200) * 2, Math.floor((sh * pct) / 200) * 2];
}

function buildSizePreset(id, disabled) {
  const sel = document.createElement("select");
  sel.id = id;
  sel.disabled = disabled;

  const addOption = (parent, value, text) => {
    const o = document.createElement("option");
    o.value = value;
    o.textContent = text;
    parent.appendChild(o);
    return o;
  };
  const addGroup = (label) => {
    const g = document.createElement("optgroup");
    g.label = label;
    sel.appendChild(g);
    return g;
  };

  addOption(sel, "", "Remote resolution (no scaling)");

  const pctGroup = addGroup("Percent of this screen");
  for (const pct of SIZE_PCTS) {
    const [w, h] = sizeForPct(pct);
    addOption(pctGroup, `${w}x${h}`, `${pct} % — ${w}×${h}`);
  }
  for (const [label, list] of RESOLUTIONS) {
    const g = addGroup(label);
    for (const [w, h] of list) addOption(g, `${w}x${h}`, `${w} × ${h}`);
  }

  let selected = "";
  if (current.width > 0 && current.height > 0) {
    selected = `${current.width}x${current.height}`;
    if (!sel.querySelector(`option[value="${selected}"]`)) {
      addOption(addGroup("Custom"), selected, `${current.width} × ${current.height}`);
    }
  }
  sel.value = selected;

  sel.onchange = () => {
    const [w, h] = sel.value.split("x").map(Number);
    if (!w || !h) {
      current.width = 0;
      current.height = 0;
    } else {
      current.width = w;
      current.height = h;
      current.smartSizing = true;
      current.dynamicResolution = false;
    }
    renderForm(true);
    renderTabs();
    updateDirtyUI();
    updatePreview();
  };

  return sel;
}

function buildDrivesEditor() {
  const box = document.createElement("div");
  box.className = "drives-rows";
  const render = () => {
    box.innerHTML = "";
    current.drives.forEach((d, i) => {
      const row = document.createElement("div");
      row.className = "drive-row";
      const name = document.createElement("input");
      name.type = "text"; name.className = "dname mono"; name.placeholder = "share name";
      name.value = d.name;
      name.oninput = () => { d.name = name.value; updateDirtyUI(); updatePreview(); };

      const path = document.createElement("input");
      path.type = "text"; path.className = "dpath mono"; path.placeholder = "/local/path";
      path.value = d.path;
      path.oninput = () => { d.path = path.value; renderTabs(); updateDirtyUI(); updatePreview(); };

      const browse = document.createElement("button");
      browse.type = "button";
      browse.className = "icon-btn";
      browse.title = "Browse for folder";
      browse.setAttribute("aria-label", "Browse for folder");
      browse.appendChild(icon("i-folder"));
      browse.onclick = async () => {
        try {
          const chosen = await invoke("pick_folder");
          if (chosen) {
            d.path = chosen;
            if (!d.name) {
              const parts = chosen.split("/").filter(Boolean);
              d.name = parts[parts.length - 1] || "share";
            }
            render();
            renderTabs();
            updateDirtyUI();
            updatePreview();
          }
        } catch (e) {
          toast(String(e), true);
        }
      };

      const rm = document.createElement("button");
      rm.type = "button";
      rm.className = "icon-btn danger";
      rm.title = "Remove folder";
      rm.setAttribute("aria-label", "Remove folder");
      rm.appendChild(icon("i-close"));
      rm.onclick = () => { current.drives.splice(i, 1); render(); renderTabs(); updateDirtyUI(); updatePreview(); };

      row.append(name, path, browse, rm);
      box.appendChild(row);
    });
    const add = document.createElement("button");
    add.type = "button";
    add.className = "btn small";
    add.append(icon("i-folder"), Object.assign(document.createElement("span"), { textContent: "Add folder" }));
    add.onclick = () => { current.drives.push({ name: "", path: "" }); render(); updateDirtyUI(); };
    box.appendChild(add);
  };
  render();
  return box;
}

function previewSecretsState() {
  const hasPassword =
    secretState.password.mode === "set"
      ? secretState.password.value.length > 0
      : secretState.password.mode === "clear"
        ? false
        : !!current.hasPassword;
  const hasGatewayPassword =
    secretState.gatewayPassword.mode === "set"
      ? secretState.gatewayPassword.value.length > 0
      : secretState.gatewayPassword.mode === "clear"
        ? false
        : !!current.hasGatewayPassword;
  return { hasPassword, hasGatewayPassword };
}

let previewTimer = null;
function updatePreview() {
  clearTimeout(previewTimer);
  if (!current) return;
  previewTimer = setTimeout(async () => {
    try {
      const { hasPassword, hasGatewayPassword } = previewSecretsState();
      $("cmd-text").textContent = await invoke("preview_command", {
        profile: current,
        hasPassword,
        hasGatewayPassword,
      });
    } catch (e) {
      $("cmd-text").textContent = String(e);
    }
  }, 150);
}

/* ---------------- actions ---------------- */
function toSecretChangeArg(st) {
  if (st.mode === "set") return { mode: "set", value: st.value };
  if (st.mode === "clear") return { mode: "clear" };
  return { mode: "keep" };
}

async function saveCurrent() {
  if (!current) return null;
  current.name = $("f-name").value.trim();
  try {
    const res = await invoke("save_profile", {
      profile: current,
      passwordChange: toSecretChangeArg(secretState.password),
      gatewayPasswordChange: toSecretChangeArg(secretState.gatewayPassword),
    });
    profiles = res.profiles;
    const saved = profiles.find((p) => p.id === res.id);
    if (saved) current = structuredClone(saved);
    else current.id = res.id;
    resetSecretState();
    savedSnapshot = canonicalProfile(current);
    refreshGroupSuggestions();
    renderList();
    renderTabs();
    renderForm(true);
    updateHead();
    updatePreview();
    toast("Saved");
    return res.id;
  } catch (e) {
    toast(String(e), true);
    return null;
  }
}

async function togglePinCurrent() {
  if (!current) return;
  current.pinned = !current.pinned;
  updateDirtyUI();
  if (current.id) await saveCurrent();
}

function deleteProfileById(targetId) {
  const p = profiles.find((x) => x.id === targetId);
  if (!p) return;
  const dlg = $("del-dialog");
  const name = p.name || "this connection";
  $("del-msg").textContent = `${name} will be removed from the list. This cannot be undone.`;
  dlg.onclose = async () => {
    if (dlg.returnValue !== "ok") return;
    try {
      profiles = await invoke("delete_profile", { id: targetId });
      if (current && current.id === targetId) {
        current = null;
        savedSnapshot = "";
        resetSecretState();
        $("editor").hidden = true;
        $("placeholder").hidden = false;
        $("workspace-heading").textContent = "Connections";
      }
      refreshGroupSuggestions();
      renderList();
      toast(`Deleted ${name}`);
    } catch (e) {
      toast(String(e), true);
    }
  };
  dlg.showModal();
}

function deleteCurrent() {
  if (!current || !current.id) return;
  deleteProfileById(current.id);
}

function duplicateProfileById(id) {
  const p = profiles.find((x) => x.id === id);
  if (!p) return;
  confirmDiscardIfDirty(() => {
    current = structuredClone(p);
    current.id = "";
    current.name += " (copy)";
    current.lastConnected = null;
    current.hasPassword = false;
    current.hasGatewayPassword = false;
    resetSecretState();
    savedSnapshot = "";
    resetProbeUI();
    showEditor();
    toast("Duplicated — save to keep (re-enter password if needed)");
  });
}

function duplicateCurrent() {
  if (!current) return;
  const snapshot = structuredClone(current);
  confirmDiscardIfDirty(() => {
    current = snapshot;
    current.id = "";
    current.name += " (copy)";
    current.lastConnected = null;
    current.hasPassword = false;
    current.hasGatewayPassword = false;
    resetSecretState();
    savedSnapshot = "";
    resetProbeUI();
    showEditor();
    toast("Duplicated — save to keep (re-enter password if needed)");
  });
}

function triggerImportRdp() {
  const input = $("rdp-file-input");
  input.value = "";
  input.click();
}

async function handleRdpFileSelected(file) {
  if (!file) return;
  try {
    const content = await file.text();
    const fallbackName = file.name.replace(/\.rdp$/i, "");
    const imported = await invoke("import_rdp", { content, fallbackName });
    confirmDiscardIfDirty(() => {
      current = {
        ...imported,
        hasPassword: false,
        hasGatewayPassword: false,
      };
      resetSecretState();
      savedSnapshot = "";
      activeTab = "connection";
      resetProbeUI();
      showEditor();
      toast(`Imported "${current.name}" — review and save`);
    });
  } catch (e) {
    toast(String(e), true);
  }
}

async function exportProfileRdp(p) {
  if (!p) return;
  try {
    const content = await invoke("export_rdp", { profile: p });
    const baseName = (p.name || p.host || "connection").trim() + ".rdp";
    try {
      const savedPath = await invoke("save_text_file", { defaultName: baseName, content });
      if (savedPath) toast(`Exported to ${savedPath}`);
    } catch (e) {
      if (String(e).includes("NO_DIALOG")) {
        const blob = new Blob([content], { type: "application/x-rdp" });
        const url = URL.createObjectURL(blob);
        const a = document.createElement("a");
        a.href = url;
        a.download = baseName;
        a.click();
        URL.revokeObjectURL(url);
        toast(`Exported ${baseName}`);
      } else {
        throw e;
      }
    }
  } catch (e) {
    toast(String(e), true);
  }
}

function openQuickConnect() {
  const dlg = $("quick-dialog");
  if (dlg.open) return;
  $("quick-host").value = "";
  $("quick-port").value = "3389";
  $("quick-user").value = "";
  const pwIn = $("quick-password");
  pwIn.value = "";
  pwIn.type = "password";
  $("quick-pw-toggle").innerHTML = "";
  $("quick-pw-toggle").appendChild(icon("i-eye"));
  $("quick-save").checked = false;

  dlg.onclose = async () => {
    if (dlg.returnValue !== "ok") return;
    const host = $("quick-host").value.trim();
    if (!host) {
      toast("Enter a host to connect", true);
      return;
    }
    const profile = structuredClone(defaultProfile);
    profile.id = "";
    profile.name = host;
    profile.host = host;
    profile.port = Number($("quick-port").value || 3389);
    profile.username = $("quick-user").value.trim();
    const rawPw = $("quick-password").value;

    try {
      if ($("quick-save").checked) {
        const res = await invoke("save_profile", {
          profile,
          passwordChange: rawPw ? { mode: "set", value: rawPw } : { mode: "keep" },
          gatewayPasswordChange: { mode: "keep" },
        });
        profiles = res.profiles;
        refreshGroupSuggestions();
        const saved = profiles.find((p) => p.id === res.id);
        if (!saved) throw new Error("Could not create the connection");
        current = structuredClone(saved);
        resetSecretState();
        savedSnapshot = canonicalProfile(current);
        resetProbeUI();
        showEditor();
        await launch(saved.id);
      } else {
        profile.password = rawPw;
        const sid = await invoke("launch_ad_hoc", { profile });
        adHocProfiles.set(sid, structuredClone(profile));
        renderRunning();
        toast(`Launched ${host}`);
      }
    } catch (e) {
      toast(String(e), true);
    }
  };
  dlg.showModal();
  $("quick-host").focus();
}

/* ---------------- settings & shortcuts modals ---------------- */
async function openSettingsModal() {
  const dlg = $("settings-dialog");
  if (dlg.open) return;
  $("set-theme").value = appSettings.theme || "system";
  $("set-tray").checked = !!appSettings.minimizeToTray;
  $("set-freerdp").value = appSettings.freerdpPath || "";

  const refreshDiagText = (d) => {
    const box = $("set-diag");
    if (!d) { box.textContent = "Probing environment…"; return; }
    const pathLabel = d.freerdpFound
      ? `${d.freerdpPath || "found"}${d.bundled ? " (bundled)" : ""}`
      : "not found";
    box.textContent = [
      `FreeRDP: ${pathLabel}`,
      d.freerdpVersion ? `Version: ${d.freerdpVersion}` : null,
      `Stdin args: ${d.argsFromStdin ? "enabled (/args-from:stdin)" : "fallback"}`,
      `Session: ${d.sessionType}`,
    ].filter(Boolean).join("\n");
  };
  refreshDiagText(diagInfo);

  dlg.onclose = async () => {
    if (dlg.returnValue !== "ok") return;
    const next = {
      theme: $("set-theme").value,
      minimizeToTray: $("set-tray").checked,
      freerdpPath: $("set-freerdp").value.trim(),
    };
    try {
      appSettings = await invoke("update_settings", { settings: next });
      applyTheme(appSettings.theme);
      diagInfo = await invoke("diagnostics");
      updateDiagBanner();
      toast("Settings saved");
    } catch (e) {
      toast(String(e), true);
    }
  };
  dlg.showModal();
}

function openShortcutsModal() {
  const dlg = $("shortcuts-dialog");
  if (!dlg.open) dlg.showModal();
}

function updateDiagBanner() {
  if (diagInfo && !diagInfo.freerdpFound) {
    $("diag-text").textContent = isMac()
      ? "FreeRDP (sdl-freerdp3) was not found. Install it via Homebrew (brew install freerdp) or configure a custom path in Settings."
      : "FreeRDP (xfreerdp3 / xfreerdp) was not found. Install it or configure a custom path in Settings.";
    $("diag-banner").hidden = false;
  } else {
    $("diag-banner").hidden = true;
  }
}

/* ---------------- command palette ---------------- */
function buildPaletteItems(q) {
  const items = [];

  for (const r of running) {
    items.push({
      kind: "session",
      label: `Focus: ${r.profileName}`,
      hint: r.hasWindow ? `Active session · ${fmtUptime(r.startedSecs)}` : "Waiting for window…",
      search: `${r.profileName} session active focus raise`,
      icon: "i-activity",
      run: () => invoke("focus_session", { sessionId: r.sessionId }).catch((e) => toast(String(e), true)),
    });
    items.push({
      kind: "session",
      label: `Live log: ${r.profileName}`,
      hint: `Inspect real-time xfreerdp output`,
      search: `${r.profileName} log output debug`,
      icon: "i-log",
      run: () => openSessionLog(r.logName),
    });
    items.push({
      kind: "session",
      label: `Disconnect: ${r.profileName}`,
      hint: `End active session (PID ${r.pid})`,
      search: `${r.profileName} disconnect kill close session`,
      icon: "i-power",
      run: () => invoke("kill_session", { sessionId: r.sessionId }).catch((e) => toast(String(e), true)),
    });
  }

  for (const p of profiles) {
    const sub = [p.group, p.username ? `${p.username}@${p.host}` : p.host].filter(Boolean).join(" · ");
    items.push({
      kind: "profile",
      label: p.name,
      hint: sub || "Saved connection",
      search: `${p.name} ${p.host} ${p.group} ${p.username} ${p.envTag} connect`,
      icon: p.pinned ? "i-star" : "i-connect",
      run: () => launch(p.id),
      altRun: () => selectProfile(p.id),
    });
  }

  const modKey = isMac() ? "⌘" : "Ctrl+";
  const actions = [
    { label: "New connection", hint: `Create a saved RDP profile (${modKey}N)`, icon: "i-plus", run: newProfile },
    { label: "Quick connect", hint: "Start a one-off session", icon: "i-arrow", run: openQuickConnect },
    { label: "Import .rdp file", hint: "Create a profile from an existing .rdp file", icon: "i-upload", run: triggerImportRdp },
    { label: "Search connections", hint: "Jump to the sidebar search (/)", icon: "i-search", run: focusSearch },
    { label: "Open activity log", hint: "Inspect launches, failures, and session logs", icon: "i-log", run: openLog },
    { label: "Open settings", hint: "Appearance, tray behavior, and FreeRDP path", icon: "i-sliders", run: openSettingsModal },
    { label: "Keyboard shortcuts", hint: "View all keyboard shortcuts (?)", icon: "i-keyboard", run: openShortcutsModal },
    { label: "Switch theme", hint: "Toggle dark and light mode", icon: "i-sun", run: toggleTheme },
  ];
  for (const a of actions) {
    items.push({ kind: "action", ...a, search: `${a.label} ${a.hint}` });
  }

  if (!q) return items;
  return items.filter((it) => it.search.toLowerCase().includes(q));
}

function renderCommands() {
  const list = $("command-list");
  const q = $("command-input").value.trim().toLowerCase();
  const visible = buildPaletteItems(q);
  commandIndex = Math.min(commandIndex, Math.max(0, visible.length - 1));
  list.innerHTML = "";
  if (!visible.length) {
    const empty = document.createElement("div");
    empty.className = "command-empty";
    empty.textContent = "No connections or commands match that search.";
    list.appendChild(empty);
    return;
  }
  visible.forEach((command, index) => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "command-item" + (index === commandIndex ? " active" : "");
    button.setAttribute("role", "option");
    button.setAttribute("aria-selected", String(index === commandIndex));
    button.appendChild(icon(command.icon));
    const copy = document.createElement("span");
    copy.className = "command-copy";
    copy.append(command.label, Object.assign(document.createElement("small"), { textContent: command.hint }));
    button.appendChild(copy);
    if (command.kind === "profile") {
      const badge = document.createElement("span");
      badge.className = "command-kind micro";
      badge.textContent = "Connect";
      button.appendChild(badge);
    }
    button.onclick = (e) => {
      closeCommandPalette();
      if (e.shiftKey && command.altRun) command.altRun();
      else command.run();
    };
    list.appendChild(button);
  });
  const activeEl = list.children[commandIndex];
  if (activeEl) activeEl.scrollIntoView({ block: "nearest" });
}

function openCommandPalette() {
  const dlg = $("command-dialog");
  if (dlg.open) return;
  commandIndex = 0;
  $("command-input").value = "";
  renderCommands();
  dlg.showModal();
  $("command-input").focus();
}

function closeCommandPalette() {
  const dlg = $("command-dialog");
  if (dlg.open) dlg.close();
}

function runSelectedCommand(useAlt = false) {
  const q = $("command-input").value.trim().toLowerCase();
  const visible = buildPaletteItems(q);
  const command = visible[commandIndex];
  if (!command) return;
  closeCommandPalette();
  if (useAlt && command.altRun) command.altRun();
  else command.run();
}

/* ---------------- TLS cert change & password prompt ---------------- */
const acceptedCerts = new Set();

function promptCertChange(f) {
  const dlg = $("cert-dialog");
  if (dlg.open) return;
  const key = `${f.certChange.host}|${f.certChange.fingerprint}`;
  if (acceptedCerts.has(key)) {
    invoke("log_note", {
      level: "WARN",
      message:
        `Host key for ${f.certChange.host} still rejected after accepting it — ` +
        "the server presents a different certificate on the redirected connection, " +
        "so pinning cannot succeed. Set this profile's certificate policy to " +
        '"Ignore" on the Security tab, or disable the server-side redirection.',
    });
    return;
  }
  $("cert-msg").textContent =
    `${f.profileName}: the host key sent by ${f.certChange.host} no longer matches the pinned one. New fingerprint:`;
  $("cert-fp").textContent = f.certChange.fingerprint || "(fingerprint unavailable — see log)";
  dlg.onclose = async () => {
    if (dlg.returnValue !== "ok") {
      invoke("log_note", {
        level: "INFO",
        message: `Declined the new host key for ${f.certChange.host} — pin left in place.`,
      });
      return;
    }
    try {
      acceptedCerts.add(key);
      await invoke("accept_cert", { path: f.certChange.pemPath });
      if (f.profileId) launch(f.profileId);
    } catch (e) {
      toast(String(e), true);
    }
  };
  dlg.showModal();
}

function askPassword(title) {
  return new Promise((resolve) => {
    const dlg = $("pw-dialog");
    const input = $("pw-input");
    $("pw-title").textContent = title;
    input.value = "";
    input.type = "password";
    $("pw-toggle").innerHTML = "";
    $("pw-toggle").appendChild(icon("i-eye"));
    dlg.onclose = () => resolve(dlg.returnValue === "ok" ? input.value : null);
    dlg.showModal();
    input.focus();
  });
}

async function launch(id) {
  const launchingCurrent =
    current && ((id && current.id === id) || (!id && !current.id));
  if (launchingCurrent && isDirty()) {
    const savedId = await saveCurrent();
    if (!savedId) return;
    id = savedId;
  } else if (!id && current?.id) {
    id = current.id;
  }

  const p = profiles.find((x) => x.id === id);
  if (!p) return;

  let password = null;
  if (!p.hasPassword) {
    const who = p.username || "current user";
    password = await askPassword(`Password for ${who}@${p.host}`);
    if (password === null) return;
    if (password === "") password = null;
  }
  try {
    await invoke("launch_session", { id, password });
    toast(`Launched ${p.name}`);
  } catch {
    openLog();
  }
}

function handleSessionFinished(f) {
  if (f.certChange) {
    promptCertChange(f);
    return;
  }
  if (!f.failedFast && !f.error) {
    toast(`Session ended: ${f.profileName}`);
  }
}

let toastTimer = null;
function toast(msg, isError = false) {
  const t = $("toast");
  t.textContent = msg;
  t.className = isError ? "error" : "";
  t.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { t.hidden = true; }, isError ? 5000 : 2200);
}

/* ---------------- log viewer & live tail ---------------- */
function stopLogTail() {
  if (logTailTimer) {
    clearInterval(logTailTimer);
    logTailTimer = null;
  }
  const pill = $("log-tail-pill");
  if (pill) pill.hidden = true;
}

function syncLogTail() {
  stopLogTail();
  if (!logOpen || logMode !== "sessions" || !activeSessionLog) return;
  const isLive = running.some((r) => r.logName === activeSessionLog);
  if (!isLive) return;
  $("log-tail-pill").hidden = false;
  logTailTimer = setInterval(async () => {
    if (!logOpen || logMode !== "sessions") { stopLogTail(); return; }
    await loadSelectedSessionLog(true);
    if (!running.some((r) => r.logName === activeSessionLog)) stopLogTail();
  }, 1500);
}

function logLineEl(line) {
  const el = document.createElement("div");
  el.className = "log-line" +
    (line.includes("[ERROR]") ? " err" : line.includes("[WARN]") ? " warn" : "") +
    (/^\s/.test(line) ? " cont" : "");

  const m = line.match(/full log:\s*(.*?(session-[^/\s]+\.log))/);
  if (m && logMode === "app") {
    const prefix = line.slice(0, m.index + "full log: ".length);
    const link = document.createElement("button");
    link.type = "button";
    link.className = "log-link";
    link.textContent = m[2];
    link.title = "Open full xfreerdp session log";
    link.onclick = () => openSessionLog(m[2]);
    el.append(prefix, link);
    return el;
  }

  el.textContent = line;
  return el;
}

function renderLog(keepScrollIfNotBottom = false) {
  const body = $("log-body");
  const atBottom = body.scrollHeight - body.scrollTop - body.clientHeight < 40;
  const q = $("log-filter").value.trim().toLowerCase();
  const lines = logMode === "app" ? logLines : sessionLogLines;
  body.innerHTML = "";
  for (const line of lines) {
    if (q && !line.toLowerCase().includes(q)) continue;
    body.appendChild(logLineEl(line));
  }
  if (!body.children.length) {
    const empty = document.createElement("div");
    empty.className = "log-line log-empty";
    empty.textContent = q
      ? "Nothing matches that filter."
      : logMode === "app"
        ? "Nothing logged yet. Connections and failures show up here."
        : "No session logs recorded yet.";
    body.appendChild(empty);
  }
  if (!keepScrollIfNotBottom || atBottom) {
    body.scrollTop = body.scrollHeight;
  }
}

function setLogModeUI() {
  const isApp = logMode === "app";
  $("log-mode-app").classList.toggle("active", isApp);
  $("log-mode-app").setAttribute("aria-selected", String(isApp));
  $("log-mode-sessions").classList.toggle("active", !isApp);
  $("log-mode-sessions").setAttribute("aria-selected", String(!isApp));
  $("session-log-select").hidden = isApp;
  $("log-clear").hidden = !isApp;
}

async function refreshSessionLogList(selectName = null) {
  const sel = $("session-log-select");
  try {
    sessionLogs = await invoke("list_session_logs");
  } catch {
    sessionLogs = [];
  }
  sel.innerHTML = "";
  if (!sessionLogs.length) {
    const opt = document.createElement("option");
    opt.value = "";
    opt.textContent = "No session logs";
    sel.appendChild(opt);
    activeSessionLog = "";
    sessionLogLines = [];
    stopLogTail();
    return;
  }
  for (const item of sessionLogs) {
    const opt = document.createElement("option");
    opt.value = item.name;
    const live = running.find((r) => r.logName === item.name);
    const when = item.modifiedSecs ? new Date(item.modifiedSecs * 1000).toLocaleString() : "";
    const kb = Math.max(1, Math.round(item.sizeBytes / 1024));
    opt.textContent = live
      ? `● LIVE · ${live.profileName} (${kb} KB)`
      : `${when} · ${item.name.slice(0, 16)}… (${kb} KB)`;
    sel.appendChild(opt);
  }
  activeSessionLog =
    selectName && sessionLogs.some((s) => s.name === selectName)
      ? selectName
      : sessionLogs[0].name;
  sel.value = activeSessionLog;
  await loadSelectedSessionLog(false);
  syncLogTail();
}

async function loadSelectedSessionLog(isTail = false) {
  if (!activeSessionLog) {
    sessionLogLines = [];
    renderLog();
    return;
  }
  try {
    const text = await invoke("read_session_log", { name: activeSessionLog });
    sessionLogLines = text ? text.split("\n") : [];
  } catch (e) {
    sessionLogLines = [String(e)];
  }
  renderLog(isTail);
}

async function openSessionLog(name) {
  logMode = "sessions";
  logOpen = true;
  $("placeholder").hidden = true;
  $("editor").hidden = true;
  $("logview").hidden = false;
  $("log-badge").hidden = true;
  $("workspace-heading").textContent = "Activity Log";
  setLogModeUI();
  await refreshSessionLogList(name);
}

async function openLog() {
  logMode = "app";
  logOpen = true;
  stopLogTail();
  $("placeholder").hidden = true;
  $("editor").hidden = true;
  $("logview").hidden = false;
  $("log-badge").hidden = true;
  $("workspace-heading").textContent = "Activity Log";
  setLogModeUI();
  try {
    const text = await invoke("read_log");
    logLines = text ? text.split("\n").filter((l) => l.length) : [];
    $("log-title").title = await invoke("log_path");
  } catch (e) {
    logLines = [String(e)];
  }
  renderLog();
}

function closeLog() {
  logOpen = false;
  stopLogTail();
  $("logview").hidden = true;
  if (current) {
    $("editor").hidden = false;
    $("workspace-heading").textContent = current.name?.trim() || "New connection";
  } else {
    $("placeholder").hidden = false;
    $("workspace-heading").textContent = "Connections";
  }
}

async function copyLog() {
  const text = Array.from($("log-body").children).map((el) => el.textContent).join("\n");
  try {
    await navigator.clipboard.writeText(text);
  } catch {
    const ta = document.createElement("textarea");
    ta.value = text;
    document.body.appendChild(ta);
    ta.select();
    document.execCommand("copy");
    ta.remove();
  }
  toast("Log copied to clipboard");
}

async function clearLog() {
  try {
    await invoke("clear_log");
    logLines = [];
    renderLog();
  } catch (e) {
    toast(String(e), true);
  }
}

/* ---------------- init ---------------- */
async function copyCommand() {
  const text = $("cmd-text").textContent;
  if (!text) return;
  try {
    await navigator.clipboard.writeText(text);
    toast("Command copied");
  } catch {
    toast("Could not reach the clipboard", true);
  }
}

async function init() {
  initSidebarResizer();

  defaultProfile = await invoke("default_profile");
  try {
    appSettings = await invoke("get_settings");
  } catch {
    appSettings = { minimizeToTray: false, freerdpPath: "", theme: "system" };
  }
  const initialTheme = appSettings.theme && appSettings.theme !== "system"
    ? appSettings.theme
    : (localStorage.getItem("rdpdesk-theme") || "system");
  applyTheme(initialTheme);

  try {
    diagInfo = await invoke("diagnostics");
    updateDiagBanner();
  } catch { /* ignore */ }
  applyMacShortcutLabels();
  $("diag-dismiss").onclick = () => { $("diag-banner").hidden = true; };

  wirePasswordToggle($("pw-input"), $("pw-toggle"));
  wirePasswordToggle($("quick-password"), $("quick-pw-toggle"));
  wirePasswordToggle($("ca-password"), $("ca-pw-toggle"));

  // Sidebar filter pills
  for (const pill of document.querySelectorAll(".filter-pill")) {
    pill.onclick = () => {
      sidebarFilter = pill.dataset.filter;
      for (const b of document.querySelectorAll(".filter-pill")) {
        const active = b.dataset.filter === sidebarFilter;
        b.classList.toggle("active", active);
        b.setAttribute("aria-selected", String(active));
      }
      renderList();
    };
  }

  document.addEventListener("click", closeContextMenu);
  document.addEventListener("contextmenu", (e) => {
    if (!e.target.closest(".conn")) closeContextMenu();
  });

  $("btn-home").onclick = showHome;
  $("btn-new").onclick = newProfile;
  $("ph-new").onclick = newProfile;
  $("btn-quick").onclick = openQuickConnect;
  $("ph-quick").onclick = openQuickConnect;
  $("btn-import").onclick = triggerImportRdp;
  $("rdp-file-input").onchange = (e) => handleRdpFileSelected(e.target.files?.[0]);
  $("btn-command").onclick = openCommandPalette;
  $("btn-theme").onclick = toggleTheme;
  $("btn-settings").onclick = openSettingsModal;
  $("btn-shortcuts").onclick = openShortcutsModal;
  $("cmd-copy").onclick = copyCommand;
  $("btn-probe").onclick = runProbe;
  $("meta-target").onclick = async () => {
    if (!current?.host?.trim()) return;
    const val = current.port && current.port !== 3389 ? `${current.host.trim()}:${current.port}` : current.host.trim();
    try {
      await navigator.clipboard.writeText(val);
      toast(`Copied ${val}`);
    } catch { /* ignore */ }
  };
  $("btn-pin").onclick = togglePinCurrent;
  $("btn-save").onclick = saveCurrent;
  $("btn-export").onclick = () => exportProfileRdp(current);
  $("btn-delete").onclick = deleteCurrent;
  $("btn-duplicate").onclick = duplicateCurrent;
  $("btn-launch").onclick = () => current && launch(current.id);
  $("search").oninput = renderList;

  $("command-input").oninput = () => { commandIndex = 0; renderCommands(); };
  $("command-input").onkeydown = (e) => {
    const count = $("command-list").querySelectorAll(".command-item").length;
    if (e.key === "ArrowDown") {
      e.preventDefault();
      commandIndex = count ? (commandIndex + 1) % count : 0;
      renderCommands();
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      commandIndex = count ? (commandIndex - 1 + count) % count : 0;
      renderCommands();
    } else if (e.key === "Enter") {
      e.preventDefault();
      runSelectedCommand(e.shiftKey);
    }
  };
  $("f-name").oninput = () => {
    if (!current) return;
    current.name = $("f-name").value;
    $("workspace-heading").textContent = current.name.trim() || "New connection";
    updateDirtyUI();
    updatePreview();
  };

  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") closeContextMenu();
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      openCommandPalette();
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "n") {
      e.preventDefault();
      newProfile();
      return;
    }
    const inField = ["INPUT", "TEXTAREA", "SELECT"].includes(document.activeElement?.tagName);
    if (e.key === "/" && !inField) {
      e.preventDefault();
      focusSearch();
      return;
    }
    if (e.key === "?" && !inField) {
      e.preventDefault();
      openShortcutsModal();
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
      e.preventDefault();
      if (current && isDirty()) saveCurrent();
    }
  });

  $("btn-log").onclick = () => (logOpen ? closeLog() : openLog());
  $("log-close").onclick = closeLog;
  $("log-copy").onclick = copyLog;
  $("log-clear").onclick = clearLog;
  $("log-filter").oninput = () => renderLog(false);
  $("log-mode-app").onclick = () => openLog();
  $("log-mode-sessions").onclick = () => openSessionLog(activeSessionLog || null);
  $("session-log-select").onchange = async (e) => {
    activeSessionLog = e.target.value;
    await loadSelectedSessionLog(false);
    syncLogTail();
  };

  const { listen } = window.__TAURI__.event;
  listen("tray-launch", (e) => launch(e.payload));
  listen("launch-error", openLog);

  listen("sessions-updated", (e) => {
    running = Array.isArray(e.payload) ? e.payload : [];
    renderRunning();
    renderList();
    updateHead();
    syncLogTail();
  });

  listen("session-finished", (e) => {
    if (e.payload) handleSessionFinished(e.payload);
  });

  listen("profile-connected", (e) => {
    const { id, lastConnected } = e.payload || {};
    const p = profiles.find((x) => x.id === id);
    if (p) p.lastConnected = lastConnected;
    if (current && current.id === id) {
      current.lastConnected = lastConnected;
      if (!isDirty()) savedSnapshot = canonicalProfile(current);
      updateHead();
    }
  });

  listen("confirm-quit", (e) => {
    const count = Number(e.payload || 1);
    const dlg = $("quit-dialog");
    if (dlg.open) return;
    $("quit-msg").textContent =
      `You have ${count} active RDP ${count === 1 ? "session" : "sessions"} running. Hide RDPDesk to the system tray instead?`;
    dlg.onclose = () => {
      if (dlg.returnValue === "tray") invoke("minimize_to_tray_now");
      else if (dlg.returnValue === "quit") invoke("quit_app");
    };
    dlg.showModal();
  });

  listen("log", (e) => {
    const lines = String(e.payload).split("\n").filter((l) => l.length);
    logLines.push(...lines);
    if (logLines.length > 5000) logLines.splice(0, logLines.length - 5000);
    if (logOpen && logMode === "app") {
      const q = $("log-filter").value.trim().toLowerCase();
      const body = $("log-body");
      for (const l of lines) {
        if (!q || l.toLowerCase().includes(q)) body.appendChild(logLineEl(l));
      }
      body.scrollTop = body.scrollHeight;
    } else if (lines.some((l) => l.includes("[ERROR]"))) {
      $("log-badge").hidden = false;
    }
  });

  profiles = await invoke("load_profiles");
  refreshGroupSuggestions();
  running = await invoke("running_sessions");
  renderList();
  renderRunning();
  setInterval(updateUptimes, 1000);
}

init().catch((e) => toast(String(e), true));
