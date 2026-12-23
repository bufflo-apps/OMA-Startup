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
    let (user_files, user_err) = read_desktop_dir(&user_dir);
    let (system_files, system_err) = read_desktop_dir(&system_dir);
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
                    run_cmd(&cmd)
                        .map(|o| core::parse_unit_show(&o.stdout))
                        .unwrap_or_default()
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
                    core::make_desktop(&req.name, &req.command, &req.comment)
                ),
                entry_name: req.name.trim().to_string(),
            }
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
            let content = core::make_desktop(&req.name, &req.command, &req.comment);
            match std::fs::write(&path, content) {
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
            match std::fs::write(&target_path, new_content) {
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
    std::fs::write(settings_path(), text).map_err(|e| e.to_string())
}

#[tauri::command]
fn quit(app: tauri::AppHandle) {
    app.exit(0);
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_state,
            list_entries,
            preview_change,
            apply_change,
            save_settings,
            quit
        ])
        .run(tauri::generate_context!())
        .expect("error while running OMA-Startup");
}
