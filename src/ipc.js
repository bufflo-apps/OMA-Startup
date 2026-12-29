"use strict";
window.omaInvoke = window.__TAURI_INTERNALS__?.invoke
  ? (cmd,args)=>window.__TAURI_INTERNALS__.invoke(cmd,args)
  : undefined;
