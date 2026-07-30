const { invoke } = window.__TAURI__.core;

/* ---------------- field schema: drives the whole editor ---------------- */
const TABS = [
  {
    id: "connection", label: "Connection",
    fields: [
      { key: "host", label: "Host / address", type: "text", ph: "server.example.com" },
      { key: "port", label: "Port", type: "number", min: 1, max: 65535 },
      { key: "username", label: "Username", type: "text" },
      { key: "domain", label: "Domain", type: "text" },
      { key: "password", label: "Password", type: "password",
        hint: "Stored in plain text in profiles.json — leave empty to be asked at launch." },
      { key: "group", label: "Group (folder in sidebar)", type: "text", ph: "e.g. Work" },
      { key: "adminConsole", label: "Admin / console session (/admin)", type: "check" },
    ],
  },
  {
    id: "display", label: "Display",
    fields: [
      { key: "fullscreen", label: "Fullscreen (/f)", type: "check" },
      { key: "multimon", label: "Use all monitors (/multimon)", type: "check" },
      { key: "windowSize", label: "Size / resolution", type: "sizepreset",
        hint: "Fills in width/height below and turns on smart sizing. Hosts that build their own session (Windows, xrdp) open at this resolution; a server mirroring a physical monitor keeps its own, so RDPDesk sizes the window to match once it appears and the desktop is scaled into it." },
      { key: "width", label: "Width (0 = default)", type: "number", min: 0, max: 8192,
        hint: "Desktop size requested from the server, not a local window size." },
      { key: "height", label: "Height (0 = default)", type: "number", min: 0, max: 8192 },
      { key: "dynamicResolution", label: "Dynamic resolution (resize with window)", type: "check",
        hint: "Server-side resize. Ignored when smart sizing is on — they cannot be combined." },
      { key: "smartSizing", label: "Smart sizing (scale to window)", type: "check",
        hint: "Scales a fixed remote desktop into a freely resizable window. Use for servers that cannot resize, e.g. GNOME mirroring a physical monitor." },
      { key: "floatbar", label: "Session toolbar (hover tab at top of RDP window)", type: "check" },
      { key: "scale", label: "Desktop scale (/scale)", type: "select",
        options: [["0", "Default"], ["100", "100 %"], ["140", "140 %"], ["180", "180 %"]],
        hint: "The protocol allows only these three values — 70/80/90 make xfreerdp refuse to start. Windows honours it; GNOME ignores it. To shrink a GNOME desktop, lower its display scale in the remote Settings instead." },
      { key: "bpp", label: "Color depth", type: "select",
        options: [["0", "Default"], ["32", "32 bpp"], ["24", "24 bpp"], ["16", "16 bpp"], ["15", "15 bpp"], ["8", "8 bpp"]] },
    ],
  },
  {
    id: "devices", label: "Audio & Devices",
    fields: [
      { key: "sound", label: "Play sound locally (/sound)", type: "check" },
      { key: "microphone", label: "Redirect microphone", type: "check" },
      { key: "clipboard", label: "Share clipboard", type: "check" },
      { key: "printers", label: "Redirect printers", type: "check" },
      { key: "smartcard", label: "Redirect smartcards", type: "check" },
      { key: "homeDrive", label: "Share home directory (+home-drive)", type: "check" },
      { key: "drives", label: "Shared folders (/drive:name,path)", type: "drives" },
    ],
  },
  {
    id: "performance", label: "Performance",
    fields: [
      { key: "networkType", label: "Connection type (/network)", type: "select",
        options: [["", "Not set"], ["auto", "Auto detect"], ["modem", "Modem"], ["broadband", "Broadband"], ["lan", "LAN"]] },
      { key: "gfx", label: "Graphics pipeline (/gfx)", type: "select",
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
      { key: "security", label: "Protocol security (/sec)", type: "select",
        options: [["", "Negotiate (default)"], ["nla", "NLA"], ["tls", "TLS"], ["rdp", "RDP"], ["ext", "NLA extended"]] },
      { key: "certPolicy", label: "Certificate policy (/cert)", type: "select",
        options: [["", "Ask (default)"], ["tofu", "Trust on first use"], ["ignore", "Ignore (insecure)"]] },
    ],
  },
  {
    id: "gateway", label: "Gateway",
    fields: [
      { key: "gatewayHost", label: "Gateway host", type: "text", ph: "gw.example.com (empty = no gateway)" },
      { key: "gatewayPort", label: "Gateway port", type: "number", min: 0, max: 65535 },
      { key: "gatewayUser", label: "Gateway username", type: "text" },
      { key: "gatewayDomain", label: "Gateway domain", type: "text" },
      { key: "gatewayPassword", label: "Gateway password", type: "password",
        hint: "Stored in plain text in profiles.json." },
    ],
  },
  {
    id: "advanced", label: "Advanced",
    fields: [
      { key: "customArgs", label: "Extra xfreerdp arguments (appended verbatim)", type: "textarea",
        ph: "/kbd:layout:0x409 +auto-reconnect /timeout:9000",
        hint: "Anything xfreerdp accepts. Shell-style quoting supported. See `xfreerdp /help`." },
    ],
  },
];

const DEFAULT_PROFILE = {
  id: "", name: "", group: "",
  host: "", port: 3389, username: "", domain: "", password: "", adminConsole: false,
  fullscreen: false, multimon: false, width: 0, height: 0,
  smartSizing: false, dynamicResolution: true, scale: 0, bpp: 0, floatbar: false,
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

const $ = (id) => document.getElementById(id);

/* ---------------- sidebar ---------------- */
function renderList() {
  const list = $("profile-list");
  const q = $("search").value.trim().toLowerCase();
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
      gl.className = "group-label";
      gl.textContent = group;
      list.appendChild(gl);
    }
    const item = document.createElement("div");
    item.className = "profile-item" + (current && current.id === p.id ? " active" : "");
    if (running.some((r) => r.profileId === p.id)) {
      const dot = document.createElement("span");
      dot.className = "dot";
      item.appendChild(dot);
    }
    const name = document.createElement("span");
    name.textContent = p.name;
    item.appendChild(name);
    const host = document.createElement("span");
    host.className = "host";
    host.textContent = p.host;
    item.appendChild(host);
    item.onclick = () => selectProfile(p.id);
    item.ondblclick = () => launch(p.id);
    list.appendChild(item);
  }
  if (!filtered.length) {
    list.innerHTML = '<div class="group-label">No profiles</div>';
  }
}

function renderRunning() {
  const box = $("running-list");
  box.innerHTML = "";
  if (!running.length) {
    box.innerHTML = '<p class="empty">None</p>';
    return;
  }
  for (const r of running) {
    const row = document.createElement("div");
    row.className = "run-item";
    row.innerHTML = `<span class="dot"></span><span>${escapeHtml(r.profileName)}</span>`;
    const kill = document.createElement("button");
    kill.className = "kill";
    kill.title = "Disconnect";
    kill.textContent = "✕";
    kill.onclick = async () => {
      await invoke("kill_session", { sessionId: r.sessionId });
      await pollRunning();
    };
    row.appendChild(kill);
    box.appendChild(row);
  }
}

function escapeHtml(s) {
  return s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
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
  updatePreview();
}

function renderTabs() {
  const nav = $("tabs");
  nav.innerHTML = "";
  for (const t of TABS) {
    const b = document.createElement("button");
    b.className = "tab" + (t.id === activeTab ? " active" : "");
    b.textContent = t.label;
    b.onclick = () => { activeTab = t.id; renderTabs(); renderForm(); };
    nav.appendChild(b);
  }
}

function renderForm() {
  const tab = TABS.find((t) => t.id === activeTab);
  const form = $("form");
  form.innerHTML = "";
  const grid = document.createElement("div");
  grid.className = "grid";
  for (const f of tab.fields) grid.appendChild(buildField(f));
  form.appendChild(grid);
}

function buildField(f) {
  const wrap = document.createElement("div");
  wrap.className = "field" + (f.type === "check" ? " check" : "") +
    (f.type === "textarea" || f.type === "drives" ? " wide" : "");

  if (f.type === "check") {
    const input = document.createElement("input");
    input.type = "checkbox";
    input.id = "fld-" + f.key;
    input.checked = !!current[f.key];
    input.onchange = () => { current[f.key] = input.checked; updatePreview(); };
    const label = document.createElement("label");
    label.htmlFor = input.id;
    label.textContent = f.label;
    wrap.append(input, label);
    if (f.hint) {
      const hint = document.createElement("span");
      hint.className = "hint";
      hint.textContent = f.hint;
      wrap.appendChild(hint);
    }
    return wrap;
  }

  const label = document.createElement("label");
  label.textContent = f.label;
  wrap.appendChild(label);

  if (f.type === "select") {
    const sel = document.createElement("select");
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
    wrap.appendChild(sel);
  } else if (f.type === "textarea") {
    const ta = document.createElement("textarea");
    ta.value = current[f.key] || "";
    if (f.ph) ta.placeholder = f.ph;
    ta.oninput = () => { current[f.key] = ta.value; updatePreview(); };
    wrap.appendChild(ta);
  } else if (f.type === "sizepreset") {
    wrap.appendChild(buildSizePreset());
  } else if (f.type === "drives") {
    wrap.appendChild(buildDrivesEditor());
  } else {
    const input = document.createElement("input");
    input.type = f.type;
    if (f.ph) input.placeholder = f.ph;
    if (f.min !== undefined) input.min = f.min;
    if (f.max !== undefined) input.max = f.max;
    input.value = current[f.key] ?? "";
    input.oninput = () => {
      current[f.key] = f.type === "number" ? Number(input.value || 0) : input.value;
      updatePreview();
    };
    wrap.appendChild(input);
  }

  if (f.hint) {
    const hint = document.createElement("span");
    hint.className = "hint";
    hint.textContent = f.hint;
    wrap.appendChild(hint);
  }
  return wrap;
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

function buildSizePreset() {
  const sel = document.createElement("select");
  const [sw, sh] = screenPixels();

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

  const note = document.createElement("span");
  note.className = "hint";
  note.textContent = `This screen is ${sw}×${sh}.`;
  const box = document.createElement("div");
  box.style.display = "flex";
  box.style.flexDirection = "column";
  box.style.gap = "5px";
  box.append(sel, note);
  return box;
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
      name.type = "text"; name.className = "dname"; name.placeholder = "share name";
      name.value = d.name;
      name.oninput = () => { d.name = name.value; updatePreview(); };
      const path = document.createElement("input");
      path.type = "text"; path.className = "dpath"; path.placeholder = "/local/path";
      path.value = d.path;
      path.oninput = () => { d.path = path.value; updatePreview(); };
      const rm = document.createElement("button");
      rm.className = "small"; rm.textContent = "✕";
      rm.onclick = () => { current.drives.splice(i, 1); render(); updatePreview(); };
      row.append(name, path, rm);
      box.appendChild(row);
    });
    const add = document.createElement("button");
    add.className = "small";
    add.textContent = "＋ Add folder";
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

async function deleteCurrent() {
  if (!current || !current.id) return;
  profiles = await invoke("delete_profile", { id: current.id });
  current = null;
  $("editor").hidden = true;
  $("placeholder").hidden = false;
  renderList();
}

async function duplicateCurrent() {
  if (!current) return;
  current = structuredClone(current);
  current.id = "";
  current.name += " (copy)";
  showEditor();
  toast("Duplicated — save to keep");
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
    empty.className = "log-line";
    empty.textContent = q ? "Nothing matches the filter." : "Log is empty.";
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
    $("log-head").querySelector("h2").title = await invoke("log_path");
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
async function init() {
  $("btn-new").onclick = newProfile;
  $("btn-save").onclick = saveCurrent;
  $("btn-delete").onclick = deleteCurrent;
  $("btn-duplicate").onclick = duplicateCurrent;
  $("btn-launch").onclick = () => current && launch(current.id);
  $("search").oninput = renderList;
  $("f-name").oninput = () => { if (current) current.name = $("f-name").value; };
  document.addEventListener("keydown", (e) => {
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
  pollRunning();
  setInterval(pollRunning, 2000);
}

init();
