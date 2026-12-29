"use strict";
const invoke = window.omaInvoke;
const DEMO = !invoke;

const THEMES = ["black","dark-green","navy","dark-gray","caramel","light-gray","slate","beige-pink","lavender","clean-white"];
const I18N = {
  en:{menuFile:"File",menuEdit:"Edit",menuTools:"Tools",menuHelp:"Help",
    refresh:"Refresh list",quit:"Quit",focusSearch:"Search…",clearSel:"Clear selection",
    settings:"Settings",about:"About",close:"Close",cancel:"Cancel",
    entries:"Starts at login",selected:"Selected entry",
    onlyEnabled:"Only turned on",addNew:"Add new entry…",
    searchPh:"Search name, command, file…",all:"All",
    kindAutostart:"Login apps",kindSystemd:"systemd services",
    listHint:"Click an entry to see it on the right. The switch also asks first: every change shows a preview and needs your confirmation. 🔒 means this app will not turn it off (needed for the login session).",
    pickOne:"Pick an entry from the list.",
    command:"Command",delete:"Delete…",
    toggleHint:"Turning on/off only changes the next login. Nothing is started or stopped right now, and system files are never edited — turning a system entry off creates a small user copy that shadows it.",
    turnOn:"Turn on…",turnOff:"Turn off…",
    lastResult:"Last change result",
    addTitle:"Add a startup entry",addName:"Name",addCommand:"Command to run at login",
    addComment:"Comment (optional)",preview:"Preview…",
    addNamePh:"e.g. My Notes",addCommandPh:"e.g. /usr/bin/my-notes --minimized",
    addHint:"This only writes a small .desktop file in your autostart folder. The command is not run now; it runs at your next login. You will see the exact file before it is saved.",
    exactChange:"Exact change:",
    understand:"I understand this may affect my login session.",
    theme:"Theme",language:"Language",saveClose:"Save & Close",
    aboutText:"Startup manager for Linux. Lists login autostart entries (~/.config/autostart and /etc/xdg/autostart) and systemd user services. Every change is preview first and needs confirmation; system files are never edited (a user copy shadows them), core session services cannot be turned off here, deletes go to the trash, and nothing is started or stopped right away.",
    loading:"Loading startup entries…",applying:"Applying…",
    entriesWord:"entries",noMatch:"No matching entries.",
    on:"On",off:"Off",state:"State",source:"Source",file:"File",path:"Path",
    originUser:"My autostart folder",originSystem:"System (read-only)",
    originOverride:"My copy (shadows system)",originSystemd:"systemd user service",
    systemPath:"Shadowed system file",
    blockedCore:"🔒 Blocked: this is needed for the login session (sound, portals, keyring, dbus…). Turning it off could break your desktop, so this app will not turn it off.",
    warnImportant:"⚠ This is an important session piece. Turning it off may break things like input, network or the desktop. You can turn it back on here.",
    readOnlyNote:"System entry: the original file is never edited or deleted. Turning it off creates a user copy with Hidden=true that shadows it; deleting that copy later brings the system entry back.",
    maskedNote:"This service is masked, so it cannot be turned on here. Unmask it in a terminal first: systemctl --user unmask <unit>",
    confirmOn:(n)=>`Turn on "${n}"?`,confirmOff:(n)=>`Turn off "${n}"?`,
    confirmAdd:(n)=>`Add "${n}"?`,confirmDelete:(n)=>`Delete "${n}"?`,
    yesOn:"Turn on",yesOff:"Turn off",yesAdd:"Add entry",yesDelete:"Move to trash",
    addNote:"A new autostart file will be written (shown below). The command is not run now — it starts at your next login.",
    autoOnNote:"Hidden=false will be set in your autostart file (full new content below). It starts at your next login; nothing runs now.",
    autoOffNote:"Hidden=true will be set in your autostart file (full new content below). It will not start at your next login; if it is running now, it keeps running.",
    systemCopyNote:"The system file stays untouched. A user copy with the flag flipped will be written instead (shown below), and that copy wins at login.",
    sysdOnNote:"This enables the service for future logins only (no --now): it is not started right now.",
    sysdOffNote:"This disables the service for future logins only (no --now): if it is running now, it keeps running until logout.",
    deleteNote:"Your autostart file will be moved to the trash (shown below). You can restore it from the trash.",
    overrideDeleteWarn:"⚠ This is your copy shadowing a system entry. Deleting it brings the system entry back, turned on as the system file says.",
    blockedAlready:"It is already in that state — nothing to change.",
    blockedReadOnly:"System entries cannot be deleted here. Turn it off instead; that only creates a user copy.",
    blockedMasked:"This service is masked and cannot be turned on here.",
    blockedNotFound:"This entry no longer exists. The list was refreshed.",
    blockedNameEmpty:"Please enter a name.",blockedCommandEmpty:"Please enter a command.",
    blockedNewline:"Name and command must be one line each.",
    doneOk:(n)=>`Done: "${n}" — verified in the refreshed list.`,
    doneUnverified:(n)=>`Done: "${n}", but the refreshed list does not show the change yet. Check the result below.`,
    doneFail:"The change failed. Nothing was half-applied by this app; see the result below.",
    loaded:(n)=>`${n} entr${n===1?"y":"ies"} loaded`,failed:"Failed",
    settingsSaved:"Settings saved",dataFile:"Settings file: ",
    folders:(u,s)=>`My folder: ${u} · System folder: ${s}`,
    demoNote:"Demo preview (not connected to the desktop)",editNote:"The edited file is shown below. A .bak-v4 backup is made first.",delayNote:"A systemd timer for delayed start will be written and enabled (shown below)."},
  ko:{menuFile:"파일",menuEdit:"편집",menuTools:"도구",menuHelp:"도움말",
    refresh:"목록 새로고침",quit:"종료",focusSearch:"검색…",clearSel:"선택 해제",
    settings:"설정",about:"정보",close:"닫기",cancel:"취소",
    entries:"로그인할 때 시작",selected:"선택한 항목",
    onlyEnabled:"켜진 것만",addNew:"새 항목 추가…",
    searchPh:"이름·명령·파일 검색…",all:"전체",
    kindAutostart:"로그인 앱",kindSystemd:"systemd 서비스",
    listHint:"항목을 누르면 오른쪽에 나와요. 스위치를 눌러도 바로 바뀌지 않고, 미리보기를 보여주고 확인을 받아요. 🔒는 로그인 세션에 꼭 필요해서 이 앱에서 끌 수 없어요.",
    pickOne:"목록에서 항목을 골라주세요.",
    command:"명령",delete:"삭제…",
    toggleHint:"켜기/끄기는 다음 로그인부터 적용돼요. 지금 실행 중인 건 시작·중지되지 않고, 시스템 파일은 절대 고치지 않아요 — 시스템 항목을 끄면 그걸 가리는 작은 사용자 복사본이 생겨요.",
    turnOn:"켜기…",turnOff:"끄기…",
    lastResult:"마지막 변경 결과",
    addTitle:"시작 항목 추가",addName:"이름",addCommand:"로그인할 때 실행할 명령",
    addComment:"설명 (선택)",preview:"미리보기…",
    addNamePh:"예: 내 메모",addCommandPh:"예: /usr/bin/my-notes --minimized",
    addHint:"내 자동시작 폴더에 작은 .desktop 파일만 써요. 명령은 지금 실행되지 않고 다음 로그인 때 실행돼요. 저장 전에 파일 내용 그대로를 보여줘요.",
    exactChange:"정확히 바뀌는 것:",
    understand:"로그인 세션에 영향을 줄 수 있음을 이해했어요.",
    theme:"테마",language:"언어",saveClose:"저장하고 닫기",
    aboutText:"리눅스 시작 프로그램 관리자예요. 로그인 자동시작 항목(~/.config/autostart, /etc/xdg/autostart)과 systemd 사용자 서비스를 보여줘요. 모든 변경은 미리보기 먼저, 확인 후 적용이에요. 시스템 파일은 고치지 않고 사용자 복사본으로 가리며, 세션 핵심 서비스는 여기서 끌 수 없고, 삭제는 휴지통으로 가고, 지금 실행 중인 건 시작·중지하지 않아요.",
    loading:"시작 항목 불러오는 중…",applying:"적용 중…",
    entriesWord:"개 항목",noMatch:"맞는 항목이 없어요.",
    on:"켜짐",off:"꺼짐",state:"상태",source:"출처",file:"파일",path:"경로",
    originUser:"내 자동시작 폴더",originSystem:"시스템 (읽기 전용)",
    originOverride:"내 복사본 (시스템을 가림)",originSystemd:"systemd 사용자 서비스",
    systemPath:"가려진 시스템 파일",
    blockedCore:"🔒 차단: 로그인 세션에 꼭 필요한 것(소리·포털·키링·dbus 등)이에요. 끄면 데스크톱이 깨질 수 있어서 이 앱에서는 끄지 않아요.",
    warnImportant:"⚠ 세션의 중요한 부분이에요. 끄면 입력·네트워크·데스크톱이 깨질 수 있어요. 여기서 다시 켤 수는 있어요.",
    readOnlyNote:"시스템 항목이에요. 원본 파일은 고치거나 지우지 않아요. 끄면 Hidden=true인 사용자 복사본이 생겨서 가리고, 나중에 그 복사본을 지우면 시스템 항목이 돌아와요.",
    maskedNote:"이 서비스는 masked 상태라 여기서 켤 수 없어요. 터미널에서 먼저 풀어주세요: systemctl --user unmask <unit>",
    confirmOn:(n)=>`"${n}" 켤까요?`,confirmOff:(n)=>`"${n}" 끌까요?`,
    confirmAdd:(n)=>`"${n}" 추가할까요?`,confirmDelete:(n)=>`"${n}" 삭제할까요?`,
    yesOn:"켜기",yesOff:"끄기",yesAdd:"항목 추가",yesDelete:"휴지통으로 이동",
    addNote:"새 자동시작 파일을 써요 (아래 내용 그대로). 명령은 지금 실행되지 않고 다음 로그인 때 시작돼요.",
    autoOnNote:"내 자동시작 파일에 Hidden=false를 써요 (새 내용 전체가 아래에 있어요). 다음 로그인 때 시작되고, 지금은 실행되지 않아요.",
    autoOffNote:"내 자동시작 파일에 Hidden=true를 써요 (새 내용 전체가 아래에 있어요). 다음 로그인 때 시작되지 않고, 지금 실행 중이면 계속 돌아요.",
    systemCopyNote:"시스템 파일은 그대로 둬요. 대신 플래그를 뒤집은 사용자 복사본을 써요 (아래 내용 그대로). 로그인 때는 이 복사본이 이겨요.",
    sysdOnNote:"앞으로의 로그인에만 켜요 (--now 없음). 지금 바로 시작되지는 않아요.",
    sysdOffNote:"앞으로의 로그인에만 꺼요 (--now 없음). 지금 실행 중이면 로그아웃까지 계속 돌아요.",
    deleteNote:"내 자동시작 파일을 휴지통으로 옮겨요 (아래 경로 그대로). 휴지통에서 되돌릴 수 있어요.",
    overrideDeleteWarn:"⚠ 시스템 항목을 가리고 있는 내 복사본이에요. 지우면 시스템 항목이 시스템 파일 설정대로 켜진 채 돌아와요.",
    blockedAlready:"이미 그 상태예요 — 바꿀 게 없어요.",
    blockedReadOnly:"시스템 항목은 여기서 지울 수 없어요. 대신 끄세요. 사용자 복사본만 생겨요.",
    blockedMasked:"이 서비스는 masked 상태라 여기서 켤 수 없어요.",
    blockedNotFound:"이 항목이 더 이상 없어요. 목록을 새로고쳤어요.",
    blockedNameEmpty:"이름을 입력해주세요.",blockedCommandEmpty:"명령을 입력해주세요.",
    blockedNewline:"이름과 명령은 각각 한 줄이어야 해요.",
    doneOk:(n)=>`완료: "${n}" — 새로고친 목록에서 확인했어요.`,
    doneUnverified:(n)=>`완료: "${n}"인데 새로고친 목록에 아직 안 보여요. 아래 결과를 확인하세요.`,
    doneFail:"변경에 실패했어요. 아래 결과를 확인하세요.",
    loaded:(n)=>`항목 ${n}개 불러왔어요`,failed:"실패했어요",
    settingsSaved:"설정을 저장했어요",dataFile:"설정 파일: ",
    folders:(u,s)=>`내 폴더: ${u} · 시스템 폴더: ${s}`,
    demoNote:"데모 미리보기 (데스크톱과 연결 안 됨)",editNote:"수정된 파일 내용이에요. 먼저 .bak-v4 백업을 만들어요.",delayNote:"지연 시작용 systemd 타이머를 쓰고 켜요 (아래 내용 그대로)."}
};

let settings = {theme:"caramel",lang:"en",only_enabled:false,favorites:[],notes:{},tags:{},profiles:{}};
let entries = [];
let sources = [];
let kindFilter = "all";
let selected = null;
let busy = false;
let dataPathStr = "";
let pendingRequest = null; let renderLimit=200; let brokenOnly=false; // change request waiting in the confirm modal
const $ = (id) => document.getElementById(id);
const t = () => I18N[settings.lang === "ko" ? "ko" : "en"];

function demoData() {
  const mk = (id,kind,origin,name,comment,cmd,file,path,enabled,state,ro,del,prot,warn,sys="") =>
    ({id,kind,origin,name,comment,exec_cmd:cmd,icon:"",file_name:file,path,
      system_path:sys,enabled,state,read_only:ro,deletable:del,
      protected_reason:prot,warn_reason:warn});
  return {
    entries:[
      mk("auto:my-notes.desktop","autostart","user","My Notes","","/usr/bin/my-notes --minimized","my-notes.desktop","/home/u/.config/autostart/my-notes.desktop",true,"",false,true,"",""),
      mk("auto:org.gnome.Evolution-alarm-notify.desktop","autostart","system","Evolution Alarm Notify","","/usr/libexec/evolution-data-server/evolution-alarm-notify","org.gnome.Evolution-alarm-notify.desktop","/etc/xdg/autostart/org.gnome.Evolution-alarm-notify.desktop",true,"",true,false,"","important"),
      mk("auto:blueman.desktop","autostart","override","Blueman Applet","","blueman-applet","blueman.desktop","/home/u/.config/autostart/blueman.desktop",false,"",false,true,"","important","/etc/xdg/autostart/blueman.desktop"),
      mk("sysd:pipewire.service","systemd","systemd-user","PipeWire Multimedia Service","pipewire.service","/usr/bin/pipewire","pipewire.service","/usr/lib/systemd/user/pipewire.service",true,"enabled",false,false,"core-service",""),
      mk("sysd:my-sync.service","systemd","systemd-user","My Sync","my-sync.service","/home/u/bin/my-sync","my-sync.service","/home/u/.config/systemd/user/my-sync.service",false,"disabled",false,false,"",""),
    ],
    sources:[{source:"autostart",available:true,count:3,error:""},
             {source:"systemd",available:true,count:2,error:""}],
    user_dir:"/home/u/.config/autostart", system_dir:"/etc/xdg/autostart"
  };
}

async function call(cmd, args) {
  if (DEMO) return null;
  return invoke(cmd, args);
}

function toast(msg) {
  const el = $("toast");
  el.textContent = msg;
  el.classList.remove("hidden");
  clearTimeout(toast._timer);
  toast._timer = setTimeout(() => el.classList.add("hidden"), 2200);
}

// --- common progress status window: task name, current item, real % or indeterminate ---
function progEnsure() {
  if (document.getElementById("progOverlay")) return;
  const d = document.createElement("div");
  d.id = "progOverlay"; d.hidden = true;
  const card=document.createElement("div");card.className="prog-card";card.setAttribute("role","status");
  const mk=(cls,id)=>{const e=document.createElement("div");e.className=cls;if(id)e.id=id;card.appendChild(e);return e;};
  mk("prog-title","progTitle");mk("prog-item","progItem");
  const track=mk("prog-track");const fill=document.createElement("div");fill.className="prog-fill indet";fill.id="progFill";track.appendChild(fill);
  const meta=mk("prog-meta");const pct=document.createElement("span");pct.id="progPct";const cnt=document.createElement("span");cnt.id="progCount";meta.append(pct,cnt);
  d.appendChild(card);
  document.body.appendChild(d);
}
function progShow(title, item, total) {
  progEnsure();
  document.getElementById("progTitle").textContent = title || "";
  const it = document.getElementById("progItem");
  it.textContent = item || ""; it.title = item || "";
  const fill = document.getElementById("progFill");
  fill.className = "prog-fill indet"; fill.style.width = "";
  document.getElementById("progPct").textContent = "";
  document.getElementById("progCount").textContent = total ? `0 / ${total}` : "";
  document.getElementById("progOverlay").hidden = false;
}
function progUpdate(done, total, item) {
  progEnsure();
  if (item !== undefined) {
    const it = document.getElementById("progItem");
    it.textContent = item || ""; it.title = item || "";
  }
  const fill = document.getElementById("progFill");
  if (total > 0) {
    const pct = Math.min(100, Math.round(done * 100 / total));
    fill.className = "prog-fill"; fill.style.width = pct + "%";
    document.getElementById("progPct").textContent = pct + "%";
    document.getElementById("progCount").textContent = `${done} / ${total}`;
  } else {
    fill.className = "prog-fill indet"; fill.style.width = "";
    document.getElementById("progPct").textContent = "";
    document.getElementById("progCount").textContent = "";
  }
}
function progHide() {
  const d = document.getElementById("progOverlay");
  if (d) d.hidden = true;
}

function showResult(kind, text) {
  const bar = $("resultBar");
  bar.className = "result " + kind;
  bar.replaceChildren();
  if (kind === "busy") {
    const sp = document.createElement("span");
    sp.className = "spinner";
    bar.appendChild(sp);
  }
  bar.appendChild(document.createTextNode(text));
  bar.classList.remove("hidden");
}

function originText(e) {
  return {user:t().originUser, system:t().originSystem,
          override:t().originOverride, "systemd-user":t().originSystemd}[e.origin] || e.origin;
}

function applyI18n() {
  document.documentElement.lang = settings.lang;
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    const v = t()[el.dataset.i18n];
    if (typeof v === "string") el.textContent = v;
  });
  $("search").placeholder = t().searchPh;
  $("addName").placeholder = t().addNamePh;
  $("addCommand").placeholder = t().addCommandPh;
  renderChips();
  renderList();
  renderDetail();
}

function applyTheme() {
  document.documentElement.dataset.theme =
    THEMES.includes(settings.theme) ? settings.theme : "caramel";
}

async function saveSettings() {
  if (!DEMO) {
    try { await call("save_settings", {settings}); } catch (e) { /* keep UI */ }
  }
}

function renderChips() {
  const wrap = $("kindChips");
  wrap.replaceChildren();
  const kinds = [["all", t().all], ["autostart", t().kindAutostart], ["systemd", t().kindSystemd+"·타이머·소켓"], ["cron","cron·at"], ["system","시스템 서비스(읽기전용)"]];
  for (const [kind, label] of kinds) {
    const src = sources.find((s) => s.source === kind);
    const count = kind === "all"
      ? entries.length
      : entries.filter((e) => e.kind === kind).length;
    const b = document.createElement("button");
    b.className = "chip" + (kindFilter === kind ? " on" : "");
    b.textContent = `${label} ${count}`;
    if (kind !== "all" && src && !src.available) b.disabled = true;
    b.onclick = () => { kindFilter = kind; renderChips(); renderList(); };
    wrap.appendChild(b);
  }
  const on = entries.filter((e) => e.enabled).length;
  $("sourceBadge").textContent = DEMO ? t().demoNote : `${on} ${t().on} · ${entries.length - on} ${t().off}`;
}

function filtered() {
  const q = $("search").value.trim().toLowerCase();
  return entries.filter((e) => {
    if (kindFilter !== "all" && e.kind !== kindFilter) return false;
    if ($("onlyEnabled").checked && !e.enabled) return false;
    if (!q) return true;
    return (e.name + " " + e.comment + " " + e.exec_cmd + " " + e.file_name)
      .toLowerCase().includes(q);
  });
}

function renderList() {
  const list = $("pkgList");
  list.replaceChildren();
  let rows = filtered(); if(brokenOnly) rows=rows.filter(e=>e.broken_reason);
  const totalRows=rows.length; rows=rows.slice(0,renderLimit);
  $("countLine").textContent = `${totalRows} / ${entries.length} ${t().entriesWord}` + (totalRows>rows.length?` · ${rows.length}개 표시(스크롤하면 더)`:"");
  if (!rows.length) {
    const d = document.createElement("div");
    d.className = "list-note";
    d.textContent = t().noMatch;
    list.appendChild(d);
    return;
  }
  for (const e of rows) {
    const row = document.createElement("div");
    row.className = "pkg" + (selected && selected.id === e.id ? " sel" : "")
      + (e.enabled ? "" : " off");
    const sw = document.createElement("button");
    sw.className = "switch" + (e.enabled ? " on" : "");
    sw.appendChild(document.createElement("i"));
    sw.title = e.enabled ? t().turnOff : t().turnOn;
    sw.setAttribute("aria-label", sw.title + " " + e.name);
    if (e.enabled && e.protected_reason) sw.disabled = true;
    sw.onclick = (ev) => {
      ev.stopPropagation();
      selected = e; renderList(); renderDetail();
      requestChange({action:"toggle", id:e.id, enable:!e.enabled});
    };
    row.appendChild(sw);
    const nm = document.createElement("span");
    nm.className = "nm";
    nm.textContent = ((settings.favorites||[]).includes(e.id)?"★ ":"")+(e.protected_reason ? "🔒 " : "") + e.name + (e.broken_reason?" ⚠":"") + (e.delay_secs?` ⏱${e.delay_secs}s`:"");
    const sub = document.createElement("span");
    sub.className = "sub";
    sub.textContent = (e.broken_reason?("⚠ "+e.broken_reason+" · "):"")+(e.exec_cmd || e.file_name);
    nm.appendChild(sub);
    row.appendChild(nm);
    const pill = document.createElement("span");
    pill.className = "state-pill " + (e.enabled ? "on" : "off");
    pill.textContent = e.enabled ? t().on : t().off;
    row.appendChild(pill);
    const src = document.createElement("span");
    src.className = "src";
    src.textContent = e.kind === "systemd" ? "systemd" : originText(e);
    row.appendChild(src);
    row.onclick = () => { selected = e; renderList(); renderDetail(); };
    list.appendChild(row);
  }
}

function renderDetail() {
  const e = selected;
  $("detailEmpty").classList.toggle("hidden", !!e);
  $("detailCard").classList.toggle("hidden", !e);
  if (!e) return;
  $("dName").textContent = (e.protected_reason ? "🔒 " : "") + e.name;
  $("dDesc").textContent = e.kind === "systemd" ? e.comment : e.comment;
  const kv = $("dKv");
  kv.replaceChildren();
  const addKv = (k, v) => {
    if (!v) return;
    const s = document.createElement("span");
    const b = document.createElement("b"); b.textContent = k + ": ";
    s.appendChild(b); s.appendChild(document.createTextNode(v));
    kv.appendChild(s);
  };
  addKv(t().state, e.enabled ? t().on : t().off);
  if (e.state) addKv("systemd", e.state);
  addKv(t().source, originText(e));
  addKv(t().file, e.file_name);
  addKv(t().path, e.path);
  if (e.system_path) addKv(t().systemPath, e.system_path);
  if (e.delay_secs) addKv("지연", e.delay_secs+"초");
  if (e.broken_reason) addKv("⚠ 깨진 항목", e.broken_reason);
  if ((settings.notes||{})[e.id]) addKv("메모", settings.notes[e.id]);
  if ((settings.tags||{})[e.id]) addKv("태그", settings.tags[e.id]);
  $("dCmd").textContent = e.exec_cmd || "—";

  const blocked = $("dBlocked");
  if (e.enabled && e.protected_reason) {
    blocked.textContent = t().blockedCore;
    blocked.classList.remove("hidden");
  } else blocked.classList.add("hidden");

  const warn = $("dWarn");
  if (e.enabled && e.warn_reason === "important") {
    warn.textContent = t().warnImportant;
    warn.classList.remove("hidden");
  } else warn.classList.add("hidden");

  const ro = $("dReadOnly");
  if (e.origin === "system") {
    ro.textContent = t().readOnlyNote;
    ro.classList.remove("hidden");
  } else if (e.state && e.state.startsWith("masked")) {
    ro.textContent = t().maskedNote;
    ro.classList.remove("hidden");
  } else ro.classList.add("hidden");

  const tb = $("toggleBtn");
  tb.textContent = e.enabled ? t().turnOff : t().turnOn;
  tb.disabled = busy || e.kind==="cron" || e.kind==="system" || (e.enabled && !!e.protected_reason)
    || (!e.enabled && e.state && e.state.startsWith("masked"));
  $("deleteBtn").classList.toggle("hidden", !e.deletable);
  $("deleteBtn").disabled = busy;
}

async function refresh(keepSelection = true) {
  if (busy) return;
  busy = true;
  showResult("busy", t().loading);
  progShow(t().loading, "", 0);
  try {
    const view = DEMO ? demoData() : await call("list_entries");
    entries = view.entries || [];
    sources = view.sources || [];
    if (keepSelection && selected) {
      selected = entries.find((e) => e.id === selected.id) || null;
    }
    $("status").textContent = t().folders(view.user_dir || "", view.system_dir || "");
    progUpdate(1, 1, "");
    showResult("ok", t().loaded(entries.length));
  } catch (err) {
    showResult("fail", t().failed + ": " + err);
  } finally {
    progHide();
    busy = false;
    renderChips(); renderList(); renderDetail();
  }
}

function blockedText(reason) {
  return {
    "core-service": t().blockedCore,
    "already": t().blockedAlready,
    "read-only": t().blockedReadOnly,
    "masked": t().blockedMasked,
    "not-found": t().blockedNotFound,
    "name-empty": t().blockedNameEmpty,
    "command-empty": t().blockedCommandEmpty,
    "newline": t().blockedNewline,
  }[reason] || (t().failed + ": " + reason);
}

// Every change: preview from the backend first, then one confirmation.
async function requestChange(req) {
  if (busy) return;
  if (DEMO) { toast(t().demoNote); return; }
  busy = true;
  showResult("busy", t().loading);
  try {
    const pv = await call("preview_change", {request: req});
    if (!pv.can_apply) {
      showResult("fail", blockedText(pv.blocked_reason));
      if (pv.blocked_reason === "not-found") { busy = false; await refresh(false); }
      return;
    }
    pendingRequest = req;
    const name = pv.entry_name || "";
    $("confirmTitle").textContent =
      req.action === "add" ? t().confirmAdd(name)
      : req.action === "delete" ? t().confirmDelete(name)
      : req.enable ? t().confirmOn(name) : t().confirmOff(name);
    $("confirmText").textContent = t()[pv.note_key] || "";
    $("confirmExact").textContent = pv.exact_text;
    const warn = $("confirmWarn");
    let warnText = "";
    if (pv.warn_reason === "important" && req.action === "toggle" && !req.enable) {
      warnText = t().warnImportant;
    } else if (pv.warn_reason === "override-delete") {
      warnText = t().overrideDeleteWarn;
    }
    warn.textContent = warnText;
    warn.classList.toggle("hidden", !warnText);
    $("confirmUnderstandRow").classList.toggle("hidden", !warnText);
    $("confirmUnderstand").checked = false;
    const yes = $("confirmYes");
    yes.textContent =
      req.action === "add" ? t().yesAdd
      : req.action === "delete" ? t().yesDelete
      : req.enable ? t().yesOn : t().yesOff;
    yes.className = req.action === "delete" ? "danger-btn" : "primary";
    yes.disabled = !!warnText;
    $("resultBar").classList.add("hidden");
    $("confirmPanel").classList.remove("hidden");
  } catch (err) {
    showResult("fail", t().failed + ": " + err);
  } finally {
    busy = false;
    renderDetail();
  }
}

async function applyPending() {
  const req = pendingRequest;
  if (!req || busy) return;
  pendingRequest = null;
  $("confirmPanel").classList.add("hidden");
  $("addPanel").classList.add("hidden");
  busy = true;
  const name = req.action === "add" ? req.name
    : (entries.find((e) => e.id === req.id) || {}).name || req.id;
  showResult("busy", t().applying);
  progShow(t().applying, name, 0);
  renderDetail();
  try {
    const res = await call("apply_change", {request: req});
    $("outputCard").classList.remove("hidden");
    $("outText").textContent = res.detail || res.note_key;
    if (res.ok) {
      if (req.action === "add") { $("addName").value=""; $("addCommand").value=""; $("addComment").value=""; }
      progUpdate(1, 1, name);
      showResult(res.verified ? "ok" : "busy",
        res.verified ? t().doneOk(name) : t().doneUnverified(name));
      toast(res.verified ? t().doneOk(name) : t().doneUnverified(name));
    } else {
      showResult("fail", res.note_key === "failed"
        ? t().doneFail : blockedText(res.note_key));
    }
  } catch (err) {
    showResult("fail", t().failed + ": " + err);
  } finally {
    progHide();
    busy = false;
    await refresh(true);
  }
}

// --- menus / panels ---
function closeMenus() {
  document.querySelectorAll(".menu-list").forEach((m) => m.classList.add("hidden"));
  document.querySelectorAll(".menu-btn").forEach((b) => b.classList.remove("open"));
}
document.querySelectorAll(".menu-btn").forEach((btn) => {
  btn.onclick = (ev) => {
    ev.stopPropagation();
    const list = $("menu-" + btn.dataset.menu);
    const wasHidden = list.classList.contains("hidden");
    closeMenus();
    if (wasHidden) { list.classList.remove("hidden"); btn.classList.add("open"); }
  };
});
document.addEventListener("click", closeMenus);

function openSettings() {
  const sel = $("setTheme");
  sel.replaceChildren();
  for (const th of THEMES) {
    const o = document.createElement("option");
    o.value = th; o.textContent = th;
    sel.appendChild(o);
  }
  sel.value = settings.theme;
  $("setLang").value = settings.lang;
  $("dataPath").textContent = t().dataFile + dataPathStr;
  $("settingsPanel").classList.remove("hidden");
}

function wire() {
  $("refreshBtn").onclick = () => refresh(true);
  $("mRefresh").onclick = () => refresh(true);
  $("mQuit").onclick = async () => { if (!DEMO) await call("quit"); };
  $("mSearch").onclick = () => $("search").focus();
  $("mClearSel").onclick = () => { selected = null; renderList(); renderDetail(); };
  $("mSettings").onclick = openSettings;
  $("mAbout").onclick = () => $("aboutPanel").classList.remove("hidden");
  $("aboutClose").onclick = () => $("aboutPanel").classList.add("hidden");
  $("search").oninput = ()=>{renderLimit=200;renderList();};
  $("pkgList").onscroll = ()=>{const el=$("pkgList");if(el.scrollTop+el.clientHeight>el.scrollHeight-200){renderLimit+=200;renderList();}};
  $("onlyEnabled").onchange = async () => {
    settings.only_enabled = $("onlyEnabled").checked;
    await saveSettings();
    renderList();
  };
  const openAdd = () => {
    $("addPanel").classList.remove("hidden");
    $("addName").focus();
  };
  $("addBtn").onclick = openAdd;
  $("mAdd").onclick = openAdd;
  $("addCancel").onclick = () => $("addPanel").classList.add("hidden");
  $("addPreview").onclick = () => requestChange({
    action: "add",
    name: $("addName").value,
    command: $("addCommand").value,
    comment: $("addComment").value,
    delay_secs: Number($("addDelay").value||0),
  });
  $("toggleBtn").onclick = () => {
    if (selected) requestChange({action:"toggle", id:selected.id, enable:!selected.enabled});
  };
  $("deleteBtn").onclick = () => {
    if (selected) requestChange({action:"delete", id:selected.id});
  };
  $("confirmCancel").onclick = () => {
    pendingRequest = null;
    $("confirmPanel").classList.add("hidden");
  };
  $("confirmUnderstand").onchange = () => {
    $("confirmYes").disabled = !$("confirmUnderstand").checked;
  };
  $("confirmYes").onclick = applyPending;
  $("settingsClose").onclick = async () => {
    settings.theme = $("setTheme").value;
    settings.lang = $("setLang").value;
    applyTheme();
    await saveSettings();
    $("settingsPanel").classList.add("hidden");
    applyI18n();
    toast(t().settingsSaved);
  };
  $("setTheme").onchange = () => {
    settings.theme = $("setTheme").value;
    applyTheme();
  };
  $("setLang").onchange = () => {
    settings.lang = $("setLang").value;
    applyI18n();
    openSettingsRefresh();
  };
}
function openSettingsRefresh() {
  $("dataPath").textContent = t().dataFile + dataPathStr;
}

async function init() {
  wire();
  if (!DEMO) {
    try {
      const state = await call("get_state");
      settings = Object.assign(settings, state.settings || {});
      dataPathStr = state.data_path || "";
    } catch (e) { /* defaults */ }
  }
  applyTheme();
  $("onlyEnabled").checked = !!settings.only_enabled;
  applyI18n();
  await refresh(false);
}

init();
