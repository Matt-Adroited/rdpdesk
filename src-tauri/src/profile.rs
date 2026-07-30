use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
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

    // Connection
    pub host: String,
    pub port: u16,
    pub username: String,
    pub domain: String,
    /// Stored in plain text in profiles.json. Leave empty to be asked at launch.
    pub password: String,
    pub admin_console: bool,

    // Display
    pub fullscreen: bool,
    pub multimon: bool,
    pub width: u32,
    pub height: u32,
    pub smart_sizing: bool,
    pub dynamic_resolution: bool,
    pub scale: u32,
    pub bpp: u32,
    /// Hover toolbar at the top edge of the session window (pin, minimize,
    /// fullscreen toggle, disconnect).
    pub floatbar: bool,

    // Audio & devices
    pub sound: bool,
    pub microphone: bool,
    pub clipboard: bool,
    pub printers: bool,
    pub smartcard: bool,
    pub home_drive: bool,
    pub drives: Vec<DriveRedirect>,

    // Performance
    pub network_type: String, // "", auto, modem, broadband, lan
    pub gfx: String,          // "", progressive, RFX, AVC420, AVC444
    pub compression: bool,
    pub fonts: bool,
    pub wallpaper: bool,
    pub themes: bool,
    pub aero: bool,
    pub window_drag: bool,
    pub menu_anims: bool,

    // Security
    pub security: String, // "", rdp, tls, nla, ext
    pub cert_policy: String, // "", ignore, tofu

    // Gateway
    pub gateway_host: String,
    pub gateway_port: u16,
    pub gateway_user: String,
    pub gateway_domain: String,
    pub gateway_password: String,

    // Advanced: raw xfreerdp arguments appended verbatim (shell-style quoting)
    pub custom_args: String,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            group: String::new(),
            host: String::new(),
            port: 3389,
            username: String::new(),
            domain: String::new(),
            password: String::new(),
            admin_console: false,
            fullscreen: false,
            multimon: false,
            width: 0,
            height: 0,
            smart_sizing: false,
            dynamic_resolution: true,
            scale: 0,
            bpp: 0,
            floatbar: false,
            sound: true,
            microphone: false,
            clipboard: true,
            printers: false,
            smartcard: false,
            home_drive: false,
            drives: Vec::new(),
            network_type: String::from("auto"),
            gfx: String::new(),
            compression: true,
            fonts: true,
            wallpaper: true,
            themes: true,
            aero: false,
            window_drag: false,
            menu_anims: false,
            security: String::new(),
            cert_policy: String::from("tofu"),
            gateway_host: String::new(),
            gateway_port: 443,
            gateway_user: String::new(),
            gateway_domain: String::new(),
            gateway_password: String::new(),
            custom_args: String::new(),
        }
    }
}

fn flag(args: &mut Vec<String>, on: bool, name: &str) {
    args.push(format!("{}{}", if on { '+' } else { '-' }, name));
}

impl Profile {
    /// Build the xfreerdp argument list. `password` overrides the stored one
    /// (used for the launch-time prompt). `mask_secrets` replaces passwords
    /// with **** for the command preview.
    pub fn build_args(&self, password: Option<&str>, mask_secrets: bool) -> Result<Vec<String>, String> {
        if self.host.trim().is_empty() {
            return Err("Profile has no host".into());
        }
        let mut args: Vec<String> = Vec::new();

        // Connection
        if self.port != 3389 {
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
        }
        if self.admin_console {
            args.push("/admin".into());
        }

        // Display
        // With smart sizing, width/height size the local *window* and the remote
        // desktop is scaled into it. /size instead asks the server for that
        // desktop size, which servers mirroring a physical screen just ignore.
        let scaled_window = self.smart_sizing && !self.fullscreen && self.width > 0 && self.height > 0;
        if self.fullscreen {
            args.push("/f".into());
        } else if self.width > 0 && self.height > 0 && !scaled_window {
            args.push(format!("/size:{}x{}", self.width, self.height));
        }
        if self.multimon {
            args.push("/multimon".into());
        }
        // FreeRDP rejects the two together: scaling a fixed remote desktop and
        // asking the server to resize it are contradictory. Smart sizing wins.
        if self.smart_sizing {
            if scaled_window {
                args.push(format!("/smart-sizing:{}x{}", self.width, self.height));
            } else {
                args.push("/smart-sizing".into());
            }
            args.push("-dynamic-resolution".into());
        } else {
            flag(&mut args, self.dynamic_resolution, "dynamic-resolution");
        }
        if self.scale > 0 {
            args.push(format!("/scale:{}", self.scale));
        }
        if self.bpp > 0 {
            args.push(format!("/bpp:{}", self.bpp));
        }
        if self.floatbar {
            // visible in both windowed and fullscreen; collapses to a tab
            args.push("/floatbar:sticky:off,default:visible,show:always".into());
        }

        // Audio & devices
        if self.sound {
            args.push("/sound".into());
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
        flag(&mut args, self.home_drive, "home-drive");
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
        if !self.cert_policy.is_empty() {
            args.push(format!("/cert:{}", self.cert_policy));
        }

        // Gateway (FreeRDP 3 syntax: /gateway:g:host[:port],u:...,p:...)
        if !self.gateway_host.is_empty() {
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
            if !self.gateway_password.is_empty() {
                let p = if mask_secrets { "****" } else { &self.gateway_password };
                gw.push_str(&format!(",p:{}", p));
            }
            args.push(format!("/gateway:{}", gw));
        }

        // Window title so sessions are identifiable
        if !self.name.is_empty() {
            args.push(format!("/t:{}", self.name));
        }

        // Advanced free-form arguments
        if !self.custom_args.trim().is_empty() {
            let extra = shell_words::split(self.custom_args.trim())
                .map_err(|e| format!("Bad custom arguments: {e}"))?;
            args.extend(extra);
        }

        Ok(args)
    }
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
            gateway_user: "matt".into(),
            gateway_password: "gwpass".into(),
            drives: vec![DriveRedirect { name: "dl".into(), path: "/home/matt/Downloads".into() }],
            security: "nla".into(),
            custom_args: "/kbd:layout:0x409 +auto-reconnect".into(),
            ..Default::default()
        };
        let args = p.build_args(None, false).unwrap();
        let joined = args.join(" ");
        assert!(joined.contains("/v:10.0.0.5:3390"));
        assert!(joined.contains("/u:matt"));
        assert!(joined.contains("/d:CORP"));
        assert!(joined.contains("/p:secret"));
        assert!(args.contains(&"/f".to_string()));
        assert!(joined.contains("/floatbar:sticky:off,default:visible,show:always"));
        assert!(joined.contains("/drive:dl,/home/matt/Downloads"));
        assert!(joined.contains("/sec:nla"));
        assert!(joined.contains("/gateway:g:gw.corp.com,u:matt,p:gwpass"));
        assert!(joined.contains("/t:Work PC"));
        assert!(args.contains(&"+auto-reconnect".to_string()));

        // masked preview hides both passwords
        let masked = p.build_args(None, true).unwrap().join(" ");
        assert!(!masked.contains("secret") && !masked.contains("gwpass"));
        assert!(masked.contains("/p:****"));
    }

    #[test]
    fn smart_sizing_overrides_dynamic_resolution() {
        // both checked in the form: xfreerdp refuses the combination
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
    fn smart_sizing_with_size_sizes_the_window() {
        // width/height must size the local window, not request a desktop size
        let p = Profile {
            host: "pc1".into(),
            smart_sizing: true,
            width: 2560,
            height: 1440,
            ..Default::default()
        };
        let args = p.build_args(None, false).unwrap();
        assert!(args.contains(&"/smart-sizing:2560x1440".to_string()));
        assert!(!args.iter().any(|a| a.starts_with("/size")));

        // fullscreen still wins, and plain /size applies without smart sizing
        let fs = Profile { fullscreen: true, ..p.clone() };
        assert!(fs.build_args(None, false).unwrap().contains(&"/f".to_string()));
        let plain = Profile { smart_sizing: false, ..p.clone() };
        assert!(plain.build_args(None, false).unwrap().contains(&"/size:2560x1440".to_string()));
    }

    #[test]
    fn minimal_profile_and_overrides() {
        let p = Profile { host: "pc1".into(), ..Default::default() };
        let args = p.build_args(Some("prompted"), false).unwrap();
        assert!(args.contains(&"/v:pc1".to_string()));
        assert!(args.contains(&"/p:prompted".to_string()));
        assert!(args.contains(&"+dynamic-resolution".to_string()));
        assert!(args.contains(&"+clipboard".to_string()));
        assert!(!args.iter().any(|a| a.starts_with("/gateway")));

        let empty = Profile::default();
        assert!(empty.build_args(None, false).is_err());
    }
}
