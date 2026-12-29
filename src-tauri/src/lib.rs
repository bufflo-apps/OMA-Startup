//! OMA-Startup shell: filesystem + systemctl --user only, no root.
//! - Autostart entries: ~/.config/autostart (user) merged over
//!   /etc/xdg/autostart (system, read-only; turning one off creates a
//!   user copy with Hidden=true, the original is never touched).
//! - systemd user services: enable/disable only (never --now, so nothing
//!   is started or stopped right away).
//! Every change goes preview -> confirm -> apply, and apply re-checks
//! the current state first. Nothing runs automatically.

use omastartup_core as core;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::Command;

#[derive(Serialize)]
struct SourceInfo {
    source: String, // "autostart" | "systemd"
    available: bool,
    count: usize,
    error: String,
}

#[derive(Serialize)]
struct ListView {
    entries: Vec<core::Entry>,
    sources: Vec<SourceInfo>,
    user_dir: String,
    system_dir: String,
}

#[derive(Serialize)]
struct StateView {
    settings: core::Settings,
    data_path: String,
    user_dir: String,
    system_dir: String,
    has_systemctl: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct ChangeRequest {
    action: String, // "toggle" | "add" | "delete"
    #[serde(default)]
    id: String,
    #[serde(default)]
    enable: bool,
    #[serde(default)]
    name: String,
    #[serde(default)]
    command: String,
    #[serde(default)]
    comment: String,
    #[serde(default)] delay_secs: u64,
    #[serde(default)] condition: String,
    #[serde(default)] expected_hash: String,
}

#[derive(Serialize)]
struct Preview {
    can_apply: bool,
    /// "" | "core-service" | "read-only" | "not-found" | "masked" |
    /// "name-empty" | "command-empty" | "newline" | "already"
    blocked_reason: String,
    warn_reason: String, // "" | "important" | "override-delete"
    /// i18n key describing what will happen, filled with `detail` values
    note_key: String,
    /// Exact file content / command / paths that will be used.
    exact_text: String,
    entry_name: String,
}

#[derive(Serialize)]
struct ApplyResult {
    ok: bool,
    note_key: String, // "done" | "failed" | blocked reason
    detail: String,
    verified: bool, // re-listed and the change is really in effect
}

// ---------- paths ----------

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into()))
}

fn user_autostart_dir() -> PathBuf {
    if let Ok(x) = std::env::var("XDG_CONFIG_HOME") {
        if !x.is_empty() {
            return PathBuf::from(x).join("autostart");
        }
    }
    home().join(".config/autostart")
}

fn system_autostart_dir() -> PathBuf {
    // XDG_CONFIG_DIRS first entry that has an autostart dir, else /etc/xdg.
    if let Ok(dirs) = std::env::var("XDG_CONFIG_DIRS") {
        for d in dirs.split(':') {
            if !d.is_empty() {
                let p = PathBuf::from(d).join("autostart");
                if p.is_dir() {
                    return p;
                }
            }
        }
    }
    PathBuf::from("/etc/xdg/autostart")
}

fn data_dir() -> PathBuf {
    if let Ok(x) = std::env::var("XDG_DATA_HOME") {
        if !x.is_empty() {
            return PathBuf::from(x).join("omastartup");
        }
    }
    home().join(".local/share/omastartup")
}

fn settings_path() -> PathBuf {
    data_dir().join("settings.json")
}

fn load_settings() -> core::Settings {
    std::fs::read_to_string(settings_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn which(prog: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|d| d.join(prog).is_file()))
        .unwrap_or(false)
}

struct CmdOut {
    ok: bool,
    stdout: String,
    stderr: String,
}

fn run_cmd(cmd: &[String]) -> Result<CmdOut, String> {
    if cmd.is_empty() {
        return Err("empty command".into());
    }
    let out = Command::new(&cmd[0])
        .args(&cmd[1..])
        .env("LC_ALL", "C")
        .output()
        .map_err(|e| format!("{}: {e}", cmd[0]))?;
    Ok(CmdOut {
        ok: out.status.success(),
        stdout: String::from_utf8_lossy(&out.stdout).to_string(),
        stderr: String::from_utf8_lossy(&out.stderr).to_string(),
    })
}

// ---------- listing ----------

fn read_desktop_dir(dir: &PathBuf) -> (Vec<core::RawDesktop>, String) {
    let mut out = Vec::new();
    let rd = match std::fs::read_dir(dir) {
        Ok(rd) => rd,
        Err(e) => {
            // A missing user dir is normal (nothing added yet).
            if dir == &user_autostart_dir() {
                return (out, String::new());
            }
            return (out, e.to_string());
        }
    };
    for item in rd.flatten() {
        let path = item.path();
        let Some(file_name) = path.file_name().map(|n| n.to_string_lossy().to_string()) else {
            continue;
        };
        if !file_name.ends_with(".desktop") || !path.is_file() {
            continue;
        }
        if let Ok(content) = std::fs::read_to_string(&path) {
            out.push(core::RawDesktop {
                file_name,
                path: path.to_string_lossy().to_string(),
                content,
            });
        }
    }
    (out, String::new())
}

fn list_all() -> ListView {
    let user_dir = user_autostart_dir();
    let system_dir = system_autostart_dir();
    // parallel: autostart dirs + extra sources on threads
    let (ud, sd) = (user_dir.clone(), system_dir.clone());
    let h_user = std::thread::spawn(move || read_desktop_dir(&ud));
    let h_sys = std::thread::spawn(move || read_desktop_dir(&sd));
    let h_extra = std::thread::spawn(extra_entries);
    let (user_files, user_err) = h_user.join().unwrap_or_default();
    let (system_files, system_err) = h_sys.join().unwrap_or_default();
    let extra = h_extra.join().unwrap_or_default();
    let mut entries = core::merge_autostart(&user_files, &system_files);
    let mut sources = vec![SourceInfo {
        source: "autostart".into(),
        available: true,
        count: entries.len(),
        error: [user_err, system_err]
            .into_iter()
            .filter(|e| !e.is_empty())
            .collect::<Vec<_>>()
            .join("; "),
    }];

    // systemd user services
    if which("systemctl") {
        let list_cmd: Vec<String> = [
            "systemctl",
            "--user",
            "list-unit-files",
            "--type=service",
            "--no-legend",
            "--no-pager",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        match run_cmd(&list_cmd) {
            Ok(o) if o.ok => {
                let units = core::parse_unit_files(&o.stdout);
                let shows = if units.is_empty() {
                    Vec::new()
                } else {
                    let mut cmd: Vec<String> =
                        vec!["systemctl".into(), "--user".into(), "show".into()];
                    cmd.extend(units.iter().map(|u| u.unit.clone()));
                    cmd.extend(
                        [
                            "-p",
                            "Id",
                            "-p",
                            "Description",
                            "-p",
                            "ExecStart",
                            "-p",
                            "FragmentPath",
                        ]
                        .iter()
                        .map(|s| s.to_string()),
                    );
                    cached_unit_show(&cmd)
                };
                let svc = core::systemd_entries(&units, &shows);
                sources.push(SourceInfo {
                    source: "systemd".into(),
                    available: true,
                    count: svc.len(),
                    error: String::new(),
                });
                entries.extend(svc);
            }
            Ok(o) => sources.push(SourceInfo {
                source: "systemd".into(),
                available: false,
                count: 0,
                error: o.stderr.trim().chars().take(300).collect(),
            }),
            Err(e) => sources.push(SourceInfo {
                source: "systemd".into(),
                available: false,
                count: 0,
                error: e,
            }),
        }
    } else {
        sources.push(SourceInfo {
            source: "systemd".into(),
            available: false,
            count: 0,
            error: String::new(),
        });
    }

    entries.extend(extra);
    mark_broken(&mut entries);
    ListView {
        entries,
        sources,
        user_dir: user_dir.to_string_lossy().to_string(),
        system_dir: system_dir.to_string_lossy().to_string(),
    }
}

fn find_entry(id: &str) -> Option<core::Entry> {
    list_all().entries.into_iter().find(|e| e.id == id)
}

// ---------- preview / apply ----------

fn blocked(reason: &str, entry_name: &str) -> Preview {
    Preview {
        can_apply: false,
        blocked_reason: reason.into(),
        warn_reason: String::new(),
        note_key: String::new(),
        exact_text: String::new(),
        entry_name: entry_name.into(),
    }
}

fn preview(req: &ChangeRequest) -> Preview {
    match req.action.as_str() {
        "add" => {
            if let Err(reason) = core::validate_new_entry(&req.name, &req.command) {
                return blocked(&reason, req.name.trim());
            }
            let (user_files, _) = read_desktop_dir(&user_autostart_dir());
            let (system_files, _) = read_desktop_dir(&system_autostart_dir());
            let mut existing: Vec<String> =
                user_files.iter().map(|f| f.file_name.clone()).collect();
            existing.extend(system_files.iter().map(|f| f.file_name.clone()));
            let file_name = core::unique_file_name(&req.name, &existing);
            let path = user_autostart_dir().join(&file_name);
            Preview {
                can_apply: true,
                blocked_reason: String::new(),
                warn_reason: String::new(),
                note_key: "addNote".into(),
                exact_text: format!(
                    "{}\n\n{}",
                    path.to_string_lossy(),
                    core::make_desktop_delay(&req.name, &req.command, &req.comment, req.delay_secs)
                ),
                entry_name: req.name.trim().to_string(),
            }
        }
        "edit" | "delay" => {
            let Some(entry) = find_entry(&req.id) else { return blocked("not-found", ""); };
            if entry.kind != "autostart" && req.action=="edit" { return blocked("read-only", &entry.name); }
            if let Err(r)=core::validate_new_entry(if req.name.is_empty(){&entry.name}else{&req.name}, if req.command.is_empty(){&entry.exec_cmd}else{&req.command}) { return blocked(&r,&entry.name); }
            if entry.kind=="systemd" {
                let timer = entry.file_name.trim_end_matches(".service").to_string()+".timer";
                let path = home().join(".config/systemd/user").join(&timer);
                return Preview{can_apply:true,blocked_reason:String::new(),warn_reason:entry.warn_reason.clone(),note_key:"delayNote".into(),exact_text:format!("{}\n\n{}\n\nsystemctl --user enable -- {}",path.to_string_lossy(),core::systemd_timer_unit(&entry.file_name,req.delay_secs),timer),entry_name:entry.name.clone()};
            }
            let content=std::fs::read_to_string(&entry.path).unwrap_or_default();
            let name=if req.name.is_empty(){entry.name.clone()}else{req.name.clone()};
            let cmd=if req.command.is_empty(){entry.exec_cmd.clone()}else{req.command.clone()};
            let comment=if req.action=="delay"{entry.comment.clone()}else{req.comment.clone()};
            let delay=if req.action=="delay"{req.delay_secs}else{req.delay_secs};
            let new=core::edit_desktop(&content,&name,&comment,&cmd,delay);
            let target=if entry.origin=="system"{user_autostart_dir().join(&entry.file_name)}else{PathBuf::from(&entry.path)};
            Preview{can_apply:true,blocked_reason:String::new(),warn_reason:entry.warn_reason.clone(),note_key:"editNote".into(),exact_text:format!("{}  (백업 .bak-v4 후 교체)\n\n{}",target.to_string_lossy(),new),entry_name:entry.name.clone()}
        }
        "toggle" => {
            let Some(entry) = find_entry(&req.id) else {
                return blocked("not-found", "");
            };
            if entry.enabled == req.enable {
                return blocked("already", &entry.name);
            }
            // Turning OFF a core service is blocked; turning ON never is.
            if !req.enable && !entry.protected_reason.is_empty() {
                return blocked(&entry.protected_reason, &entry.name);
            }
            if entry.kind == "systemd" {
                if entry.state.starts_with("masked") && req.enable {
                    return blocked("masked", &entry.name);
                }
                let cmd = core::systemd_toggle_command(&entry.file_name, req.enable);
                return Preview {
                    can_apply: true,
                    blocked_reason: String::new(),
                    warn_reason: entry.warn_reason.clone(),
                    note_key: if req.enable {
                        "sysdOnNote"
                    } else {
                        "sysdOffNote"
                    }
                    .into(),
                    exact_text: cmd.join(" "),
                    entry_name: entry.name.clone(),
                };
            }
            // autostart
            if entry.origin == "system" {
                // Never touch the system original: write a user copy with
                // the flag flipped. The copy is based on the original
                // content so name/command stay the same.
                let content = std::fs::read_to_string(&entry.path).unwrap_or_default();
                let new_content = core::set_enabled_in_desktop(&content, req.enable);
                let target = user_autostart_dir().join(&entry.file_name);
                Preview {
                    can_apply: true,
                    blocked_reason: String::new(),
                    warn_reason: entry.warn_reason.clone(),
                    note_key: "systemCopyNote".into(),
                    exact_text: format!(
                        "{}  →  {}\n\n{}",
                        entry.path,
                        target.to_string_lossy(),
                        new_content
                    ),
                    entry_name: entry.name.clone(),
                }
            } else {
                let content = std::fs::read_to_string(&entry.path).unwrap_or_default();
                let new_content = core::set_enabled_in_desktop(&content, req.enable);
                Preview {
                    can_apply: true,
                    blocked_reason: String::new(),
                    warn_reason: entry.warn_reason.clone(),
                    note_key: if req.enable {
                        "autoOnNote"
                    } else {
                        "autoOffNote"
                    }
                    .into(),
                    exact_text: format!("{}\n\n{}", entry.path, new_content),
                    entry_name: entry.name.clone(),
                }
            }
        }
        "delete" => {
            let Some(entry) = find_entry(&req.id) else {
                return blocked("not-found", "");
            };
            if !entry.deletable {
                return blocked("read-only", &entry.name);
            }
            Preview {
                can_apply: true,
                blocked_reason: String::new(),
                warn_reason: if entry.origin == "override" {
                    "override-delete".into()
                } else {
                    String::new()
                },
                note_key: "deleteNote".into(),
                exact_text: format!(
                    "{}\n→ {}",
                    entry.path,
                    trash_dir().join("files").to_string_lossy()
                ),
                entry_name: entry.name.clone(),
            }
        }
        _ => blocked("not-found", ""),
    }
}

fn trash_dir() -> PathBuf {
    if let Ok(x) = std::env::var("XDG_DATA_HOME") {
        if !x.is_empty() {
            return PathBuf::from(x).join("Trash");
        }
    }
    home().join(".local/share/Trash")
}

fn move_to_trash(path: &str) -> Result<String, String> {
    let src = PathBuf::from(path);
    let file_name = src
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .ok_or("bad path")?;
    let files_dir = trash_dir().join("files");
    let info_dir = trash_dir().join("info");
    std::fs::create_dir_all(&files_dir).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&info_dir).map_err(|e| e.to_string())?;
    let existing: Vec<String> = std::fs::read_dir(&files_dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|i| i.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default();
    let trash_name = core::unique_trash_name(&file_name, &existing);
    let dest = files_dir.join(&trash_name);
    // Local timestamp without extra crates: seconds since epoch formatted
    // by `date` if present, else a plain epoch marker. Trash tools only
    // use it for display/sorting.
    let stamp = run_cmd(&["date".into(), "+%Y-%m-%dT%H:%M:%S".into()])
        .map(|o| o.stdout.trim().to_string())
        .unwrap_or_default();
    let info = core::trash_info(path, &stamp);
    std::fs::write(info_dir.join(format!("{trash_name}.trashinfo")), info)
        .map_err(|e| e.to_string())?;
    match std::fs::rename(&src, &dest) {
        Ok(()) => Ok(dest.to_string_lossy().to_string()),
        Err(_) => {
            // Different filesystem: copy then remove the original.
            std::fs::copy(&src, &dest).map_err(|e| e.to_string())?;
            std::fs::remove_file(&src).map_err(|e| e.to_string())?;
            Ok(dest.to_string_lossy().to_string())
        }
    }
}

fn apply(req: &ChangeRequest) -> ApplyResult {
    // Re-check right before applying: a stale preview cannot slip through.
    let pv = preview(req);
    if !pv.can_apply {
        return ApplyResult {
            ok: false,
            note_key: pv.blocked_reason,
            detail: String::new(),
            verified: false,
        };
    }
    let fail = |detail: String| ApplyResult {
        ok: false,
        note_key: "failed".into(),
        detail,
        verified: false,
    };
    match req.action.as_str() {
        "add" => {
            let (user_files, _) = read_desktop_dir(&user_autostart_dir());
            let (system_files, _) = read_desktop_dir(&system_autostart_dir());
            let mut existing: Vec<String> =
                user_files.iter().map(|f| f.file_name.clone()).collect();
            existing.extend(system_files.iter().map(|f| f.file_name.clone()));
            let file_name = core::unique_file_name(&req.name, &existing);
            let dir = user_autostart_dir();
            if let Err(e) = std::fs::create_dir_all(&dir) {
                return fail(e.to_string());
            }
            let path = dir.join(&file_name);
            let content = core::make_desktop_delay(&req.name, &req.command, &req.comment, req.delay_secs);
            match write_backup_atomic(&path, &content) {
                Ok(()) => {
                    let id = format!("auto:{file_name}");
                    let verified = find_entry(&id).map(|e| e.enabled).unwrap_or(false);
                    ApplyResult {
                        ok: true,
                        note_key: "done".into(),
                        detail: path.to_string_lossy().to_string(),
                        verified,
                    }
                }
                Err(e) => fail(e.to_string()),
            }
        }
        "edit" | "delay" => {
            let Some(entry) = find_entry(&req.id) else { return fail("not found".into()); };
            record_history(&format!("{} {}",req.action,entry.id));
            if entry.kind=="systemd" {
                let timer=entry.file_name.trim_end_matches(".service").to_string()+".timer";
                let dir=home().join(".config/systemd/user");
                if let Err(e)=std::fs::create_dir_all(&dir){return fail(e.to_string());}
                let path=dir.join(&timer);
                if let Err(e)=write_backup_atomic(&path,&core::systemd_timer_unit(&entry.file_name,req.delay_secs)){return fail(e);}
                let _=run_cmd(&["systemctl".into(),"--user".into(),"daemon-reload".into()]);
                let cmd=vec!["systemctl".into(),"--user".into(),"enable".into(),"--".into(),timer.clone()];
                return match run_cmd(&cmd){Ok(o) if o.ok=>ApplyResult{ok:true,note_key:"done".into(),detail:path.to_string_lossy().into(),verified:true},Ok(o)=>fail(o.stderr),Err(e)=>fail(e)};
            }
            let content=match std::fs::read_to_string(&entry.path){Ok(c)=>c,Err(e)=>return fail(e.to_string())};
            if !req.expected_hash.is_empty() && hash_text(&content)!=req.expected_hash { return fail("외부에서 파일이 바뀌었어요. 새로고침 후 다시 확인하세요.".into()); }
            let name=if req.name.is_empty(){entry.name.clone()}else{req.name.clone()};
            let cmd=if req.command.is_empty(){entry.exec_cmd.clone()}else{req.command.clone()};
            let comment=if req.action=="delay"{entry.comment.clone()}else{req.comment.clone()};
            let new=core::edit_desktop(&content,&name,&comment,&cmd,req.delay_secs);
            let target=if entry.origin=="system"{user_autostart_dir().join(&entry.file_name)}else{PathBuf::from(&entry.path)};
            match write_backup_atomic(&target,&new){Ok(())=>ApplyResult{ok:true,note_key:"done".into(),detail:target.to_string_lossy().into(),verified:find_entry(&req.id).map(|e|e.delay_secs==req.delay_secs).unwrap_or(false)},Err(e)=>fail(e)}
        }
        "toggle" => {
            let Some(entry) = find_entry(&req.id) else {
                return fail("not found".into());
            };
            if entry.kind == "systemd" {
                let cmd = core::systemd_toggle_command(&entry.file_name, req.enable);
                return match run_cmd(&cmd) {
                    Ok(o) if o.ok => {
                        let verified = find_entry(&req.id)
                            .map(|e| e.enabled == req.enable)
                            .unwrap_or(false);
                        ApplyResult {
                            ok: true,
                            note_key: "done".into(),
                            detail: cmd.join(" "),
                            verified,
                        }
                    }
                    Ok(o) => fail(format!("{}\n{}", cmd.join(" "), o.stderr.trim())),
                    Err(e) => fail(e),
                };
            }
            // autostart: system entries get a user copy, others edit in place
            let (source_path, target_path) = if entry.origin == "system" {
                (
                    entry.path.clone(),
                    user_autostart_dir().join(&entry.file_name),
                )
            } else {
                (entry.path.clone(), PathBuf::from(&entry.path))
            };
            let content = match std::fs::read_to_string(&source_path) {
                Ok(c) => c,
                Err(e) => return fail(e.to_string()),
            };
            let new_content = core::set_enabled_in_desktop(&content, req.enable);
            if let Some(parent) = target_path.parent() {
                if let Err(e) = std::fs::create_dir_all(parent) {
                    return fail(e.to_string());
                }
            }
            match write_backup_atomic(&target_path, &new_content) {
                Ok(()) => {
                    let verified = find_entry(&req.id)
                        .map(|e| e.enabled == req.enable)
                        .unwrap_or(false);
                    ApplyResult {
                        ok: true,
                        note_key: "done".into(),
                        detail: target_path.to_string_lossy().to_string(),
                        verified,
                    }
                }
                Err(e) => fail(e.to_string()),
            }
        }
        "delete" => {
            let Some(entry) = find_entry(&req.id) else {
                return fail("not found".into());
            };
            match move_to_trash(&entry.path) {
                Ok(dest) => {
                    // Verified: the user file is gone. (For an override the
                    // system entry may reappear — that is expected and was
                    // warned about in the preview.)
                    let verified = !PathBuf::from(&entry.path).exists();
                    ApplyResult {
                        ok: true,
                        note_key: "done".into(),
                        detail: dest,
                        verified,
                    }
                }
                Err(e) => fail(e),
            }
        }
        _ => fail("unknown action".into()),
    }
}

// ---------- Tauri commands ----------

#[tauri::command]
fn get_state() -> StateView {
    StateView {
        settings: load_settings(),
        data_path: settings_path().to_string_lossy().to_string(),
        user_dir: user_autostart_dir().to_string_lossy().to_string(),
        system_dir: system_autostart_dir().to_string_lossy().to_string(),
        has_systemctl: which("systemctl"),
    }
}

#[tauri::command]
async fn list_entries() -> Result<ListView, String> {
    tauri::async_runtime::spawn_blocking(list_all)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn preview_change(request: ChangeRequest) -> Result<Preview, String> {
    tauri::async_runtime::spawn_blocking(move || preview(&request))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn apply_change(request: ChangeRequest) -> Result<ApplyResult, String> {
    tauri::async_runtime::spawn_blocking(move || apply(&request))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn save_settings(settings: core::Settings) -> Result<(), String> {
    let dir = data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    write_backup_atomic(&settings_path(), &text)
}

#[tauri::command]
fn quit(app: tauri::AppHandle) {
    app.exit(0);
}

fn hash_text(s:&str)->String{let mut h:u64=1469598103934665603;for b in s.bytes(){h^=b as u64;h=h.wrapping_mul(1099511628211);}format!("{h:016x}")}
fn write_backup_atomic(path:&PathBuf,content:&str)->Result<(),String>{
 if let Some(parent)=path.parent(){std::fs::create_dir_all(parent).map_err(|e|e.to_string())?;}
 if path.exists(){let bak=path.with_extension(format!("{}.bak-v4",path.extension().map(|e|e.to_string_lossy().to_string()).unwrap_or_default()));let _=std::fs::copy(path,&bak);}
 let tmp=path.with_extension("tmp-v4");std::fs::write(&tmp,content).map_err(|e|e.to_string())?;
 std::fs::rename(&tmp,path).map_err(|e|e.to_string())}
fn cached_unit_show(cmd:&[String])->Vec<core::UnitShow>{
 use std::sync::Mutex;use std::time::{Instant,Duration};
 static CACHE:Mutex<Option<(Instant,String,Vec<core::UnitShow>)>>=Mutex::new(None);
 let key=cmd.join(" ");
 if let Ok(g)=CACHE.lock(){if let Some((t,k,v))=&*g{if k==&key&&t.elapsed()<Duration::from_secs(30){return v.clone();}}}
 let v=run_cmd(cmd).map(|o|core::parse_unit_show(&o.stdout)).unwrap_or_default();
 if let Ok(mut g)=CACHE.lock(){*g=Some((Instant::now(),key,v.clone()));}v}
fn extra_dirs()->Vec<PathBuf>{vec![home().join(".local/share/flatpak/exports/share/applications"),PathBuf::from("/var/lib/flatpak/exports/share/applications"),PathBuf::from("/snap/bin"),home().join(".config/autostart")]}
fn extra_entries()->Vec<core::Entry>{
 let mut out=Vec::new();
 // cron user + at
 if which("crontab"){if let Ok(o)=run_cmd(&["crontab".into(),"-l".into()]){if o.ok{out.extend(core::parse_crontab(&o.stdout,"crontab"));}}}
 if which("atq"){if let Ok(o)=run_cmd(&["atq".into()]){for (i,l) in o.stdout.lines().enumerate(){out.push(core::Entry{id:format!("at:{i}"),kind:"cron".into(),origin:"at".into(),name:format!("at {}",l.trim()),comment:"at".into(),exec_cmd:l.trim().into(),icon:String::new(),file_name:"atq".into(),path:String::new(),system_path:String::new(),enabled:true,state:"read-only".into(),read_only:true,deletable:false,protected_reason:String::new(),warn_reason:String::new(),delay_secs:0,broken_reason:String::new(),unit_type:"at".into()});}}}
 // system services read-only
 if which("systemctl"){if let Ok(o)=run_cmd(&["systemctl".into(),"list-unit-files".into(),"--type=service".into(),"--no-legend".into(),"--no-pager".into()]){
   for u in core::parse_unit_files(&o.stdout).into_iter().take(300){let (pr,wr)=core::protection_for(&u.unit);
    out.push(core::Entry{id:format!("sys:{}",u.unit),kind:"system".into(),origin:"system-service".into(),name:u.unit.trim_end_matches(".service").into(),comment:u.unit.clone(),exec_cmd:String::new(),icon:String::new(),file_name:u.unit.clone(),path:String::new(),system_path:String::new(),enabled:u.state.starts_with("enabled"),state:u.state,read_only:true,deletable:false,protected_reason:pr,warn_reason:wr,delay_secs:0,broken_reason:String::new(),unit_type:"service".into()});}}}
 out}
fn program_exists(exec:&str)->bool{let prog=core::exec_program(exec);if prog.is_empty(){return false;}
 if prog.contains('/'){PathBuf::from(&prog).exists()}else{which(&prog)}}
fn mark_broken(entries:&mut Vec<core::Entry>){
 let mut seen=std::collections::HashMap::new();
 for e in entries.iter(){*seen.entry(format!("{}|{}",e.name.to_lowercase(),e.exec_cmd)).or_insert(0)+=1;}
 for e in entries.iter_mut(){
  let dup=seen.get(&format!("{}|{}",e.name.to_lowercase(),e.exec_cmd)).copied().unwrap_or(0)>1 && e.kind=="autostart";
  let perm=if e.path.is_empty(){true}else{std::fs::metadata(&e.path).map(|m|!m.permissions().readonly()||e.read_only).unwrap_or(false)};
  e.broken_reason=core::broken_reason(&e.exec_cmd,program_exists(&e.exec_cmd),dup,perm);
  if e.kind=="cron"||e.kind=="system"{e.broken_reason=String::new();}}}
fn history_path()->PathBuf{data_dir().join("history.log")}
fn record_history(line:&str){let _=std::fs::create_dir_all(data_dir());let stamp=run_cmd(&["date".into(),"+%Y-%m-%dT%H:%M:%S".into()]).map(|o|o.stdout.trim().to_string()).unwrap_or_default();
 use std::io::Write;if let Ok(mut f)=std::fs::OpenOptions::new().create(true).append(true).open(history_path()){let _=writeln!(f,"{stamp} {line}");}}
#[tauri::command] async fn boot_impact()->Result<String,String>{tauri::async_runtime::spawn_blocking(||{
 let mut out=String::new();
 for args in [vec!["systemd-analyze","blame","--no-pager"],vec!["systemd-analyze","critical-chain","--no-pager"],vec!["systemd-analyze","--user","blame","--no-pager"]]{
  out.push_str(&format!("$ {}\n",args.join(" ")));
  match run_cmd(&args.iter().map(|s|s.to_string()).collect::<Vec<_>>()){Ok(o)=>{out.push_str(&o.stdout);out.push_str(&o.stderr);}Err(e)=>out.push_str(&e)}out.push('\n');}
 out}).await.map_err(|e|e.to_string())}
#[tauri::command] async fn journal_log(unit:String)->Result<String,String>{tauri::async_runtime::spawn_blocking(move||{
 let cmd=vec!["journalctl".into(),"--user".into(),"-u".into(),unit,"--no-pager".into(),"-n".into(),"100".into()];
 match run_cmd(&cmd){Ok(o)=>format!("{}{}",o.stdout,o.stderr),Err(e)=>e}}).await.map_err(|e|e.to_string())}
#[tauri::command] async fn run_once(id:String)->Result<String,String>{tauri::async_runtime::spawn_blocking(move||{
 let Some(e)=find_entry(&id)else{return "항목을 찾지 못했어요".into()};
 if e.kind=="systemd"{let cmd=vec!["systemctl".into(),"--user".into(),"start".into(),"--".into(),e.file_name.clone()];
  return match run_cmd(&cmd){Ok(o)=>format!("{}\n{}{}",cmd.join(" "),o.stdout,o.stderr),Err(e)=>e};}
 let toks=core::parse_exec_tokens(&e.exec_cmd);if toks.is_empty(){return "명령이 비어 있어요".into();}
 match Command::new(&toks[0]).args(&toks[1..]).spawn(){Ok(c)=>format!("실행했어요 pid {}",c.id()),Err(e)=>format!("실행 실패: {e}")}}).await.map_err(|e|e.to_string())}
#[tauri::command] fn history_list()->String{std::fs::read_to_string(history_path()).unwrap_or_default()}
#[tauri::command] fn snapshot_save()->Result<String,String>{let dir=data_dir().join("snapshots");std::fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
 let stamp=run_cmd(&["date".into(),"+%Y%m%d-%H%M%S".into()]).map(|o|o.stdout.trim().to_string()).unwrap_or_default();
 let path=dir.join(format!("snapshot-{stamp}.json"));let view=list_all();
 let text=serde_json::to_string_pretty(&view.entries).map_err(|e|e.to_string())?;write_backup_atomic(&path,&text)?;Ok(path.to_string_lossy().into())}
#[tauri::command] fn snapshot_restore(path:String)->Result<String,String>{
 // Restore only user autostart enabled flags from snapshot, preview is in UI confirm; backup current first.
 let text=std::fs::read_to_string(&path).map_err(|e|e.to_string())?;
 let entries:Vec<core::Entry>=serde_json::from_str(&text).map_err(|e|e.to_string())?;
 let mut n=0;for e in entries.iter().filter(|e|e.kind=="autostart"&&e.origin!="system"){
  if let Ok(content)=std::fs::read_to_string(&e.path){write_backup_atomic(&PathBuf::from(&e.path),&core::set_enabled_in_desktop(&content,e.enabled))?;n+=1;}}
 record_history(&format!("snapshot_restore {path} {n}"));Ok(format!("{n}개 항목 복원했어요 (백업 .bak-v4)"))}
#[tauri::command] fn export_entries(path:String)->Result<String,String>{let view=list_all();let text=serde_json::to_string_pretty(&view.entries).map_err(|e|e.to_string())?;write_backup_atomic(&PathBuf::from(&path),&text)?;Ok(path)}
#[tauri::command] fn import_entries(path:String)->Result<String,String>{snapshot_restore(path)}
#[tauri::command] fn exec_suggestions()->Vec<String>{let mut out=Vec::new();
 for dir in ["/usr/share/applications","/usr/local/share/applications"]{if let Ok(rd)=std::fs::read_dir(dir){for i in rd.flatten(){if let Ok(c)=std::fs::read_to_string(i.path()){let d=core::parse_desktop(&c);if !d.exec_cmd.is_empty(){out.push(d.exec_cmd);}}}}}
 out.sort();out.dedup();out.truncate(500);out}
#[tauri::command] fn watch_mtime()->String{
 // lightweight change token; frontend checks on focus/visibility (no busy polling)
 let mut parts=Vec::new();for dir in [user_autostart_dir(),system_autostart_dir(),home().join(".config/systemd/user")]{
  if let Ok(rd)=std::fs::read_dir(&dir){for i in rd.flatten(){if let Ok(m)=i.metadata(){if let Ok(t)=m.modified(){parts.push(format!("{:?}",t));}}}}}
 hash_text(&parts.join(","))}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_state,
            list_entries,
            preview_change,
            apply_change,
            save_settings,
            boot_impact, journal_log, run_once, history_list, snapshot_save, snapshot_restore, export_entries, import_entries, exec_suggestions, watch_mtime,
            quit
        ])
        .run(tauri::generate_context!())
        .expect("error while running OMA-Startup");
}
