use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct DriveRedirect {
    pub name: String,
    pub path: String,
}

impl Default for DriveRedirect {
    fn default() -> Self {
        Self { name: String::new(), path: String::new() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub group: String,
    pub env_tag: String, // "", prod, staging, dev, lab, personal
    pub pinned: bool,
    pub last_connected: Option<u64>,

    // Connection
    pub host: String,
    pub port: u16,
    pub username: String,
    pub domain: String,
    /// Hydrated from the desktop keyring when needed internally. Leave empty to be asked at launch.
    pub password: String,
    pub admin_console: bool,
    pub auto_reconnect: bool,
    pub auto_reconnect_retries: u32,
    pub timeout_ms: u32,
    pub remote_app: String,
    pub remote_app_args: String,

    // Display
    pub fullscreen: bool,
    pub workarea: bool,
    pub decorations: bool,
    pub multimon: bool,
    pub span: bool,
    pub monitors: String, // comma-separated monitor IDs from /list:monitor
    pub width: u32,
    pub height: u32,
    pub smart_sizing: bool,
    pub dynamic_resolution: bool,
    pub scale: u32, // 0 = default; 100/140/180 use /scale, others (e.g. 125/150/200) use /scale-desktop
    pub bpp: u32,
    /// Hover toolbar at the top edge of the session window (pin, minimize,
    /// fullscreen toggle, disconnect).
    pub floatbar: bool,
    /// Keep the session window out of the taskbar; RDPDesk's sessions list
    /// stands in for it. Not an xfreerdp option — applied to the window.
    pub hide_from_taskbar: bool,
    pub grab_keyboard: bool,
    pub defer_alt: bool,
    pub prevent_session_lock: u32, // 0 = off, >0 = interval in seconds

    // Audio & devices
    /// Legacy boolean kept for backwards compatibility with older profiles.json
    pub sound: bool,
    /// "", "redirect", "server", "none"
    pub audio_mode: String,
    pub microphone: bool,
    pub clipboard: bool,
    pub printers: bool,
    pub smartcard: bool,
    pub ssh_agent: bool,
    pub home_drive: bool,
    pub hotplug_drives: bool,
    pub drives: Vec<DriveRedirect>,

    // Performance
    pub network_type: String, // "", auto, modem, broadband-low, broadband, broadband-high, wan, lan
    pub gfx: String,          // "", progressive, RFX, AVC420, AVC444
    pub gdi: String,          // "", hw, sw
    pub video: bool,
    pub compression: bool,
    pub fonts: bool,
    pub wallpaper: bool,
    pub themes: bool,
    pub aero: bool,
    pub window_drag: bool,
    pub menu_anims: bool,

    // Security
    pub security: String,    // "", nla, tls, rdp, ext, aad
    pub cert_policy: String, // "tofu", "deny", "ignore" (legacy "" treated as "tofu")
    pub cert_name: String,   // optional /cert:name:<host> override for IP / tunneled targets
    pub restricted_admin: bool,

    // Gateway
    pub gateway_host: String,
    pub gateway_port: u16,
    pub gateway_type: String, // "", auto, http, rpc
    pub gateway_user: String,
    pub gateway_domain: String,
    /// Hydrated from the desktop keyring when needed internally.
    pub gateway_password: String,

    // Advanced
    pub wm_class: String,
    /// Raw xfreerdp arguments appended verbatim (shell-style quoting)
    pub custom_args: String,
}

/// Frontend-safe projection of a Profile: never carries plaintext passwords.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileView {
    #[serde(flatten)]
    pub profile: Profile,
    pub has_password: bool,
    pub has_gateway_password: bool,
}

impl ProfileView {
    pub fn from_profile(mut profile: Profile, has_password: bool, has_gateway_password: bool) -> Self {
        profile.password.clear();
        profile.gateway_password.clear();
        // Normalize legacy audio_mode from `sound` so UI always sees a concrete choice
        if profile.audio_mode.is_empty() {
            profile.audio_mode = if profile.sound { "redirect".into() } else { "none".into() };
        }
        // Normalize legacy empty cert_policy ("Ask" doesn't work non-interactively)
        if profile.cert_policy.is_empty() {
            profile.cert_policy = "tofu".into();
        }
        Self {
            profile,
            has_password,
            has_gateway_password,
        }
    }
}

/// How the frontend instructs the backend to handle a keyring secret on save.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(tag = "mode", content = "value", rename_all = "camelCase")]
pub enum SecretChange {
    Keep,
    Set(String),
    Clear,
}

impl Default for SecretChange {
    fn default() -> Self {
        Self::Keep
    }
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            group: String::new(),
            env_tag: String::new(),
            pinned: false,
            last_connected: None,
            host: String::new(),
            port: 3389,
            username: String::new(),
            domain: String::new(),
            password: String::new(),
            admin_console: false,
            auto_reconnect: true,
            auto_reconnect_retries: 0,
            timeout_ms: 0,
            remote_app: String::new(),
            remote_app_args: String::new(),
            fullscreen: false,
            workarea: false,
            decorations: true,
            multimon: false,
            span: false,
            monitors: String::new(),
            width: 0,
            height: 0,
            smart_sizing: false,
            dynamic_resolution: true,
            scale: 0,
            bpp: 0,
            floatbar: false,
            hide_from_taskbar: false,
            grab_keyboard: true,
            defer_alt: false,
            prevent_session_lock: 0,
            sound: true,
            audio_mode: String::from("redirect"),
            microphone: false,
            clipboard: true,
            printers: false,
            smartcard: false,
            ssh_agent: false,
            home_drive: false,
            hotplug_drives: false,
            drives: Vec::new(),
            network_type: String::from("auto"),
            gfx: String::new(),
            gdi: String::new(),
            video: false,
            compression: true,
            fonts: true,
            wallpaper: true,
            themes: true,
            aero: false,
            window_drag: false,
            menu_anims: false,
            security: String::new(),
            cert_policy: String::from("tofu"),
            cert_name: String::new(),
            restricted_admin: false,
            gateway_host: String::new(),
            gateway_port: 443,
            gateway_type: String::new(),
            gateway_user: String::new(),
            gateway_domain: String::new(),
            gateway_password: String::new(),
            wm_class: String::new(),
            custom_args: String::new(),
        }
    }
}

fn flag(args: &mut Vec<String>, on: bool, name: &str) {
    args.push(format!("{}{}", if on { '+' } else { '-' }, name));
}

/// Mask secret tokens that a user may have placed inside custom xfreerdp args.
pub fn redact_arg(arg: &str) -> String {
    let lower = arg.to_ascii_lowercase();
    if lower.starts_with("/p:") && arg.len() > 3 {
        return "/p:****".into();
    }
    if lower.starts_with("/gp:") && arg.len() > 4 {
        return "/gp:****".into();
    }
    if lower.starts_with("/gateway:") || lower.starts_with("/g:") {
        let (prefix, rest) = arg.split_once(':').unwrap();
        let masked_parts: Vec<String> = rest
            .split(',')
            .map(|part| {
                let p_lower = part.to_ascii_lowercase();
                if p_lower.starts_with("p:") && part.len() > 2 {
                    "p:****".to_string()
                } else if p_lower.starts_with("access-token:") && part.len() > 13 {
                    "access-token:****".to_string()
                } else if p_lower.starts_with("bearer:") && part.len() > 7 {
                    "bearer:****".to_string()
                } else {
                    part.to_string()
                }
            })
            .collect();
        return format!("{prefix}:{}", masked_parts.join(","));
    }
    arg.to_string()
}

impl Profile {
    /// Build the xfreerdp argument list. `password` overrides the stored one
    /// (used for the launch-time prompt). `mask_secrets` replaces passwords
    /// with **** for the command preview and logs.
    #[allow(dead_code)]
    pub fn build_args(&self, password: Option<&str>, mask_secrets: bool) -> Result<Vec<String>, String> {
        self.build_args_full(password, None, mask_secrets, false, false)
    }

    /// Resolve effective audio mode while staying backwards-compatible with
    /// older profiles that only stored `sound: bool`.
    pub fn effective_audio_mode(&self) -> &str {
        match self.audio_mode.as_str() {
            "redirect" | "server" | "none" => &self.audio_mode,
            _ => if self.sound { "redirect" } else { "none" },
        }
    }

    /// Full argument builder supporting explicit gateway password overrides and
    /// masked placeholders when the frontend previews a profile whose secret
    /// lives only in the keyring.
    pub fn build_args_full(
        &self,
        password: Option<&str>,
        gateway_password: Option<&str>,
        mask_secrets: bool,
        has_saved_password: bool,
        has_saved_gateway_password: bool,
    ) -> Result<Vec<String>, String> {
        if self.host.trim().is_empty() {
            return Err("Profile has no host".into());
        }
        let mut args: Vec<String> = Vec::new();

        // Connection
        if self.port != 3389 && self.port != 0 {
            args.push(format!("/v:{}:{}", self.host.trim(), self.port));
        } else {
            args.push(format!("/v:{}", self.host.trim()));
        }
        if !self.username.is_empty() {
            args.push(format!("/u:{}", self.username));
        }
        if !self.domain.is_empty() {
            args.push(format!("/d:{}", self.domain));
        }
        let pw = password.unwrap_or(&self.password);
        if !pw.is_empty() {
            args.push(format!("/p:{}", if mask_secrets { "****" } else { pw }));
        } else if mask_secrets && has_saved_password {
            args.push("/p:****".into());
        }
        if self.admin_console {
            args.push("/admin".into());
        }
        if self.auto_reconnect {
            args.push("+auto-reconnect".into());
            if self.auto_reconnect_retries > 0 {
                args.push(format!("/auto-reconnect-max-retries:{}", self.auto_reconnect_retries));
            }
        }
        if self.timeout_ms > 0 {
            args.push(format!("/timeout:{}", self.timeout_ms));
        }
        if !self.remote_app.trim().is_empty() {
            let mut app = format!("program:{}", self.remote_app.trim());
            if !self.remote_app_args.trim().is_empty() {
                app.push_str(&format!(",cmd:{}", self.remote_app_args.trim()));
            }
            args.push(format!("/app:{app}"));
        }

        // Display
        if self.fullscreen {
            args.push("/f".into());
        } else if self.workarea {
            args.push("+workarea".into());
        } else if self.width > 0 && self.height > 0 {
            args.push(format!("/size:{}x{}", self.width, self.height));
        }
        if !self.fullscreen && !self.decorations {
            args.push("-decorations".into());
        }
        if self.multimon {
            args.push("/multimon".into());
        }
        if self.span {
            args.push("+span".into());
        }
        if !self.monitors.trim().is_empty() {
            let cleaned: String = self
                .monitors
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(",");
            if !cleaned.is_empty() {
                args.push(format!("/monitors:{cleaned}"));
            }
        }
        // FreeRDP rejects smart-sizing together with dynamic-resolution.
        if self.smart_sizing {
            args.push("/smart-sizing".into());
            args.push("-dynamic-resolution".into());
        } else {
            flag(&mut args, self.dynamic_resolution, "dynamic-resolution");
        }
        if self.scale > 0 {
            if matches!(self.scale, 100 | 140 | 180) {
                args.push(format!("/scale:{}", self.scale));
            } else {
                // FreeRDP 3 supports 100..500% via /scale-desktop (e.g. 125, 150, 200%)
                args.push(format!("/scale-desktop:{}", self.scale.clamp(100, 500)));
            }
        }
        if self.bpp > 0 {
            args.push(format!("/bpp:{}", self.bpp));
        }
        #[cfg(not(target_os = "macos"))]
        if self.floatbar {
            args.push("/floatbar:sticky:off,default:visible,show:always".into());
        }
        if !self.grab_keyboard {
            args.push("-grab-keyboard".into());
        }
        if self.defer_alt {
            args.push("+defer-alt".into());
        }
        if self.prevent_session_lock > 0 {
            args.push(format!("/prevent-session-lock:{}", self.prevent_session_lock));
        }

        // Audio & devices
        match self.effective_audio_mode() {
            "redirect" => {
                args.push("/audio-mode:0".into());
                args.push("/sound".into());
            }
            "server" => {
                args.push("/audio-mode:1".into());
            }
            _ => {
                args.push("/audio-mode:2".into());
            }
        }
        if self.microphone {
            args.push("/microphone".into());
        }
        flag(&mut args, self.clipboard, "clipboard");
        if self.printers {
            args.push("/printer".into());
        }
        if self.smartcard {
            args.push("/smartcard".into());
        }
        if self.ssh_agent {
            args.push("+ssh-agent".into());
        }
        flag(&mut args, self.home_drive, "home-drive");
        if self.hotplug_drives {
            args.push("/drive:hotplug,*".into());
        }
        for d in &self.drives {
            if !d.path.is_empty() {
                let name = if d.name.is_empty() { "share" } else { &d.name };
                args.push(format!("/drive:{},{}", name, d.path));
            }
        }

        // Performance
        if !self.network_type.is_empty() {
            args.push(format!("/network:{}", self.network_type));
        }
        if !self.gfx.is_empty() {
            args.push(format!("/gfx:{}", self.gfx));
        }
        if !self.gdi.is_empty() {
            args.push(format!("/gdi:{}", self.gdi));
        }
        if self.video {
            args.push("+video".into());
        }
        flag(&mut args, self.compression, "compression");
        flag(&mut args, self.fonts, "fonts");
        flag(&mut args, self.wallpaper, "wallpaper");
        flag(&mut args, self.themes, "themes");
        flag(&mut args, self.aero, "aero");
        flag(&mut args, self.window_drag, "window-drag");
        flag(&mut args, self.menu_anims, "menu-anims");

        // Security
        if !self.security.is_empty() {
            args.push(format!("/sec:{}", self.security));
        }
        if self.restricted_admin {
            args.push("+restricted-admin".into());
        }
        {
            let mut cert_parts: Vec<String> = Vec::new();
            let policy = if self.cert_policy.is_empty() {
                "tofu"
            } else {
                self.cert_policy.as_str()
            };
            cert_parts.push(policy.to_string());
            if !self.cert_name.trim().is_empty() {
                cert_parts.push(format!("name:{}", self.cert_name.trim()));
            }
            args.push(format!("/cert:{}", cert_parts.join(",")));
        }

        // Gateway (FreeRDP 3 syntax: /gateway:g:host[:port],u:...,d:...,p:...,type:...)
        if !self.gateway_host.trim().is_empty() {
            let mut gw = format!("g:{}", self.gateway_host.trim());
            if self.gateway_port != 443 && self.gateway_port != 0 {
                gw.push_str(&format!(":{}", self.gateway_port));
            }
            if !self.gateway_user.is_empty() {
                gw.push_str(&format!(",u:{}", self.gateway_user));
            }
            if !self.gateway_domain.is_empty() {
                gw.push_str(&format!(",d:{}", self.gateway_domain));
            }
            let gw_pw = gateway_password.unwrap_or(&self.gateway_password);
            if !gw_pw.is_empty() {
                let p = if mask_secrets { "****" } else { gw_pw };
                gw.push_str(&format!(",p:{}", p));
            } else if mask_secrets && has_saved_gateway_password {
                gw.push_str(",p:****");
            }
            if !self.gateway_type.is_empty() {
                gw.push_str(&format!(",type:{}", self.gateway_type));
            }
            args.push(format!("/gateway:{}", gw));
        }

        // Window title & WM_CLASS
        if !self.name.is_empty() {
            args.push(format!("/t:{}", self.name));
        }
        #[cfg(not(target_os = "macos"))]
        if !self.wm_class.trim().is_empty() {
            args.push(format!("/wm-class:{}", self.wm_class.trim()));
        }

        // Advanced free-form arguments
        if !self.custom_args.trim().is_empty() {
            let extra = shell_words::split(self.custom_args.trim())
                .map_err(|e| format!("Bad custom arguments: {e}"))?;
            if mask_secrets {
                args.extend(extra.into_iter().map(|a| redact_arg(&a)));
            } else {
                args.extend(extra);
            }
        }

        Ok(args)
    }

    /// Parse a standard Microsoft `.rdp` file into a Profile.
    pub fn from_rdp_file(content: &str, fallback_name: &str) -> Result<Profile, String> {
        let mut profile = Profile::default();
        let cleaned = content.strip_prefix('\u{feff}').unwrap_or(content);
        let mut parsed_any = false;

        for raw_line in cleaned.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
                continue;
            }
            let Some((key, rest)) = line.split_once(':') else { continue };
            let Some((_kind, val)) = rest.split_once(':') else { continue };
            let key = key.trim().to_ascii_lowercase();
            let val = val.trim();
            parsed_any = true;

            match key.as_str() {
                "full address" => {
                    if let Some((h, p)) = split_host_port(val) {
                        profile.host = h;
                        if let Some(port) = p {
                            profile.port = port;
                        }
                    }
                }
                "server port" => {
                    if let Ok(p) = val.parse::<u16>() {
                        if p > 0 {
                            profile.port = p;
                        }
                    }
                }
                "username" => {
                    if let Some((dom, user)) = val.split_once('\\') {
                        if profile.domain.is_empty() {
                            profile.domain = dom.to_string();
                        }
                        profile.username = user.to_string();
                    } else {
                        profile.username = val.to_string();
                    }
                }
                "domain" => profile.domain = val.to_string(),
                "administrative session" => profile.admin_console = val == "1",
                "autoreconnection enabled" => profile.auto_reconnect = val == "1",
                "remoteapplicationprogram" => profile.remote_app = val.to_string(),
                "remoteapplicationcmdline" => profile.remote_app_args = val.to_string(),
                "screen mode id" => profile.fullscreen = val == "2",
                "use multimon" => profile.multimon = val == "1",
                "span monitors" => profile.span = val == "1",
                "selectedmonitors" => profile.monitors = val.to_string(),
                "desktopwidth" => {
                    if let Ok(w) = val.parse::<u32>() {
                        profile.width = w;
                    }
                }
                "desktopheight" => {
                    if let Ok(h) = val.parse::<u32>() {
                        profile.height = h;
                    }
                }
                "desktopscalefactor" => {
                    if let Ok(s) = val.parse::<u32>() {
                        profile.scale = s;
                    }
                }
                "smart sizing" => {
                    profile.smart_sizing = val == "1";
                    if profile.smart_sizing {
                        profile.dynamic_resolution = false;
                    }
                }
                "dynamic resolution" => profile.dynamic_resolution = val == "1",
                "session bpp" => {
                    if let Ok(bpp) = val.parse::<u32>() {
                        if matches!(bpp, 8 | 15 | 16 | 24 | 32) {
                            profile.bpp = bpp;
                        }
                    }
                }
                "audiomode" => {
                    match val {
                        "0" => {
                            profile.sound = true;
                            profile.audio_mode = "redirect".into();
                        }
                        "1" => {
                            profile.sound = false;
                            profile.audio_mode = "server".into();
                        }
                        _ => {
                            profile.sound = false;
                            profile.audio_mode = "none".into();
                        }
                    }
                }
                "audiocapturemode" => profile.microphone = val == "1",
                "redirectclipboard" => profile.clipboard = val == "1",
                "redirectprinters" => profile.printers = val == "1",
                "redirectsmartcards" => profile.smartcard = val == "1",
                "compression" => profile.compression = val == "1",
                "allow font smoothing" => profile.fonts = val == "1",
                "disable wallpaper" => profile.wallpaper = val == "0",
                "disable themes" => profile.themes = val == "0",
                "allow desktop composition" => profile.aero = val == "1",
                "disable full window drag" => profile.window_drag = val == "0",
                "disable menu anims" => profile.menu_anims = val == "0",
                "enablecredsspsupport" => {
                    if val == "1" {
                        profile.security = "nla".into();
                    }
                }
                "gatewayhostname" => {
                    if let Some((h, p)) = split_host_port(val) {
                        profile.gateway_host = h;
                        if let Some(port) = p {
                            profile.gateway_port = port;
                        }
                    }
                }
                _ => {}
            }
        }

        if !parsed_any || profile.host.trim().is_empty() {
            return Err("Could not find a valid host (full address:s:...) in that .rdp file".into());
        }

        let name = fallback_name.trim();
        profile.name = if name.is_empty() {
            profile.host.clone()
        } else {
            name.to_string()
        };
        Ok(profile)
    }

    /// Export this profile as a standard Microsoft `.rdp` file (never exports passwords).
    pub fn to_rdp_file(&self) -> String {
        let mut lines: Vec<String> = Vec::new();
        let addr = if self.port != 3389 && self.port != 0 {
            format!("{}:{}", self.host.trim(), self.port)
        } else {
            self.host.trim().to_string()
        };
        lines.push(format!("full address:s:{addr}"));
        if self.port != 3389 && self.port != 0 {
            lines.push(format!("server port:i:{}", self.port));
        }
        if !self.username.is_empty() {
            lines.push(format!("username:s:{}", self.username));
        }
        if !self.domain.is_empty() {
            lines.push(format!("domain:s:{}", self.domain));
        }
        if self.admin_console {
            lines.push("administrative session:i:1".into());
        }
        lines.push(format!("autoreconnection enabled:i:{}", u8::from(self.auto_reconnect)));
        if !self.remote_app.trim().is_empty() {
            lines.push("remoteapplicationmode:i:1".into());
            lines.push(format!("remoteapplicationprogram:s:{}", self.remote_app.trim()));
            if !self.remote_app_args.trim().is_empty() {
                lines.push(format!("remoteapplicationcmdline:s:{}", self.remote_app_args.trim()));
            }
        }
        lines.push(format!("screen mode id:i:{}", if self.fullscreen { 2 } else { 1 }));
        lines.push(format!("use multimon:i:{}", u8::from(self.multimon)));
        if self.span {
            lines.push("span monitors:i:1".into());
        }
        if !self.monitors.trim().is_empty() {
            lines.push(format!("selectedmonitors:s:{}", self.monitors.trim()));
        }
        if self.width > 0 && self.height > 0 {
            lines.push(format!("desktopwidth:i:{}", self.width));
            lines.push(format!("desktopheight:i:{}", self.height));
        }
        if self.scale > 0 {
            lines.push(format!("desktopscalefactor:i:{}", self.scale));
        }
        lines.push(format!("smart sizing:i:{}", u8::from(self.smart_sizing)));
        lines.push(format!("dynamic resolution:i:{}", u8::from(self.dynamic_resolution && !self.smart_sizing)));
        if self.bpp > 0 {
            lines.push(format!("session bpp:i:{}", self.bpp));
        }
        let audio_num = match self.effective_audio_mode() {
            "redirect" => 0,
            "server" => 1,
            _ => 2,
        };
        lines.push(format!("audiomode:i:{audio_num}"));
        lines.push(format!("audiocapturemode:i:{}", u8::from(self.microphone)));
        lines.push(format!("redirectclipboard:i:{}", u8::from(self.clipboard)));
        lines.push(format!("redirectprinters:i:{}", u8::from(self.printers)));
        lines.push(format!("redirectsmartcards:i:{}", u8::from(self.smartcard)));
        lines.push(format!("compression:i:{}", u8::from(self.compression)));
        lines.push(format!("allow font smoothing:i:{}", u8::from(self.fonts)));
        lines.push(format!("disable wallpaper:i:{}", u8::from(!self.wallpaper)));
        lines.push(format!("disable themes:i:{}", u8::from(!self.themes)));
        lines.push(format!("allow desktop composition:i:{}", u8::from(self.aero)));
        lines.push(format!("disable full window drag:i:{}", u8::from(!self.window_drag)));
        lines.push(format!("disable menu anims:i:{}", u8::from(!self.menu_anims)));
        if self.security == "nla" || self.security == "ext" {
            lines.push("enablecredsspsupport:i:1".into());
        }
        if !self.gateway_host.trim().is_empty() {
            let gw = if self.gateway_port != 443 && self.gateway_port != 0 {
                format!("{}:{}", self.gateway_host.trim(), self.gateway_port)
            } else {
                self.gateway_host.trim().to_string()
            };
            lines.push(format!("gatewayhostname:s:{gw}"));
            lines.push("gatewayusagemethod:i:1".into());
        }
        lines.push(String::new());
        lines.join("\r\n")
    }
}

fn split_host_port(raw: &str) -> Option<(String, Option<u16>)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix('[') {
        if let Some((host, after)) = rest.split_once(']') {
            let port = after.strip_prefix(':').and_then(|p| p.parse::<u16>().ok());
            return Some((format!("[{host}]"), port));
        }
    }
    if trimmed.matches(':').count() == 1 {
        if let Some((h, p)) = trimmed.rsplit_once(':') {
            if let Ok(port) = p.parse::<u16>() {
                return Some((h.to_string(), Some(port)));
            }
        }
    }
    Some((trimmed.to_string(), None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_profile_args() {
        let p = Profile {
            name: "Work PC".into(),
            host: "10.0.0.5".into(),
            port: 3390,
            username: "matt".into(),
            domain: "CORP".into(),
            password: "secret".into(),
            fullscreen: true,
            floatbar: true,
            gateway_host: "gw.corp.com".into(),
            gateway_type: "http".into(),
            gateway_user: "matt".into(),
            gateway_password: "gwpass".into(),
            drives: vec![DriveRedirect { name: "dl".into(), path: "/home/matt/Downloads".into() }],
            security: "nla".into(),
            custom_args: "/kbd:layout:0x409".into(),
            ..Default::default()
        };
        let args = p.build_args(None, false).unwrap();
        let joined = args.join(" ");
        assert!(joined.contains("/v:10.0.0.5:3390"));
        assert!(joined.contains("/u:matt"));
        assert!(joined.contains("/d:CORP"));
        assert!(joined.contains("/p:secret"));
        assert!(args.contains(&"/f".to_string()));
        assert!(args.contains(&"+auto-reconnect".to_string()));
        #[cfg(not(target_os = "macos"))]
        assert!(joined.contains("/floatbar:sticky:off,default:visible,show:always"));
        assert!(joined.contains("/drive:dl,/home/matt/Downloads"));
        assert!(joined.contains("/sec:nla"));
        assert!(joined.contains("/gateway:g:gw.corp.com,u:matt,p:gwpass,type:http"));
        assert!(joined.contains("/t:Work PC"));

        // masked preview hides both passwords
        let masked = p.build_args(None, true).unwrap().join(" ");
        assert!(!masked.contains("secret") && !masked.contains("gwpass"));
        assert!(masked.contains("/p:****"));
        assert!(masked.contains(",p:****"));
    }

    #[test]
    fn freerdp3_new_options_emit_correctly() {
        let p = Profile {
            host: "127.0.0.1".into(),
            port: 13389,
            workarea: true,
            decorations: false,
            scale: 150,
            grab_keyboard: false,
            defer_alt: true,
            prevent_session_lock: 180,
            audio_mode: "server".into(),
            ssh_agent: true,
            hotplug_drives: true,
            gdi: "sw".into(),
            video: true,
            security: "aad".into(),
            restricted_admin: true,
            cert_policy: "deny".into(),
            cert_name: "winbox.corp.local".into(),
            monitors: "0, 1".into(),
            span: true,
            timeout_ms: 15000,
            auto_reconnect: true,
            auto_reconnect_retries: 5,
            remote_app: "||calc".into(),
            remote_app_args: "/foo".into(),
            wm_class: "rdp-winbox".into(),
            ..Default::default()
        };
        let args = p.build_args(None, false).unwrap();
        assert!(args.contains(&"+workarea".to_string()));
        assert!(args.contains(&"-decorations".to_string()));
        assert!(args.contains(&"/scale-desktop:150".to_string()));
        assert!(args.contains(&"-grab-keyboard".to_string()));
        assert!(args.contains(&"+defer-alt".to_string()));
        assert!(args.contains(&"/prevent-session-lock:180".to_string()));
        assert!(args.contains(&"/audio-mode:1".to_string()));
        assert!(!args.contains(&"/sound".to_string()));
        assert!(args.contains(&"+ssh-agent".to_string()));
        assert!(args.contains(&"/drive:hotplug,*".to_string()));
        assert!(args.contains(&"/gdi:sw".to_string()));
        assert!(args.contains(&"+video".to_string()));
        assert!(args.contains(&"/sec:aad".to_string()));
        assert!(args.contains(&"+restricted-admin".to_string()));
        assert!(args.contains(&"/cert:deny,name:winbox.corp.local".to_string()));
        assert!(args.contains(&"/monitors:0,1".to_string()));
        assert!(args.contains(&"+span".to_string()));
        assert!(args.contains(&"/timeout:15000".to_string()));
        assert!(args.contains(&"/auto-reconnect-max-retries:5".to_string()));
        assert!(args.contains(&"/app:program:||calc,cmd:/foo".to_string()));
        #[cfg(not(target_os = "macos"))]
        assert!(args.contains(&"/wm-class:rdp-winbox".to_string()));
    }

    #[test]
    fn custom_args_secrets_are_redacted_and_placeholders_work() {
        let p = Profile {
            host: "pc1".into(),
            gateway_host: "gw.example.com".into(),
            custom_args: "/p:leaked /gp:gwleak /gateway:g:x,u:a,p:inline,bearer:tok123".into(),
            ..Default::default()
        };
        let masked = p.build_args_full(None, None, true, true, true).unwrap();
        let joined = masked.join(" ");
        assert!(!joined.contains("leaked"));
        assert!(!joined.contains("gwleak"));
        assert!(!joined.contains("inline"));
        assert!(!joined.contains("tok123"));
        assert!(masked.contains(&"/p:****".to_string()));
        assert!(masked.contains(&"/gp:****".to_string()));
        assert!(joined.contains("/gateway:g:gw.example.com,p:****"));
        assert!(joined.contains("/gateway:g:x,u:a,p:****,bearer:****"));
    }

    #[test]
    fn gateway_password_override_is_used() {
        let p = Profile {
            host: "pc1".into(),
            gateway_host: "gw.example.com".into(),
            gateway_user: "matt".into(),
            ..Default::default()
        };
        let args = p.build_args_full(Some("pw1"), Some("gw1"), false, false, false).unwrap();
        assert!(args.contains(&"/p:pw1".to_string()));
        assert!(args.contains(&"/gateway:g:gw.example.com,u:matt,p:gw1".to_string()));
    }

    #[test]
    fn smart_sizing_overrides_dynamic_resolution() {
        let p = Profile {
            host: "pc1".into(),
            smart_sizing: true,
            dynamic_resolution: true,
            ..Default::default()
        };
        let args = p.build_args(None, false).unwrap();
        assert!(args.contains(&"/smart-sizing".to_string()));
        assert!(args.contains(&"-dynamic-resolution".to_string()));
        assert!(!args.contains(&"+dynamic-resolution".to_string()));
    }

    #[test]
    fn size_is_requested_and_smart_sizing_scales() {
        let p = Profile {
            host: "pc1".into(),
            smart_sizing: true,
            width: 2560,
            height: 1440,
            ..Default::default()
        };
        let args = p.build_args(None, false).unwrap();
        assert!(args.contains(&"/size:2560x1440".to_string()));
        assert!(args.contains(&"/smart-sizing".to_string()));

        // fullscreen wins over an explicit size
        let fs = Profile { fullscreen: true, ..p.clone() };
        let fs_args = fs.build_args(None, false).unwrap();
        assert!(fs_args.contains(&"/f".to_string()));
        assert!(!fs_args.iter().any(|a| a.starts_with("/size")));
    }

    #[test]
    fn minimal_profile_and_overrides() {
        let p = Profile { host: "pc1".into(), ..Default::default() };
        let args = p.build_args(Some("prompted"), false).unwrap();
        assert!(args.contains(&"/v:pc1".to_string()));
        assert!(args.contains(&"/p:prompted".to_string()));
        assert!(args.contains(&"+dynamic-resolution".to_string()));
        assert!(args.contains(&"+clipboard".to_string()));
        assert!(args.contains(&"/audio-mode:0".to_string()));
        assert!(args.contains(&"/sound".to_string()));
        assert!(!args.iter().any(|a| a.starts_with("/gateway")));

        let empty = Profile::default();
        assert!(empty.build_args(None, false).is_err());
    }

    #[test]
    fn rdp_file_import_and_export_roundtrip() {
        let rdp = "\u{feff}full address:s:winbox.corp.local:3391\r\n\
                   username:s:CORP\\matt\r\n\
                   screen mode id:i:2\r\n\
                   use multimon:i:1\r\n\
                   desktopwidth:i:1920\r\n\
                   desktopheight:i:1080\r\n\
                   desktopscalefactor:i:150\r\n\
                   smart sizing:i:1\r\n\
                   audiomode:i:1\r\n\
                   audiocapturemode:i:1\r\n\
                   redirectprinters:i:1\r\n\
                   disable wallpaper:i:1\r\n\
                   gatewayhostname:s:gw.corp.local:8443\r\n";
        let imported = Profile::from_rdp_file(rdp, "Corp Box").unwrap();
        assert_eq!(imported.name, "Corp Box");
        assert_eq!(imported.host, "winbox.corp.local");
        assert_eq!(imported.port, 3391);
        assert_eq!(imported.domain, "CORP");
        assert_eq!(imported.username, "matt");
        assert!(imported.fullscreen);
        assert!(imported.multimon);
        assert_eq!((imported.width, imported.height), (1920, 1080));
        assert_eq!(imported.scale, 150);
        assert!(imported.smart_sizing);
        assert!(!imported.dynamic_resolution);
        assert_eq!(imported.effective_audio_mode(), "server");
        assert!(imported.microphone);
        assert!(imported.printers);
        assert!(!imported.wallpaper);
        assert_eq!(imported.gateway_host, "gw.corp.local");
        assert_eq!(imported.gateway_port, 8443);

        let exported = imported.to_rdp_file();
        assert!(exported.contains("full address:s:winbox.corp.local:3391"));
        assert!(exported.contains("audiomode:i:1"));
        assert!(exported.contains("desktopscalefactor:i:150"));
        assert!(exported.contains("gatewayhostname:s:gw.corp.local:8443"));
        assert!(!exported.contains("password"));
    }
}
