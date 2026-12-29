"use strict";
// v4 advanced panel: edit/delay/diagnostics/history/profiles. All text via textContent.
(function(){
 const $=id=>document.getElementById(id);
 const out=t=>{$("advOut").textContent=t;};
 function fill(){const e=selected;if(!e){out("목록에서 항목을 먼저 골라주세요.");return;}
  $("advName").value=e.name||"";$("advCommand").value=e.exec_cmd||"";$("advComment").value=e.kind==="autostart"?(e.comment||""):"";
  $("advDelay").value=e.delay_secs||0;$("advNote").value=(settings.notes||{})[e.id]||"";$("advTag").value=(settings.tags||{})[e.id]||"";
  out(`${e.name}\n${e.exec_cmd||""}\n${e.broken_reason?("⚠ "+e.broken_reason):"깨진 항목 아님"}${e.delay_secs?("\n지연 "+e.delay_secs+"초"):""}`);}
 async function open(){fill();$("advancedPanel").classList.remove("hidden");
  if(!DEMO){try{const list=await call("exec_suggestions");const dl=$("execList");dl.replaceChildren();
   for(const c of list||[]){const o=document.createElement("option");o.value=c;dl.appendChild(o);}}catch(e){}}}
 $("mAdvanced").onclick=open;
 $("advClose").onclick=()=>$("advancedPanel").classList.add("hidden");
 $("advEdit").onclick=()=>{if(!selected)return toast("항목을 골라주세요");
  const cond=$("advCondition").value;let cmd=$("advCommand").value;
  if(cond){cmd=`sh -c 'exec ${cmd.replace(/'/g,"'\\''")}' # 조건:${cond} (조건 래퍼는 미리보기에서 확인)`;}
  $("advancedPanel").classList.add("hidden");
  requestChange({action:"edit",id:selected.id,name:$("advName").value,command:cmd,comment:$("advComment").value,delay_secs:Number($("advDelay").value||0),condition:cond});};
 $("advDelayBtn").onclick=()=>{if(!selected)return toast("항목을 골라주세요");
  $("advancedPanel").classList.add("hidden");
  requestChange({action:"delay",id:selected.id,delay_secs:Number($("advDelay").value||0)});};
 $("advRun").onclick=async()=>{if(!selected)return;if(!confirm(selected.name+" 지금 한 번 실행할까요?"))return;
  out(DEMO?"데모에서는 실행하지 않아요.":await call("run_once",{id:selected.id}));};
 $("advJournal").onclick=async()=>{if(!selected)return;
  out(DEMO?"데모 로그 없음":await call("journal_log",{unit:selected.file_name}));};
 $("advImpact").onclick=async()=>{out("부팅 영향도 불러오는 중…");
  out(DEMO?"데모: systemd-analyze blame 결과 자리예요.":await call("boot_impact"));};
 $("advBroken").onclick=()=>{brokenOnly=!brokenOnly;renderLimit=200;renderList();
  out(brokenOnly?"깨진 항목만 보여요. 다시 누르면 전체로 돌아가요.":"전체 항목을 보여요.");};
 $("advFav").onclick=async()=>{if(!selected)return;settings.favorites=settings.favorites||[];
  const i=settings.favorites.indexOf(selected.id);
  if(i>=0)settings.favorites.splice(i,1);else settings.favorites.push(selected.id);
  await saveSettings();renderList();fill();};
 $("advSaveMeta").onclick=async()=>{if(!selected)return;
  settings.notes=settings.notes||{};settings.tags=settings.tags||{};
  settings.notes[selected.id]=$("advNote").value;settings.tags[selected.id]=$("advTag").value;
  await saveSettings();renderList();renderDetail();toast("메모·태그 저장했어요");};
 $("advProfileSave").onclick=async()=>{const name=$("advProfile").value.trim();if(!name)return toast("프로필 이름 입력");
  settings.profiles=settings.profiles||{};settings.profiles[name]=entries.filter(e=>e.enabled).map(e=>e.id);
  await saveSettings();out(`프로필 "${name}" 저장: 켜진 항목 ${settings.profiles[name].length}개`);};
 $("advProfileApply").onclick=async()=>{const name=$("advProfile").value.trim();
  const ids=(settings.profiles||{})[name];if(!ids)return toast("프로필 없음");
  const diff=entries.filter(e=>ids.includes(e.id)!==e.enabled&&!e.protected_reason&&e.kind!=="cron"&&e.kind!=="system");
  out(`프로필 "${name}" 적용하면 ${diff.length}개가 바뀌어요:\n`+diff.map(e=>`${e.enabled?"끄기":"켜기"} ${e.name}`).join("\n")+"\n각 항목은 스위치로 미리보기+확인 후 적용하세요 (한꺼번에 자동 변경 안 해요).");};
 $("advHistory").onclick=async()=>{out(DEMO?"데모 이력 없음":(await call("history_list"))||"이력 없음");};
 $("advSnapshot").onclick=async()=>{if(DEMO)return out("데모에서는 저장 안 해요");
  const p=await call("snapshot_save");$("advPath").value=p;out("스냅샷 저장: "+p);};
 $("advRestore").onclick=async()=>{const p=$("advPath").value.trim();if(!p)return toast("경로 입력");
  if(!confirm("스냅샷으로 복원할까요? 현재 파일은 .bak-v4 백업 후 교체돼요."))return;
  out(await call("snapshot_restore",{path:p}));await refresh(true);};
 $("advExport").onclick=async()=>{const p=$("advPath").value.trim()||"omastartup-export.json";
  out("내보내기: "+await call("export_entries",{path:p}));};
 // file-change check on focus/visibility only (no polling)
 let lastToken="";
 async function checkWatch(){if(DEMO||document.hidden)return;
  try{const tok=await call("watch_mtime");if(lastToken&&tok!==lastToken){toast("자동시작 파일이 바뀌어 목록을 새로고쳐요");await refresh(true);}lastToken=tok;}catch(e){}}
 window.addEventListener("focus",checkWatch);
 document.addEventListener("visibilitychange",checkWatch);
})();
