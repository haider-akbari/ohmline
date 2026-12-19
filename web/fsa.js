// Ohmline web build: local file access through the File System Access API (Chrome / Edge),
// with upload / download in other browsers.
//
// The component database (library.ohmlib) stays on the user's PC. The file handle the user
// picks once is remembered in IndexedDB, so the next visit re-links the same file on load
// (Chrome may ask for one click to allow access again). Projects are opened and saved in
// place the same way. Every function resolves to `null` when the user cancels a picker.

const DB = "ohmline";
const STORE = "handles";
const LIB_KEY = "library";
const OHMLIB = [{ description: "Ohmline component library", accept: { "application/json": [".ohmlib"] } }];
const OHM = [{ description: "Ohmline project", accept: { "application/json": [".ohm"] } }];
const PNG = [{ description: "Image (PNG / JPEG)", accept: { "image/png": [".png"], "image/jpeg": [".jpg", ".jpeg"] } }];
const FRAMES = [{ description: "Ohmline frames or library", accept: { "application/json": [".ohmframes", ".ohmlib", ".json"] } }];
const E3S = [{ description: "E3.series project", accept: { "application/octet-stream": [".e3s"] } }];
const DXF = [{ description: "AutoCAD DXF drawing", accept: { "application/dxf": [".dxf"], "text/plain": [".dxf"] } }];

let libHandle = null;
let projHandle = null;
// W1: a picked file becomes the save target only after Ohmline has read it successfully
let pendingLib = null;
// the pending library is the remembered one (restored or reconnected): rejecting it unlinks it
let pendingLibStored = false;
let pendingProj = null;
let dirty = false;

window.addEventListener("beforeunload", (e) => {
  if (dirty) {
    e.preventDefault();
    e.returnValue = "";
  }
});

// One connection for the whole visit (autosave writes every 15 s): opened on first use,
// opened again only if the browser closed it.
let dbPromise = null;

function idb() {
  if (!dbPromise) {
    dbPromise = new Promise((res, rej) => {
      const r = indexedDB.open(DB, 1);
      r.onupgradeneeded = () => r.result.createObjectStore(STORE);
      r.onsuccess = () => {
        const db = r.result;
        db.onclose = () => { dbPromise = null; };
        db.onversionchange = () => { db.close(); dbPromise = null; };
        res(db);
      };
      r.onerror = () => { dbPromise = null; rej(r.error); };
      r.onblocked = () => { dbPromise = null; rej(new Error("The browser storage is in use by another tab")); };
    });
  }
  return dbPromise;
}

async function idbDo(mode, fn) {
  const db = await idb();
  return new Promise((res, rej) => {
    const tx = db.transaction(STORE, mode);
    const req = fn(tx.objectStore(STORE));
    tx.oncomplete = () => res(req ? req.result : undefined);
    tx.onerror = () => rej(tx.error);
    // a full storage quota aborts the transaction without an error event on it
    tx.onabort = () => rej(tx.error || new Error("The browser storage refused the write"));
  });
}

const idbGet = (k) => idbDo("readonly", (s) => s.get(k));
const idbPut = (k, v) => idbDo("readwrite", (s) => s.put(v, k));
const idbDel = (k) => idbDo("readwrite", (s) => s.delete(k));

function cancelled(e) {
  return e && e.name === "AbortError";
}

async function guard(fn) {
  try {
    return await fn();
  } catch (e) {
    if (cancelled(e)) return null;
    throw new Error(e && e.message ? e.message : String(e));
  }
}

async function ensurePermission(h, ask) {
  const opts = { mode: "readwrite" };
  if ((await h.queryPermission(opts)) === "granted") return true;
  if (!ask) return false;
  return (await h.requestPermission(opts)) === "granted";
}

async function writeText(h, data) {
  // createWritable writes to a swap file and replaces the target on close(): a failed or
  // interrupted save never leaves a half-written file behind.
  const w = await h.createWritable();
  await w.write(data);
  await w.close();
}

// M16: browsers without the File System Access API (Firefox, Safari) open files through an
// <input type=file> and save them as downloads; nothing is linked or saved in place there.
const HAS_FSA = typeof window.showOpenFilePicker === "function";

function inputPick(types) {
  return new Promise((res, rej) => {
    const i = document.createElement("input");
    i.type = "file";
    i.accept = types.flatMap((t) => Object.values(t.accept).flat()).join(",");
    i.style.display = "none";
    document.body.appendChild(i);
    const abort = () => rej(new DOMException("The user cancelled", "AbortError"));
    i.addEventListener("change", () => {
      const f = i.files && i.files[0];
      i.remove();
      f ? res(f) : abort();
    });
    i.addEventListener("cancel", () => {
      i.remove();
      abort();
    });
    i.click();
  });
}

/// {h: handle or null, f: File}
async function pickFile(id, types) {
  if (!HAS_FSA) return { h: null, f: await inputPick(types) };
  const [h] = await window.showOpenFilePicker({ id, types });
  return { h, f: await h.getFile() };
}

function downloadText(name, text) {
  ohm_download(name, "application/json", new TextEncoder().encode(text), false);
  return name;
}

export function ohm_supported() {
  return typeof window.showOpenFilePicker === "function";
}

// ── component database ──────────────────────────────────────────────────────────────

/// On load: {state: "none"} | {state: "prompt", name} | {state: "ok", name, text}
export async function ohm_lib_restore() {
  let h = null;
  try {
    h = (await idbGet(LIB_KEY)) || null;
  } catch (_) {
    h = null;
  }
  if (!h) return { state: "none" };
  // it becomes the linked library once Ohmline has read it (ohm_lib_accept)
  libHandle = h;
  try {
    if (await ensurePermission(h, false)) {
      const text = await (await h.getFile()).text();
      pendingLib = h;
      pendingLibStored = true;
      return { state: "ok", name: h.name, text };
    }
  } catch (e) {
    // the file was deleted or moved since the last visit: forget it and ask for another
    libHandle = null;
    try { await idbDel(LIB_KEY); } catch (_) {}
    return { state: "none" };
  }
  return { state: "prompt", name: h.name };
}

/// Re-allow access to the remembered library (needs a click). {name, text} or null.
export async function ohm_lib_reconnect() {
  return guard(async () => {
    if (!libHandle) throw new Error("No library file is linked");
    if (!(await ensurePermission(libHandle, true))) return null;
    let text;
    try {
      text = await (await libHandle.getFile()).text();
    } catch (e) {
      if (e && e.name === "NotFoundError") {
        libHandle = null;
        await idbDel(LIB_KEY);
        throw new Error("The linked library file no longer exists; pick or create another one");
      }
      throw e;
    }
    pendingLib = libHandle;
    pendingLibStored = true;
    return { name: libHandle.name, text };
  });
}

/// Pick a library file on the PC and remember it. {name, text} or null.
export async function ohm_lib_pick() {
  return guard(async () => {
    const { h, f } = await pickFile("ohmlib", OHMLIB);
    if (h && !(await ensurePermission(h, true))) {
      throw new Error("Write access to " + h.name + " was not allowed: the library could not be saved there");
    }
    const text = await f.text();
    pendingLib = h;
    pendingLibStored = false;
    return { name: f.name, text };
  });
}

/// Write the library to the linked file; with none linked (or `asNew`) ask where. Name or null.
export async function ohm_lib_save(text, asNew) {
  return guard(async () => {
    if (!HAS_FSA) return downloadText("library.ohmlib", text);
    let h = asNew ? null : libHandle;
    if (!h) {
      h = await window.showSaveFilePicker({ id: "ohmlib", suggestedName: "library.ohmlib", types: OHMLIB });
    } else if (!(await ensurePermission(h, true))) {
      throw new Error("Write access to " + h.name + " was not allowed");
    }
    await writeText(h, text);
    libHandle = h;
    await idbPut(LIB_KEY, h);
    return h.name;
  });
}

/// W1: the library picked last was read (`ok`) or rejected. Only an accepted one is linked.
export async function ohm_lib_accept(ok) {
  const h = pendingLib;
  const stored = pendingLibStored;
  pendingLib = null;
  pendingLibStored = false;
  if (ok && h) {
    libHandle = h;
    await idbPut(LIB_KEY, h);
  } else if (!ok && h && stored) {
    // the remembered library is no Ohmline library (any more): unlink it, so the next visit
    // asks for a library instead of reading the broken file again
    if (libHandle === h) libHandle = null;
    await idbDel(LIB_KEY);
  }
}

/// Forget the linked library (the built-in one is used from then on).
export async function ohm_lib_forget() {
  libHandle = null;
  await idbDel(LIB_KEY);
}

// ── projects ────────────────────────────────────────────────────────────────────────

/// {name, text} or null.
export async function ohm_proj_open() {
  return guard(async () => {
    const { h, f } = await pickFile("ohm", OHM);
    const text = await f.text();
    pendingProj = h;
    return { name: f.name, text };
  });
}

/// Save into the opened project file, or ask for one (`asNew`, or none yet). Name or null.
export async function ohm_proj_save(text, asNew, suggested) {
  return guard(async () => {
    // a download: the caller is told so (prefix "download:"), the browser cannot confirm it
    if (!HAS_FSA) return "download:" + downloadText(suggested || "project.ohm", text);
    let h = asNew ? null : projHandle;
    if (!h) {
      h = await window.showSaveFilePicker({ id: "ohm", suggestedName: suggested, types: OHM });
    } else if (!(await ensurePermission(h, true))) {
      throw new Error("Write access to " + h.name + " was not allowed");
    }
    await writeText(h, text);
    projHandle = h;
    return h.name;
  });
}

/// W1: the project picked last was read (`ok`) or rejected; a rejected file is never saved over.
export function ohm_proj_accept(ok) {
  if (ok && pendingProj) projHandle = pendingProj;
  pendingProj = null;
}

export function ohm_proj_forget() {
  projHandle = null;
}

// ── recovery copy (autosave) ────────────────────────────────────────────────────────

const AUTOSAVE_KEY = "autosave";
const SLOT_PREFIX = "autosave-";
// Every tab keeps its recovery copy under a key of its own, held by a Web Lock the browser
// releases when the tab closes or crashes: tabs never overwrite each other's copy, and a
// start offers only copies whose tab is gone. Without Web Locks: the one shared key.
let ownSlot = null;

const idbKeys = () => idbDo("readonly", (s) => s.getAllKeys());

function holdLock(name) {
  return new Promise((res) => {
    navigator.locks.request(name, { ifAvailable: true }, (lock) => {
      res(!!lock);
      // held until the tab goes
      return lock ? new Promise(() => {}) : null;
    });
  });
}

function lockFree(name) {
  return new Promise((res) => {
    navigator.locks.request(name, { ifAvailable: true }, (lock) => {
      res(!!lock);
      return null;
    });
  });
}

async function claimSlot() {
  if (ownSlot) return ownSlot;
  if (!navigator.locks) return (ownSlot = AUTOSAVE_KEY);
  const keys = await idbKeys();
  // a free key without a copy first, so a copy left by a crash is never written over
  for (const wantEmpty of [true, false]) {
    for (let n = 0; n < 32; n++) {
      const k = SLOT_PREFIX + n;
      if (wantEmpty && keys.includes(k)) continue;
      if (await holdLock("ohm-" + k)) return (ownSlot = k);
    }
  }
  return (ownSlot = AUTOSAVE_KEY);
}

/// The newest recovery copy left by a tab that is gone (a JSON string with its `slot`), or null.
export async function ohm_autosave_get() {
  try {
    await claimSlot();
    const keys = (await idbKeys()).filter((k) => k === AUTOSAVE_KEY || String(k).startsWith(SLOT_PREFIX));
    let best = null;
    let bestAt = -Infinity;
    for (const k of keys) {
      if (navigator.locks && k === ownSlot) continue;
      if (k !== AUTOSAVE_KEY && !(await lockFree("ohm-" + k))) continue;
      const v = await idbGet(k);
      if (!v) continue;
      let o;
      try { o = JSON.parse(v); } catch (_) { continue; }
      if ((o.saved || 0) > bestAt) {
        bestAt = o.saved || 0;
        o.slot = k;
        best = JSON.stringify(o);
      }
    }
    return best;
  } catch (_) {
    return null;
  }
}

export async function ohm_autosave_put(json) {
  try {
    await idbPut(await claimSlot(), json);
  } catch (_) {}
}

export async function ohm_autosave_clear() {
  try {
    if (ownSlot) await idbDel(ownSlot);
  } catch (_) {}
}

export async function ohm_autosave_discard(key) {
  try {
    await idbDel(key);
  } catch (_) {}
}

// ── other files ─────────────────────────────────────────────────────────────────────

/// {name, bytes: Uint8Array} or null.
export async function ohm_pick_png() {
  return guard(async () => {
    const { f } = await pickFile("png", PNG);
    return { name: f.name, bytes: new Uint8Array(await f.arrayBuffer()) };
  });
}

/// {name, text} or null: a frames file (or a whole library) for Import Frames.
export async function ohm_pick_frames() {
  return guard(async () => {
    const { f } = await pickFile("frames", FRAMES);
    return { name: f.name, text: await f.text() };
  });
}

/// {name, bytes} or null: an E3.series project to import.
export async function ohm_pick_e3s() {
  return guard(async () => {
    const { f } = await pickFile("e3s", E3S);
    return { name: f.name, bytes: new Uint8Array(await f.arrayBuffer()) };
  });
}

/// {name, text} or null.
export async function ohm_pick_dxf() {
  return guard(async () => {
    const { f } = await pickFile("dxf", DXF);
    return { name: f.name, text: await f.text() };
  });
}

/// Write several text files into a folder the user picks. `files` is JSON [[name, text], …].
/// Number of files written, or null.
export async function ohm_write_folder(files) {
  return guard(async () => {
    if (typeof window.showDirectoryPicker !== "function") {
      // no folder access: hand each file over as a download
      const list = JSON.parse(files);
      for (const [name, text] of list) ohm_download(name, "text/plain", new TextEncoder().encode(text), false);
      return { name: "Downloads", count: list.length };
    }
    const dir = await window.showDirectoryPicker({ id: "export", mode: "readwrite" });
    let n = 0;
    for (const [name, text] of JSON.parse(files)) {
      const h = await dir.getFileHandle(name.replace(/[\\/:*?"<>|]/g, "_"), { create: true });
      await writeText(h, text);
      n++;
    }
    return { name: dir.name, count: n };
  });
}

/// Hand a generated file to the browser: always download it, and also open in a new tab if `show`.
export function ohm_download(name, mime, bytes, show) {
  const safeName = (name || "ohmline.pdf").replace(/[\\/:*?"<>|]/g, "_");
  const dlUrl = URL.createObjectURL(new Blob([bytes], { type: "application/octet-stream" }));
  const a = document.createElement("a");
  a.href = dlUrl;
  a.download = safeName;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(dlUrl), 60000);

  if (show) {
    const viewUrl = URL.createObjectURL(new Blob([bytes], { type: mime }));
    // L13: a pop-up blocker returns null; the caller says so (the file was downloaded anyway)
    const w = window.open(viewUrl, "_blank");
    setTimeout(() => URL.revokeObjectURL(viewUrl), 600000);
    if (!w) return false;
  }
  return true;
}

/// Full screen of the page on or off, from its actual state (Esc may have left it) (L13).
/// The result is whether the page asked to be full screen.
export function ohm_fullscreen_toggle() {
  const d = document;
  try {
    if (d.fullscreenElement) {
      if (d.exitFullscreen) d.exitFullscreen().catch(() => {});
      return false;
    }
    if (d.documentElement.requestFullscreen) {
      d.documentElement.requestFullscreen().catch(() => {});
      return true;
    }
  } catch (_) {}
  return false;
}

/// Print a PDF (G47): load it into a hidden frame and open the browser's print dialog.
export function ohm_print_pdf(bytes) {
  const url = URL.createObjectURL(new Blob([bytes], { type: "application/pdf" }));
  const f = document.createElement("iframe");
  f.style.cssText = "position:fixed;right:0;bottom:0;width:1px;height:1px;border:0;opacity:0";
  f.src = url;
  f.onload = () => {
    setTimeout(() => {
      try {
        f.contentWindow.focus();
        f.contentWindow.print();
      } catch (e) {
        window.open(url, "_blank");
      }
    }, 300);
  };
  document.body.appendChild(f);
  setTimeout(() => { f.remove(); URL.revokeObjectURL(url); }, 600000);
}

/// Tab title and the "leave page with unsaved changes?" guard.
export function ohm_set_state(title, isDirty) {
  document.title = title;
  dirty = isDirty;
}

export function ohm_today_ms() {
  return Date.now();
}
