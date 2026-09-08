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
        hint: "Stored in the desktop keyring. Leave empty to be asked when connecting." },
      { key: "group", label: "Group", type: "text", ph: "e.g. Work",
        hint: "Sorts the connection into a folder in the sidebar." },
      { key: "adminConsole", label: "Connect to the console session", type: "check" },
    ],
  },
  {
    id: "display", label: "Display",
    fields: [
      { key: "fullscreen", label: "Open fullscreen", type: "check" },
      { key: "multimon", label: "Use all monitors", type: "check" },
      { key: "windowSize", label: "Size / resolution", type: "sizepreset",
        hint: "Asks the server for this size. If it keeps its own resolution instead, RDPDesk sizes the window to match and scales the desktop into it." },
      { key: "width", label: "Width and height", type: "wh",
        hint: "Requested from the server. Leave empty to keep the remote resolution." },
      { key: "dynamicResolution", label: "Resize the desktop with the window", type: "check",
        hint: "The server follows the window size. Ignored when scaling is on." },
      { key: "smartSizing", label: "Scale the desktop to the window", type: "check",
        hint: "For servers that hold a fixed resolution, like GNOME mirroring a monitor. Cannot be combined with the option above." },
      { key: "hideFromTaskbar", label: "Keep out of the taskbar", type: "check",
        hint: "The session window stays off the taskbar; raise it by clicking it under Sessions instead. Ignored for fullscreen sessions." },
      { key: "floatbar", label: "Show the session toolbar", type: "check",
        hint: "A hover tab at the top of the session window: pin, minimise, fullscreen, disconnect." },
      { key: "scale", label: "Desktop scale", type: "select",
        options: [["0", "Default"], ["100", "100 %"], ["140", "140 %"], ["180", "180 %"]],
        hint: "Only these three values are valid. Windows honours them; GNOME ignores them — lower the display scale in the remote Settings instead." },
      { key: "bpp", label: "Color depth", type: "select",
        options: [["0", "Default"], ["32", "32 bpp"], ["24", "24 bpp"], ["16", "16 bpp"], ["15", "15 bpp"], ["8", "8 bpp"]] },
    ],
  },
  {
    id: "devices", label: "Audio & Devices",
    fields: [
      { key: "sound", label: "Play sound on this computer", type: "check" },
      { key: "microphone", label: "Redirect microphone", type: "check" },
      { key: "clipboard", label: "Share clipboard", type: "check" },
      { key: "printers", label: "Redirect printers", type: "check" },
      { key: "smartcard", label: "Redirect smartcards", type: "check" },
      { key: "homeDrive", label: "Share my home folder", type: "check" },
      { key: "drives", label: "Shared folders", type: "drives" },
    ],
  },
  {
    id: "performance", label: "Performance",
    fields: [
      { key: "networkType", label: "Connection type", type: "select",
        options: [["", "Not set"], ["auto", "Auto detect"], ["modem", "Modem"], ["broadband", "Broadband"], ["lan", "LAN"]] },
      { key: "gfx", label: "Graphics pipeline", type: "select",
        options: [["", "Default"], ["progressive", "Progressive"], ["RFX", "RemoteFX"], ["AVC420", "H.264 AVC420"], ["AVC444", "H.264 AVC444"]] },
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
        options: [["", "Negotiate (default)"], ["nla", "NLA"], ["tls", "TLS"], ["rdp", "RDP"], ["ext", "NLA extended"]] },
      { key: "certPolicy", label: "Certificate policy", type: "select",
        options: [["", "Ask (default)"], ["tofu", "Trust on first use"], ["ignore", "Ignore (insecure)"]] },
    ],
  },
  {
    id: "gateway", label: "Gateway",
    fields: [
      { key: "gatewayHost", label: "Gateway host", type: "text", ph: "empty = no gateway" },
      { key: "gatewayPort", label: "Gateway port", type: "number", min: 0, max: 65535 },
      { key: "gatewayUser", label: "Gateway username", type: "text" },
      { key: "gatewayDomain", label: "Gateway domain", type: "text" },
      { key: "gatewayPassword", label: "Gateway password", type: "password",
        hint: "Stored in the desktop keyring." },
    ],
  },
  {
    id: "advanced", label: "Advanced",
    fields: [
      { key: "customArgs", label: "Extra xfreerdp arguments", type: "textarea",
        ph: "/kbd:layout:0x409 +auto-reconnect /timeout:9000",
        hint: "Appended verbatim. Shell-style quoting works. Run xfreerdp /help for the full list." },
    ],
  },
];

const FIELD_SECTIONS = {
  host: ["Endpoint", "Where the remote desktop lives."],
  port: ["Endpoint", "Where the remote desktop lives."],
  username: ["Sign-in", "Credentials used for the remote session."],
  domain: ["Sign-in", "Credentials used for the remote session."],
  password: ["Sign-in", "Credentials used for the remote session."],
  group: ["Profile details", "Keep related connections together."],
  adminConsole: ["Profile details", "Keep related connections together."],
  fullscreen: ["Session window", "How the remote desktop opens."],
  multimon: ["Session window", "How the remote desktop opens."],
  windowSize: ["Geometry", "Choose the remote desktop size."],
  width: ["Geometry", "Choose the remote desktop size."],
  height: ["Geometry", "Choose the remote desktop size."],
  dynamicResolution: ["Window behavior", "How the session responds when resized."],
  smartSizing: ["Window behavior", "How the session responds when resized."],
  hideFromTaskbar: ["Window behavior", "How the session responds when resized."],
  floatbar: ["Window behavior", "How the session responds when resized."],
  scale: ["Rendering", "Image quality and color depth."],
  bpp: ["Rendering", "Image quality and color depth."],
  sound: ["Audio", "Audio and device forwarding."],
  microphone: ["Audio", "Audio and device forwarding."],
  clipboard: ["Forwarding", "Audio and device forwarding."],
  printers: ["Forwarding", "Audio and device forwarding."],
  smartcard: ["Forwarding", "Audio and device forwarding."],
  homeDrive: ["Forwarding", "Audio and device forwarding."],
  drives: ["Forwarding", "Audio and device forwarding."],
  networkType: ["Network", "Tune the session for the link underneath it."],
  gfx: ["Network", "Tune the session for the link underneath it."],
  compression: ["Network", "Tune the session for the link underneath it."],
  fonts: ["Experience", "Balance visual fidelity and responsiveness."],
  wallpaper: ["Experience", "Balance visual fidelity and responsiveness."],
  themes: ["Experience", "Balance visual fidelity and responsiveness."],
  aero: ["Experience", "Balance visual fidelity and responsiveness."],
  windowDrag: ["Experience", "Balance visual fidelity and responsiveness."],
  menuAnims: ["Experience", "Balance visual fidelity and responsiveness."],
  security: ["Trust & transport", "Choose how the session is negotiated."],
  certPolicy: ["Trust & transport", "Choose how the session is negotiated."],
  gatewayHost: ["Gateway endpoint", "Route the session through a gateway."],
  gatewayPort: ["Gateway endpoint", "Route the session through a gateway."],
  gatewayUser: ["Gateway sign-in", "Credentials for the gateway."],
  gatewayDomain: ["Gateway sign-in", "Credentials for the gateway."],
  gatewayPassword: ["Gateway sign-in", "Credentials for the gateway."],
  customArgs: ["Advanced options", "Arguments for unusual environments and expert tuning."],
};

const DEFAULT_PROFILE = {
  id: "", name: "", group: "",
  host: "", port: 3389, username: "", domain: "", password: "", adminConsole: false,
  fullscreen: false, multimon: false, width: 0, height: 0,
  smartSizing: false, dynamicResolution: true, scale: 0, bpp: 0, floatbar: false,
  hideFromTaskbar: false,
  sound: true, microphone: false, clipboard: true, printers: false,
  smartcard: false, homeDrive: false, drives: [],
  networkType: "auto", gfx: "", compression: true, fonts: true,
  wallpaper: true, themes: true, aero: false, windowDrag: false, menuAnims: false,
  security: "", certPolicy: "tofu",
  gatewayHost: "", gatewayPort: 443, gatewayUser: "", gatewayDomain: "", gatewayPassword: "",
  customArgs: "",
};

/* ---------------- state ---------------- */
let profiles = [];
let current = null;        // working copy being edited
let activeTab = "connection";
let running = [];
let logLines = [];
let logOpen = false;
let commandIndex = 0;

const COMMANDS = [
  { id: "new", label: "New connection", hint: "Create a saved RDP profile", icon: "i-plus", run: newProfile },
  { id: "quick", label: "Quick connect", hint: "Connect with the essentials", icon: "i-arrow", run: openQuickConnect },
  { id: "search", label: "Search connections", hint: "Jump to the sidebar search", icon: "i-search", run: focusSearch },
  { id: "log", label: "Open activity log", hint: "Review launches and failures", icon: "i-log", run: openLog },
  { id: "theme", label: "Switch theme", hint: "Toggle dark and light mode", icon: "i-sun", run: toggleTheme },
];

const $ = (id) => document.getElementById(id);

function applyTheme(theme) {
  if (theme === "light") document.body.dataset.theme = "light";
  else delete document.body.dataset.theme;
  localStorage.setItem("rdpdesk-theme", theme === "light" ? "light" : "dark");
  const light = theme === "light";
  $("btn-theme").title = light ? "Use dark theme" : "Use light theme";
  $("btn-theme").setAttribute("aria-label", light ? "Use dark theme" : "Use light theme");
}

function toggleTheme() {
  applyTheme(document.body.dataset.theme === "light" ? "dark" : "light");
}

function focusSearch() {
  closeCommandPalette();
  $("search").focus();
  $("search").select();
}

/* value fields hold machine data, so they are set in mono; names and group
   labels are human language and stay in the sans face */
const MONO_KEYS = new Set([
  "host", "port", "username", "domain", "width", "height",
  "gatewayHost", "gatewayPort", "gatewayUser", "gatewayDomain", "customArgs",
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

function fmtUptime(startedSecs) {
  const total = Math.max(0, Math.floor(Date.now() / 1000) - startedSecs);
  const pad = (n) => String(n).padStart(2, "0");
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  return h ? `${h}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
}

const liveSession = (profileId) => running.find((r) => r.profileId === profileId);

/* uptimes tick every second without re-rendering the lists */
function updateUptimes() {
  for (const el of document.querySelectorAll("[data-started]")) {
    el.textContent = fmtUptime(Number(el.dataset.started));
  }
}

/* ---------------- sidebar ---------------- */
function renderList() {
  const list = $("profile-list");
  const q = $("search").value.trim().toLowerCase();
  $("profile-count").textContent = String(profiles.length);
  $("stat-profiles").textContent = String(profiles.length);
  list.innerHTML = "";
  const filtered = profiles.filter(
    (p) => !q || p.name.toLowerCase().includes(q) || p.host.toLowerCase().includes(q)
  );
  let lastGroup = null;
  for (const p of filtered) {
    const group = p.group || "Ungrouped";
    if (group !== lastGroup) {
      lastGroup = group;
      const gl = document.createElement("div");
      gl.className = "group-label micro";
      gl.textContent = group;
      list.appendChild(gl);
    }
    const live = liveSession(p.id);
    const item = document.createElement("div");
    item.className = "conn" +
      (current && current.id === p.id ? " selected" : "") +
      (live ? " live" : "");
    item.tabIndex = 0;
    item.title = live ? `Connected — double-click to open another session` : "Double-click to connect";

    const name = document.createElement("div");
    name.className = "conn-name";
    name.textContent = p.name;
    const host = document.createElement("div");
    host.className = "conn-host";
    host.textContent = p.host || "no address";
    item.append(name, host);

    if (live) {
      const up = document.createElement("div");
      up.className = "conn-uptime";
      up.dataset.started = live.startedSecs;
      up.textContent = fmtUptime(live.startedSecs);
      item.appendChild(up);
    }

    item.onclick = () => selectProfile(p.id);
    item.ondblclick = () => launch(p.id);
    item.onkeydown = (e) => {
      if (e.key === "Enter") { e.preventDefault(); selectProfile(p.id); }
    };
    list.appendChild(item);
  }
  if (!filtered.length) {
    const empty = document.createElement("div");
    empty.className = "list-empty";
    empty.textContent = q ? "Nothing matches that search." : "No connections yet.";
    list.appendChild(empty);
  }
}

function renderRunning() {
  const box = $("running-list");
  const count = $("session-count");
  box.innerHTML = "";
  count.textContent = String(running.length);
  $("stat-running").textContent = String(running.length);
  count.classList.toggle("on", running.length > 0);
  // the brand mark doubles as a global "something is connected" indicator
  document.querySelector(".brand-mark").classList.toggle("live", running.length > 0);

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

    const kill = document.createElement("button");
    kill.className = "icon-btn danger";
    kill.title = "Disconnect";
    kill.setAttribute("aria-label", `Disconnect ${r.profileName}`);
    kill.appendChild(icon("i-power"));
    kill.onclick = async () => {
      await invoke("kill_session", { sessionId: r.sessionId });
      await pollRunning();
    };

    row.append(name, time, kill);
    box.appendChild(row);
  }
}

/* the editor header mirrors the connection's live state */
function updateHead() {
  if (!current) return;
  const p = profiles.find((x) => x.id === current.id);
  const target = [
    current.username ? `${current.username}@` : "",
    current.host || "no address",
    current.port && current.port !== 3389 ? `:${current.port}` : "",
  ].join("");
  $("meta-target").textContent = target;

  const live = p ? liveSession(p.id) : null;
  const chip = $("live-chip");
  chip.hidden = !live;
  if (live) {
    const up = $("live-uptime");
    up.dataset.started = live.startedSecs;
    up.textContent = fmtUptime(live.startedSecs);
  }
}

/* ---------------- editor ---------------- */
function selectProfile(id) {
  const p = profiles.find((x) => x.id === id);
  if (!p) return;
  current = structuredClone(p);
  showEditor();
}

function newProfile() {
  current = structuredClone(DEFAULT_PROFILE);
  current.name = "New profile";
  showEditor();
  $("f-name").focus();
  $("f-name").select();
}

function showEditor() {
  logOpen = false;
  $("logview").hidden = true;
  $("placeholder").hidden = true;
  $("editor").hidden = false;
  $("f-name").value = current.name;
  renderTabs();
  renderForm();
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
    b.textContent = t.label;
    b.onclick = () => { activeTab = t.id; renderTabs(); renderForm(); };
    nav.appendChild(b);
  }
}

function renderForm() {
  const tab = TABS.find((t) => t.id === activeTab);
  const form = $("form");
  form.innerHTML = "";
  const list = document.createElement("div");
  list.className = "settings";
  let activeSection = null;
  for (const f of tab.fields) {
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
  form.scrollTop = 0;
}

/* every row reads the same way: what it is on the left, the control on the
   right. Controls that need the full width stack underneath instead. */
function buildRow(f) {
  const stacked = f.type === "textarea" || f.type === "drives";
  const row = document.createElement("div");
  row.className = "row" +
    (stacked ? " stack" : "") +
    (f.type === "number" ? " narrow" : "");

  const text = document.createElement("div");
  text.className = "row-text";
  const label = document.createElement("label");
  label.htmlFor = "fld-" + f.key;
  label.textContent = f.label;
  text.appendChild(label);
  if (f.hint) {
    const hint = document.createElement("p");
    hint.className = "hint";
    hint.textContent = f.hint;
    text.appendChild(hint);
  }

  const control = document.createElement("div");
  control.className = "row-control";
  control.appendChild(buildControl(f));

  row.append(text, control);
  return row;
}

function buildControl(f) {
  const id = "fld-" + f.key;

  if (f.type === "check") {
    const input = document.createElement("input");
    input.type = "checkbox";
    input.id = id;
    input.checked = !!current[f.key];
    input.onchange = () => { current[f.key] = input.checked; updatePreview(); };
    return input;
  }

  if (f.type === "select") {
    const sel = document.createElement("select");
    sel.id = id;
    for (const [val, text] of f.options) {
      const o = document.createElement("option");
      o.value = val;
      o.textContent = text;
      sel.appendChild(o);
    }
    sel.value = String(current[f.key] ?? "");
    sel.onchange = () => {
      const isNum = typeof DEFAULT_PROFILE[f.key] === "number";
      current[f.key] = isNum ? Number(sel.value) : sel.value;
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
    ta.oninput = () => { current[f.key] = ta.value; updatePreview(); };
    return ta;
  }

  if (f.type === "sizepreset") return buildSizePreset(id);
  if (f.type === "drives") return buildDrivesEditor();
  if (f.type === "wh") return buildWidthHeight();

  const input = document.createElement("input");
  input.type = f.type;
  input.id = id;
  if (MONO_KEYS.has(f.key)) input.className = "mono";
  if (f.ph) input.placeholder = f.ph;
  if (f.min !== undefined) input.min = f.min;
  if (f.max !== undefined) input.max = f.max;
  input.value = current[f.key] ?? "";
  input.oninput = () => {
    current[f.key] = f.type === "number" ? Number(input.value || 0) : input.value;
    if (f.key === "host" || f.key === "username" || f.key === "port") updateHead();
    updatePreview();
  };
  return input;
}

/* width and height are one idea, so they share a row */
function buildWidthHeight() {
  const box = document.createElement("div");
  box.className = "wh";
  const make = (key, ph) => {
    const i = document.createElement("input");
    i.type = "number";
    i.id = "fld-" + key;
    i.className = "mono";
    i.min = 0; i.max = 8192;
    i.placeholder = ph;
    i.value = current[key] || "";
    i.oninput = () => { current[key] = Number(i.value || 0); updatePreview(); };
    return i;
  };
  const by = document.createElement("span");
  by.className = "by";
  by.textContent = "×";
  box.append(make("width", "auto"), by, make("height", "auto"));
  return box;
}

// Percentage presets for the desktop size requested from the server, as a
// fraction of this screen. xfreerdp's /scale only accepts 100/140/180, so
// percentages have to come from the requested size instead.
const SIZE_PCTS = [90, 80, 70, 60, 50];

const RESOLUTIONS = [
  ["16:9", [[1280, 720], [1600, 900], [1920, 1080], [2560, 1440], [3200, 1800], [3840, 2160]]],
  ["16:10", [[1280, 800], [1440, 900], [1680, 1050], [1920, 1200], [2560, 1600], [2880, 1800]]],
  ["Ultrawide", [[2560, 1080], [3440, 1440], [3840, 1600], [5120, 1440]]],
  ["Laptop / netbook", [[1366, 768], [1536, 864], [1600, 1200], [2256, 1504]]],
  ["4:3 and 5:4", [[1024, 768], [1152, 864], [1280, 1024], [1400, 1050], [1600, 1200]]],
  ["High DPI", [[3072, 1728], [4096, 2160], [5120, 2880], [3840, 2400]]],
];

function screenPixels() {
  const dpr = window.devicePixelRatio || 1;
  return [Math.round(window.screen.width * dpr), Math.round(window.screen.height * dpr)];
}

function sizeForPct(pct) {
  const [sw, sh] = screenPixels();
  // keep even numbers — odd dimensions upset some codecs
  return [Math.floor((sw * pct) / 200) * 2, Math.floor((sh * pct) / 200) * 2];
}

function buildSizePreset(id) {
  const sel = document.createElement("select");
  sel.id = id;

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

  // reflect whatever width/height are set, adding a Custom entry if needed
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
      // a size only takes effect with smart sizing, and xfreerdp refuses
      // smart sizing together with dynamic resolution
      current.smartSizing = true;
      current.dynamicResolution = false;
    }
    renderForm();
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
      name.oninput = () => { d.name = name.value; updatePreview(); };
      const path = document.createElement("input");
      path.type = "text"; path.className = "dpath mono"; path.placeholder = "/local/path";
      path.value = d.path;
      path.oninput = () => { d.path = path.value; updatePreview(); };
      const rm = document.createElement("button");
      rm.type = "button";
      rm.className = "icon-btn danger";
      rm.title = "Remove folder";
      rm.setAttribute("aria-label", "Remove folder");
      rm.appendChild(icon("i-close"));
      rm.onclick = () => { current.drives.splice(i, 1); render(); updatePreview(); };
      row.append(name, path, rm);
      box.appendChild(row);
    });
    const add = document.createElement("button");
    add.type = "button";
    add.className = "btn small";
    add.append(icon("i-folder"), Object.assign(document.createElement("span"), { textContent: "Add folder" }));
    add.onclick = () => { current.drives.push({ name: "", path: "" }); render(); };
    box.appendChild(add);
  };
  render();
  return box;
}

let previewTimer = null;
function updatePreview() {
  clearTimeout(previewTimer);
  previewTimer = setTimeout(async () => {
    try {
      $("cmd-text").textContent = await invoke("preview_command", { profile: current });
    } catch (e) {
      $("cmd-text").textContent = String(e);
    }
  }, 150);
}

/* ---------------- actions ---------------- */
async function saveCurrent() {
  if (!current) return null;
  current.name = $("f-name").value.trim();
  try {
    profiles = await invoke("save_profile", { profile: current });
    if (!current.id) {
      // pick up the id assigned by the backend
      const saved = profiles.find((p) => p.name === current.name && p.host === current.host);
      if (saved) current.id = saved.id;
    }
    renderList();
    toast("Saved");
    return current.id;
  } catch (e) {
    toast(String(e), true);
    return null;
  }
}

/* Delete sits next to Connect, so it always asks first */
function deleteCurrent() {
  if (!current || !current.id) return;
  const dlg = $("del-dialog");
  const name = current.name || "this connection";
  $("del-msg").textContent = `${name} will be removed from the list. This cannot be undone.`;
  dlg.onclose = async () => {
    if (dlg.returnValue !== "ok" || !current) return;
    profiles = await invoke("delete_profile", { id: current.id });
    current = null;
    $("editor").hidden = true;
    $("placeholder").hidden = false;
    renderList();
    toast(`Deleted ${name}`);
  };
  dlg.showModal();
}

async function duplicateCurrent() {
  if (!current) return;
  current = structuredClone(current);
  current.id = "";
  current.name += " (copy)";
  showEditor();
  toast("Duplicated — save to keep");
}

function openQuickConnect() {
  const dlg = $("quick-dialog");
  if (dlg.open) return;
  $("quick-host").value = "";
  $("quick-port").value = "3389";
  $("quick-user").value = "";
  $("quick-password").value = "";
  dlg.onclose = async () => {
    if (dlg.returnValue !== "ok") return;
    const host = $("quick-host").value.trim();
    if (!host) {
      toast("Enter a host to connect", true);
      return;
    }
    const profile = structuredClone(DEFAULT_PROFILE);
    profile.id = "";
    profile.name = host;
    profile.host = host;
    profile.port = Number($("quick-port").value || 3389);
    profile.username = $("quick-user").value.trim();
    profile.password = $("quick-password").value;
    try {
      profiles = await invoke("save_profile", { profile });
      const saved = profiles.find((p) => p.host === host && p.name === host);
      if (!saved) throw new Error("Could not create the connection");
      current = structuredClone(saved);
      showEditor();
      await launch(saved.id);
    } catch (e) {
      toast(String(e), true);
    }
  };
  dlg.showModal();
  $("quick-host").focus();
}

function renderCommands() {
  const list = $("command-list");
  const q = $("command-input").value.trim().toLowerCase();
  const visible = COMMANDS.filter((c) => !q || `${c.label} ${c.hint}`.toLowerCase().includes(q));
  commandIndex = Math.min(commandIndex, Math.max(0, visible.length - 1));
  list.innerHTML = "";
  if (!visible.length) {
    const empty = document.createElement("div");
    empty.className = "command-empty";
    empty.textContent = "No commands match that search.";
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
    button.onclick = () => {
      closeCommandPalette();
      command.run();
    };
    list.appendChild(button);
  });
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

function runSelectedCommand() {
  const q = $("command-input").value.trim().toLowerCase();
  const visible = COMMANDS.filter((c) => !q || `${c.label} ${c.hint}`.toLowerCase().includes(q));
  const command = visible[commandIndex];
  if (!command) return;
  closeCommandPalette();
  command.run();
}

// TLS pin mismatch: show the new fingerprint; accepting drops the stale pin
// (backend accept_cert) and relaunches so trust-on-first-use re-pins it.
// A fingerprint that fails again after being accepted is not a stale pin —
// the server hands out more than one cert (e.g. a GNOME Remote Login
// handover), so asking again would just loop.
const acceptedCerts = new Set();

function promptCertChange(f) {
  const dlg = $("cert-dialog");
  if (dlg.open) return; // one at a time; the log has the rest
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
      launch(f.profileId);
    } catch (e) {
      toast(String(e), true);
    }
  };
  dlg.showModal();
}

function askPassword(title) {
  return new Promise((resolve) => {
    const dlg = $("pw-dialog");
    $("pw-title").textContent = title;
    $("pw-input").value = "";
    dlg.onclose = () => resolve(dlg.returnValue === "ok" ? $("pw-input").value : null);
    dlg.showModal();
    $("pw-input").focus();
  });
}

async function launch(id) {
  // launching the selected profile: persist edits first
  if (current && (current.id === id || !current.id)) {
    const savedId = await saveCurrent();
    if (!savedId) return;
    id = savedId;
  }
  const p = profiles.find((x) => x.id === id);
  if (!p) return;
  let password = null;
  if (!p.password) {
    const who = p.username || "current user";
    password = await askPassword(`Password for ${who}@${p.host}`);
    if (password === null) return; // cancelled
    if (password === "") password = null; // connect without /p
  }
  try {
    await invoke("launch_session", { id, password });
    toast(`Launched ${p.name}`);
    setTimeout(pollRunning, 500);
  } catch {
    openLog(); // failure details were just logged by the backend
  }
}

async function pollRunning() {
  try {
    const poll = await invoke("running_sessions");
    running = poll.running;
    renderRunning();
    renderList();
    updateHead();
    for (const f of poll.finished) {
      if (f.certChange) { promptCertChange(f); continue; }
      // failures are in the log (the backend lights the badge) — no toast
      if (!f.failedFast && !f.error) toast(`Session ended: ${f.profileName}`);
    }
  } catch { /* backend not ready yet */ }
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

/* ---------------- log viewer ---------------- */
function logLineEl(line) {
  const el = document.createElement("div");
  el.className = "log-line" +
    (line.includes("[ERROR]") ? " err" : line.includes("[WARN]") ? " warn" : "") +
    (/^\s/.test(line) ? " cont" : "");
  el.textContent = line;
  return el;
}

function renderLog() {
  const body = $("log-body");
  const q = $("log-filter").value.trim().toLowerCase();
  body.innerHTML = "";
  for (const line of logLines) {
    if (q && !line.toLowerCase().includes(q)) continue;
    body.appendChild(logLineEl(line));
  }
  if (!body.children.length) {
    const empty = document.createElement("div");
    empty.className = "log-line log-empty";
    empty.textContent = q
      ? "Nothing matches that filter."
      : "Nothing logged yet. Connections and failures show up here.";
    body.appendChild(empty);
  }
  body.scrollTop = body.scrollHeight;
}

async function openLog() {
  logOpen = true;
  $("placeholder").hidden = true;
  $("editor").hidden = true;
  $("logview").hidden = false;
  $("log-badge").hidden = true;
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
  $("logview").hidden = true;
  if (current) $("editor").hidden = false;
  else $("placeholder").hidden = false;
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
  const storedTheme = localStorage.getItem("rdpdesk-theme");
  const preferredTheme = storedTheme || (window.matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark");
  applyTheme(preferredTheme);

  $("btn-new").onclick = newProfile;
  $("ph-new").onclick = newProfile;
  $("btn-quick").onclick = openQuickConnect;
  $("ph-quick").onclick = openQuickConnect;
  $("btn-command").onclick = openCommandPalette;
  $("btn-theme").onclick = toggleTheme;
  $("cmd-copy").onclick = copyCommand;
  $("btn-save").onclick = saveCurrent;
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
      runSelectedCommand();
    }
  };
  $("f-name").oninput = () => {
    if (!current) return;
    current.name = $("f-name").value;
    updatePreview();
  };
  document.addEventListener("keydown", (e) => {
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
    if (e.key === "/" && !["INPUT", "TEXTAREA", "SELECT"].includes(document.activeElement?.tagName)) {
      e.preventDefault();
      focusSearch();
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key === "s") { e.preventDefault(); saveCurrent(); }
  });

  $("btn-log").onclick = () => (logOpen ? closeLog() : openLog());
  $("log-close").onclick = closeLog;
  $("log-copy").onclick = copyLog;
  $("log-clear").onclick = clearLog;
  $("log-filter").oninput = renderLog;

  // tray hands off launches that need the password prompt
  const { listen } = window.__TAURI__.event;
  listen("tray-launch", (e) => launch(e.payload));
  listen("launch-error", openLog); // tray launch failed — show the details

  // backend pushes each appended log entry (may span multiple lines)
  listen("log", (e) => {
    const lines = String(e.payload).split("\n").filter((l) => l.length);
    logLines.push(...lines);
    if (logLines.length > 5000) logLines.splice(0, logLines.length - 5000);
    if (logOpen) {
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
  renderList();
  renderRunning();
  pollRunning();
  setInterval(pollRunning, 2000);
  setInterval(updateUptimes, 1000);
}

init();
