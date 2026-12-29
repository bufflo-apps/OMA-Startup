//! OMA-Startup core: pure logic only, no filesystem / process access.
//! - XDG autostart .desktop parsing and Hidden=true toggling
//! - merging user (~/.config/autostart) over system (/etc/xdg/autostart)
//! - systemd --user unit list / show parsing
//! - protection rules for core services that must not be turned off here

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_lang")]
    pub lang: String,
    #[serde(default)]
    pub only_enabled: bool,
    #[serde(default)] pub favorites: Vec<String>,
    #[serde(default)] pub notes: BTreeMap<String,String>,
    #[serde(default)] pub tags: BTreeMap<String,String>,
    #[serde(default)] pub profiles: BTreeMap<String, Vec<String>>,
}
fn default_theme() -> String {
    "caramel".into()
}
fn default_lang() -> String {
    "en".into()
}
impl Default for Settings {
    fn default() -> Self {
        Settings {
            theme: default_theme(),
            lang: default_lang(),
            only_enabled: false,
            favorites: Vec::new(), notes: BTreeMap::new(), tags: BTreeMap::new(), profiles: BTreeMap::new(),
        }
    }
}

/// One row in the list. `kind`: "autostart" | "systemd".
/// `origin` (autostart): "user" | "system" | "override" (user copy shadows system).
/// `origin` (systemd): "systemd-user".
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub id: String, // "auto:<file.desktop>" | "sysd:<unit.service>"
    pub kind: String,
    pub origin: String,
    pub name: String,
    pub comment: String,
    pub exec_cmd: String,
    pub icon: String,
    pub file_name: String,   // autostart file name or unit name
    pub path: String,        // effective file path ("" if unknown)
    pub system_path: String, // shadowed system file for overrides, else ""
    pub enabled: bool,
    pub state: String,   // systemd unit-file state, "" for autostart
    pub read_only: bool, // system autostart original / masked etc.
    pub deletable: bool,
    /// "" | "core-service"  (turning off is blocked)
    pub protected_reason: String,
    /// "" | "important"    (turning off needs the I-understand checkbox)
    pub warn_reason: String,
    #[serde(default)] pub delay_secs: u64,
    #[serde(default)] pub broken_reason: String,
    #[serde(default)] pub unit_type: String,
}

// ---------- .desktop parsing ----------

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DesktopFile {
    pub name: String,
    pub comment: String,
    pub exec_cmd: String,
    pub icon: String,
    pub hidden: bool,
    pub gnome_enabled: Option<bool>,
    pub type_: String,
    pub no_display: bool,
    pub delay_secs: u64,
}

/// Parse the [Desktop Entry] group only. Localized keys (Name[ko]=) are
/// ignored on purpose: the plain Name= is the stable display name here.
pub fn parse_desktop(content: &str) -> DesktopFile {
    let mut d = DesktopFile::default();
    let mut in_entry = false;
    for raw in content.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry || line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim().to_string();
        match key {
            "Name" => d.name = value,
            "Comment" => d.comment = value,
            "Exec" => d.exec_cmd = value,
            "Icon" => d.icon = value,
            "Type" => d.type_ = value,
            "Hidden" => d.hidden = value.eq_ignore_ascii_case("true"),
            "NoDisplay" => d.no_display = value.eq_ignore_ascii_case("true"),
            "X-GNOME-Autostart-Delay" => d.delay_secs = value.parse().unwrap_or(0),
            "X-GNOME-Autostart-enabled" => {
                d.gnome_enabled = Some(!value.eq_ignore_ascii_case("false"))
            }
            _ => {}
        }
    }
    d
}

impl DesktopFile {
    /// Effective on/off at login: Hidden=true or GNOME flag false means off.
    pub fn is_enabled(&self) -> bool {
        !self.hidden && self.gnome_enabled != Some(false)
    }
}

/// Return `content` with the entry turned on/off, touching only the
/// Hidden / X-GNOME-Autostart-enabled keys inside [Desktop Entry].
/// Every other line is kept byte-for-byte. If there is no [Desktop Entry]
/// group, one is appended.
pub fn set_enabled_in_desktop(content: &str, enabled: bool) -> String {
    let hidden_val = if enabled { "false" } else { "true" };
    let gnome_val = if enabled { "true" } else { "false" };
    let mut out: Vec<String> = Vec::new();
    let mut in_entry = false;
    let mut saw_entry = false;
    let mut wrote_hidden = false;
    let mut wrote_gnome = false;
    for raw in content.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            if in_entry {
                // leaving [Desktop Entry]: insert missing keys before next group
                if !wrote_hidden {
                    out.push(format!("Hidden={hidden_val}"));
                    wrote_hidden = true;
                }
                if !wrote_gnome {
                    out.push(format!("X-GNOME-Autostart-enabled={gnome_val}"));
                    wrote_gnome = true;
                }
            }
            in_entry = line == "[Desktop Entry]";
            if in_entry {
                saw_entry = true;
            }
            out.push(raw.to_string());
            continue;
        }
        if in_entry {
            if let Some((key, _)) = line.split_once('=') {
                match key.trim() {
                    "Hidden" => {
                        if !wrote_hidden {
                            out.push(format!("Hidden={hidden_val}"));
                            wrote_hidden = true;
                        }
                        continue; // drop duplicates
                    }
                    "X-GNOME-Autostart-enabled" => {
                        if !wrote_gnome {
                            out.push(format!("X-GNOME-Autostart-enabled={gnome_val}"));
                            wrote_gnome = true;
                        }
                        continue;
                    }
                    _ => {}
                }
            }
        }
        out.push(raw.to_string());
    }
    if !saw_entry {
        if !out.is_empty() && !out.last().map(|l| l.is_empty()).unwrap_or(false) {
            out.push(String::new());
        }
        out.push("[Desktop Entry]".into());
    }
    if !wrote_hidden {
        out.push(format!("Hidden={hidden_val}"));
    }
    if !wrote_gnome {
        out.push(format!("X-GNOME-Autostart-enabled={gnome_val}"));
    }
    let mut s = out.join("\n");
    s.push('\n');
    s
}

/// Build a brand-new autostart .desktop file (Add entry).
pub fn make_desktop(name: &str, command: &str, comment: &str) -> String {
    let mut s = String::from("[Desktop Entry]\nType=Application\n");
    s.push_str(&format!("Name={}\n", name.trim()));
    if !comment.trim().is_empty() {
        s.push_str(&format!("Comment={}\n", comment.trim()));
    }
    s.push_str(&format!("Exec={}\n", command.trim()));
    s.push_str("Icon=application-x-executable\nTerminal=false\n");
    s.push_str("Hidden=false\nX-GNOME-Autostart-enabled=true\n");
    s
}

/// Safe file-name slug for a new entry: lowercase a-z0-9 and '-'.
pub fn slugify(name: &str) -> String {
    let mut slug = String::new();
    let mut last_dash = true; // also trims leading dashes
    for c in name.trim().chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash {
            slug.push('-');
            last_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        slug = "startup-entry".into()
    }
    slug
}

/// Pick a file name that does not collide with existing ones.
pub fn unique_file_name(name: &str, existing: &[String]) -> String {
    let base = slugify(name);
    let mut candidate = format!("{base}.desktop");
    let mut n = 2;
    while existing.iter().any(|e| e.eq_ignore_ascii_case(&candidate)) {
        candidate = format!("{base}-{n}.desktop");
        n += 1;
    }
    candidate
}

pub fn validate_new_entry(name: &str, command: &str) -> Result<(), String> {
    if name.trim().is_empty() {
        return Err("name-empty".into());
    }
    if command.trim().is_empty() {
        return Err("command-empty".into());
    }
    if name.contains(['\n', '\r']) || command.contains(['\n', '\r']) {
        return Err("newline".into());
    }
    Ok(())
}

// ---------- protection rules ----------

/// Services / autostart entries whose disabling can break the login session
/// (sound, portals, keyring, dbus...). Turning these OFF is blocked here.
/// Turning something back ON is never blocked.
const CORE_PATTERNS: &[&str] = &[
    "dbus",
    "systemd-",
    "pipewire",
    "wireplumber",
    "pulseaudio",
    "xdg-desktop-portal",
    "xdg-document-portal",
    "xdg-permission-store",
    "gnome-keyring",
    "at-spi",
    "dconf",
    "gvfs-daemon",
    "polkit",
    "kwalletd",
    "ksecretd","gnome-session","plasma-","startplasma","xfce4-session","lxsession","mate-session","cinnamon-session","budgie","pantheon","sway","hyprland","gdm","sddm","lightdm","accounts-daemon","rtkit","systemd-logind","systemd-udevd","NetworkManager","wpa_supplicant","bluetoothd","udisks2","upowerd","thermald","power-profiles-daemon","fwupd","snapd","flatpak-system-helper",
];

/// Important but sometimes legitimately disabled: warn + I-understand.
const WARN_PATTERNS: &[&str] = &[
    "ibus",
    "fcitx",
    "kime",
    "nm-applet",
    "networkmanager",
    "blueman",
    "bluetooth",
    "snapd",
    "flatpak",
    "ssh-agent",
    "gpg-agent",
    "evolution",
    "tracker",
    "baloo",
    "akonadi",
    "kded",
    "plasmashell",
    "kwin",
    "gnome-shell",
    "mutter",
    "xfce4-session",
    "kscreen",
    "powerdevil",
    "upower",
    "udisks",
    "colord",
    "geoclue",
    "spice-vdagent",
    "qemu-guest",
];

fn matches_any(haystack: &str, patterns: &[&str]) -> bool {
    let h = haystack.to_ascii_lowercase();
    patterns.iter().any(|p| h.contains(p))
}

/// (protected_reason, warn_reason) for a unit name or autostart file/name/exec.
pub fn protection_for(id_text: &str) -> (String, String) {
    if matches_any(id_text, CORE_PATTERNS) {
        ("core-service".into(), String::new())
    } else if matches_any(id_text, WARN_PATTERNS) {
        (String::new(), "important".into())
    } else {
        (String::new(), String::new())
    }
}

// ---------- merging autostart dirs ----------

pub struct RawDesktop {
    pub file_name: String,
    pub path: String,
    pub content: String,
}

/// Merge user + system autostart files into the effective list.
/// A user file with the same name shadows the system one (XDG rule) and is
/// shown once as origin="override"; the system original is never touched.
pub fn merge_autostart(user: &[RawDesktop], system: &[RawDesktop]) -> Vec<Entry> {
    let mut by_name: BTreeMap<String, Entry> = BTreeMap::new();
    for raw in system {
        by_name.insert(raw.file_name.clone(), entry_from(raw, "system", ""));
    }
    for raw in user {
        let system_path = by_name
            .get(&raw.file_name)
            .map(|e| e.path.clone())
            .unwrap_or_default();
        let origin = if system_path.is_empty() {
            "user"
        } else {
            "override"
        };
        by_name.insert(raw.file_name.clone(), entry_from(raw, origin, &system_path));
    }
    let mut entries: Vec<Entry> = by_name.into_values().collect();
    entries.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
    });
    entries
}

fn entry_from(raw: &RawDesktop, origin: &str, system_path: &str) -> Entry {
    let d = parse_desktop(&raw.content);
    let name = if d.name.is_empty() {
        raw.file_name.trim_end_matches(".desktop").to_string()
    } else {
        d.name.clone()
    };
    let (protected_reason, warn_reason) = protection_for(&format!("{} {}", raw.file_name, name));
    let enabled = d.is_enabled();
    Entry {
        id: format!("auto:{}", raw.file_name),
        kind: "autostart".into(),
        origin: origin.into(),
        name,
        comment: d.comment,
        exec_cmd: d.exec_cmd,
        icon: d.icon,
        file_name: raw.file_name.clone(),
        path: raw.path.clone(),
        system_path: system_path.into(),
        enabled,
        state: String::new(),
        read_only: origin == "system",
        deletable: origin != "system",
        protected_reason,
        warn_reason,
        delay_secs: d.delay_secs,
        broken_reason: String::new(),
        unit_type: "autostart".into(),
    }
}

// ---------- systemd --user parsing ----------

#[derive(Debug, Clone, PartialEq)]
pub struct UnitFile {
    pub unit: String,
    pub state: String,
}

/// Parse `systemctl --user list-unit-files --type=service --no-legend`.
/// Lines look like: `pipewire.service enabled enabled` (state, preset).
pub fn parse_unit_files(stdout: &str) -> Vec<UnitFile> {
    let mut out = Vec::new();
    for line in stdout.lines() {
        let mut parts = line.split_whitespace();
        let (Some(unit), Some(state)) = (parts.next(), parts.next()) else {
            continue;
        };
        if !(unit.ends_with(".service") || unit.ends_with(".timer") || unit.ends_with(".socket")) {
            continue;
        }
        // Only states the user can meaningfully turn on/off. static /
        // indirect / generated / transient units cannot be enabled or
        // disabled, so they are not listed (noted in the README).
        if !matches!(
            state,
            "enabled" | "disabled" | "enabled-runtime" | "masked" | "masked-runtime"
        ) {
            continue;
        }
        out.push(UnitFile {
            unit: unit.to_string(),
            state: state.to_string(),
        });
    }
    out
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct UnitShow {
    pub id: String,
    pub description: String,
    pub exec_cmd: String,
    pub fragment_path: String,
}

/// Parse `systemctl --user show a.service b.service -p Id -p Description
/// -p ExecStart -p FragmentPath` output (blocks separated by blank lines).
/// ExecStart looks like:
/// `{ path=/usr/bin/foo ; argv[]=/usr/bin/foo --bar ; ignore_errors=no ; ... }`
pub fn parse_unit_show(stdout: &str) -> Vec<UnitShow> {
    let mut out = Vec::new();
    let mut cur = UnitShow::default();
    let mut have = false;
    let flush = |cur: &mut UnitShow, have: &mut bool, out: &mut Vec<UnitShow>| {
        if *have && !cur.id.is_empty() {
            out.push(std::mem::take(cur));
        } else {
            *cur = UnitShow::default();
        }
        *have = false;
    };
    for line in stdout.lines() {
        if line.trim().is_empty() {
            flush(&mut cur, &mut have, &mut out);
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        have = true;
        match key {
            "Id" => cur.id = value.trim().to_string(),
            "Description" => cur.description = value.trim().to_string(),
            "FragmentPath" => cur.fragment_path = value.trim().to_string(),
            "ExecStart" => cur.exec_cmd = parse_exec_start(value),
            _ => {}
        }
    }
    flush(&mut cur, &mut have, &mut out);
    out
}

pub fn parse_exec_start(value: &str) -> String {
    let v = value.trim();
    if let Some(start) = v.find("argv[]=") {
        let rest = &v[start + "argv[]=".len()..];
        let end = rest.find(" ;").unwrap_or(rest.len());
        return rest[..end].trim().to_string();
    }
    if let Some(start) = v.find("path=") {
        let rest = &v[start + "path=".len()..];
        let end = rest.find([' ', ';']).unwrap_or(rest.len());
        return rest[..end].trim().to_string();
    }
    v.to_string()
}

/// Build list entries from unit-files + show data.
pub fn systemd_entries(units: &[UnitFile], shows: &[UnitShow]) -> Vec<Entry> {
    let show_by_id: BTreeMap<&str, &UnitShow> = shows.iter().map(|s| (s.id.as_str(), s)).collect();
    let mut entries: Vec<Entry> = units
        .iter()
        .map(|u| {
            let show = show_by_id.get(u.unit.as_str());
            let description = show.map(|s| s.description.clone()).unwrap_or_default();
            let name = if description.is_empty() {
                u.unit.trim_end_matches(".service").to_string()
            } else {
                description.clone()
            };
            let (protected_reason, warn_reason) = protection_for(&u.unit);
            Entry {
                id: format!("sysd:{}", u.unit),
                kind: "systemd".into(),
                origin: "systemd-user".into(),
                name,
                comment: u.unit.clone(),
                exec_cmd: show.map(|s| s.exec_cmd.clone()).unwrap_or_default(),
                icon: String::new(),
                file_name: u.unit.clone(),
                path: show.map(|s| s.fragment_path.clone()).unwrap_or_default(),
                system_path: String::new(),
                enabled: matches!(u.state.as_str(), "enabled" | "enabled-runtime"),
                state: u.state.clone(),
                read_only: u.state.starts_with("masked"),
                deletable: false,
                protected_reason,
                warn_reason,
                delay_secs: 0,
                broken_reason: String::new(),
                unit_type: u.unit.rsplit('.').next().unwrap_or("service").to_string(),
            }
        })
        .collect();
    entries.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
    });
    entries
}

/// Exact command shown in the preview for a systemd toggle.
/// Note: no --now. This only changes login behaviour; nothing is
/// started or stopped right away.
pub fn systemd_toggle_command(unit: &str, enable: bool) -> Vec<String> {
    vec![
        "systemctl".into(),
        "--user".into(),
        if enable {
            "enable".into()
        } else {
            "disable".into()
        },
        unit.into(),
    ]
}

// ---------- trash ----------

/// freedesktop .trashinfo content for moving `original_path` to the trash.
pub fn trash_info(original_path: &str, deletion_date: &str) -> String {
    // Percent-encode the few characters that would break the format.
    let encoded: String = original_path
        .chars()
        .map(|c| match c {
            '%' => "%25".to_string(),
            '\n' => "%0A".to_string(),
            '\r' => "%0D".to_string(),
            _ => c.to_string(),
        })
        .collect();
    format!("[Trash Info]\nPath={encoded}\nDeletionDate={deletion_date}\n")
}

/// Pick a trash file name that does not collide (name, name.2, name.3...).
pub fn unique_trash_name(file_name: &str, existing: &[String]) -> String {
    if !existing.iter().any(|e| e == file_name) {
        return file_name.to_string();
    }
    let mut n = 2;
    loop {
        let candidate = format!("{file_name}.{n}");
        if !existing.iter().any(|e| e == &candidate) {
            return candidate;
        }
        n += 1;
    }
}

// ---------- v4: edit / delay / exec parsing / diagnostics ----------
pub fn set_key_in_desktop(content:&str,key:&str,value:Option<&str>)->String{
 let mut out=Vec::new();let mut in_entry=false;let mut saw=false;let mut wrote=false;
 for raw in content.lines(){let line=raw.trim();
  if line.starts_with('[')&&line.ends_with(']'){if in_entry&&!wrote{if let Some(v)=value{out.push(format!("{key}={v}"));}wrote=true;}in_entry=line=="[Desktop Entry]";if in_entry{saw=true;}out.push(raw.into());continue;}
  if in_entry{if let Some((k,_))=line.split_once('='){if k.trim()==key{if !wrote{if let Some(v)=value{out.push(format!("{key}={v}"));}wrote=true;}continue;}}}
  out.push(raw.into());}
 if !saw{out.push("[Desktop Entry]".into());}
 if !wrote{if let Some(v)=value{out.push(format!("{key}={v}"));}}
 let mut r=out.join("\n");r.push('\n');r}
pub fn edit_desktop(content:&str,name:&str,comment:&str,command:&str,delay_secs:u64)->String{
 let mut s=set_key_in_desktop(content,"Name",Some(name.trim()));
 s=set_key_in_desktop(&s,"Comment",if comment.trim().is_empty(){None}else{Some(comment.trim())});
 s=set_key_in_desktop(&s,"Exec",Some(command.trim()));
 let d=delay_secs.to_string();s=set_key_in_desktop(&s,"X-GNOME-Autostart-Delay",if delay_secs>0{Some(&d)}else{None});s}
pub fn make_desktop_delay(name:&str,command:&str,comment:&str,delay_secs:u64)->String{
 edit_desktop(&make_desktop(name,command,comment),name,comment,command,delay_secs)}
/// Parse Exec per desktop spec: quotes, escapes, field codes %f %F %u %U %i %c %k %% removed (except %%->%).
pub fn parse_exec_tokens(exec:&str)->Vec<String>{
 let mut toks=Vec::new();let mut cur=String::new();let mut in_q=false;let mut esc=false;let mut has=false;
 let mut chars=exec.chars().peekable();
 while let Some(c)=chars.next(){
  if esc{cur.push(c);esc=false;has=true;continue;}
  if c=='\\'{if in_q{esc=true;}else{esc=true;}continue;}
  if c=='"'{in_q=!in_q;has=true;continue;}
  if c=='%'&&!in_q{if let Some(&n)=chars.peek(){if "fFuUick".contains(n){chars.next();continue;}if n=='%'{chars.next();cur.push('%');has=true;continue;}}}
  if c.is_whitespace()&&!in_q{if has||!cur.is_empty(){toks.push(std::mem::take(&mut cur));has=false;}continue;}
  cur.push(c);has=true;}
 if has||!cur.is_empty(){toks.push(cur);}toks}
pub fn exec_program(exec:&str)->String{
 let toks=parse_exec_tokens(exec);let mut i=0;
 while i<toks.len(){let t=&toks[i];
  if t=="env"||t.ends_with("/env"){i+=1;while i<toks.len()&&(toks[i].contains('=')&&!toks[i].starts_with('/')){i+=1;}continue;}
  if t=="sh"||t=="bash"||t.ends_with("/sh")||t.ends_with("/bash"){return t.clone();}
  return t.clone();}
 String::new()}
pub fn broken_reason(exec:&str,program_exists:bool,duplicate:bool,permission_ok:bool)->String{
 let mut r=Vec::new();if exec.trim().is_empty(){r.push("Exec 없음");}
 else if !program_exists{r.push("실행 파일 없음");}
 if duplicate{r.push("중복 항목");}
 if !permission_ok{r.push("권한 문제");}
 r.join(", ")}
pub fn parse_blame(stdout:&str)->Vec<(u64,String)>{
 stdout.lines().filter_map(|l|{let l=l.trim();let mut parts=l.rsplitn(2,' ');let unit=parts.next()?.trim().to_string();let time=parts.next()?.trim();
  let ms=if let Some(v)=time.strip_suffix("ms"){v.parse::<f64>().ok()? as u64}
   else if let Some(v)=time.strip_suffix('s'){ (v.parse::<f64>().ok()?*1000.0) as u64}
   else if let Some(v)=time.strip_suffix("min"){ (v.parse::<f64>().ok()?*60000.0) as u64}else{return None};
  if unit.is_empty(){None}else{Some((ms,unit))}}).collect()}
pub fn parse_crontab(stdout:&str,source:&str)->Vec<Entry>{
 stdout.lines().enumerate().filter_map(|(i,l)|{let l=l.trim();if l.is_empty()||l.starts_with('#'){return None;}
  let (sched,cmd)=if l.starts_with('@'){let mut p=l.splitn(2,char::is_whitespace);(p.next()?.to_string(),p.next().unwrap_or("").trim().to_string())}
   else{let mut p=l.splitn(6,char::is_whitespace);let f:Vec<_>=p.by_ref().take(5).collect();if f.len()<5{return None;}(f.join(" "),p.next().unwrap_or("").trim().to_string())};
  if cmd.is_empty(){return None;}
  Some(Entry{id:format!("cron:{source}:{i}"),kind:"cron".into(),origin:source.into(),name:format!("cron {sched}"),comment:sched,exec_cmd:cmd,icon:String::new(),file_name:source.into(),path:String::new(),system_path:String::new(),enabled:true,state:"read-only".into(),read_only:true,deletable:false,protected_reason:String::new(),warn_reason:String::new(),delay_secs:0,broken_reason:String::new(),unit_type:"cron".into()})}).collect()}
pub fn systemd_timer_unit(service:&str,delay_secs:u64)->String{
 format!("[Unit]\nDescription=Delayed start for {service}\n\n[Timer]\nOnBootSec={delay_secs}s\nUnit={service}\n\n[Install]\nWantedBy=timers.target\n")}
pub fn conditional_wrapper(condition:&str,command:&str)->String{
 let check=match condition{"ac"=>"[ \"$(cat /sys/class/power_supply/AC*/online 2>/dev/null | head -1)\" = \"1\" ] || exit 0",
  "network"=>"nm-online -q -t 30 || ping -c1 -W5 1.1.1.1 >/dev/null 2>&1 || exit 0",
  "daytime"=>"h=$(date +%H); [ \"$h\" -ge 7 ] && [ \"$h\" -lt 23 ] || exit 0",_=>"true"};
 format!("#!/bin/sh\n# OMA-Startup conditional wrapper ({condition})\n{check}\nexec {command}\n")}
pub fn protection_reason_text(reason:&str)->&'static str{
 match reason{"core-service"=>"로그인 세션 핵심이라 끄면 소리·포털·키링·데스크톱이 깨질 수 있어 차단해요.",
 "important"=>"중요한 세션 요소라 끄면 입력·네트워크·데스크톱에 영향이 있을 수 있어요.",_=>""}}
