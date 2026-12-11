// Ohmline web build: local file access through the File System Access API (Chrome / Edge).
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
const DXF = [{ description: "AutoCAD DXF drawing", accept: { "application/dxf": [".dxf"], "text/plain": [".dxf"] } }];

let libHandle = null;
let projHandle = null;
let dirty = false;

window.addEventListener("beforeunload", (e) => {
  if (dirty) {
    e.preventDefault();
    e.returnValue = "";
  }
});

function idb() {
  return new Promise((res, rej) => {
    const r = indexedDB.open(DB, 1);
    r.onupgradeneeded = () => r.result.createObjectStore(STORE);
    r.onsuccess = () => res(r.result);
    r.onerror = () => rej(r.error);
  });
}

async function idbDo(mode, fn) {
  const db = await idb();
  return new Promise((res, rej) => {
    const tx = db.transaction(STORE, mode);
    const req = fn(tx.objectStore(STORE));
    tx.oncomplete = () => res(req ? req.result : undefined);
    tx.onerror = () => rej(tx.error);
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

export function ohm_supported() {
  return typeof window.showOpenFilePicker === "function";
}

// ── component database ──────────────────────────────────────────────────────────────

/// On load: {state: "none"} | {state: "prompt", name} | {state: "ok", name, text}
export async function ohm_lib_restore() {
  try {
    libHandle = (await idbGet(LIB_KEY)) || null;
  } catch (_) {
    libHandle = null;
  }
  if (!libHandle) return { state: "none" };
  if (await ensurePermission(libHandle, false)) {
    return { state: "ok", name: libHandle.name, text: await (await libHandle.getFile()).text() };
  }
  return { state: "prompt", name: libHandle.name };
}

/// Re-allow access to the remembered library (needs a click). {name, text} or null.
export async function ohm_lib_reconnect() {
  return guard(async () => {
    if (!libHandle) throw new Error("No library file is linked");
    if (!(await ensurePermission(libHandle, true))) return null;
    return { name: libHandle.name, text: await (await libHandle.getFile()).text() };
  });
}

/// Pick a library file on the PC and remember it. {name, text} or null.
export async function ohm_lib_pick() {
  return guard(async () => {
    const [h] = await window.showOpenFilePicker({ id: "ohmlib", types: OHMLIB });
    await ensurePermission(h, true);
    const text = await (await h.getFile()).text();
    libHandle = h;
    await idbPut(LIB_KEY, h);
    return { name: h.name, text };
  });
}

/// Write the library to the linked file; with none linked (or `asNew`) ask where. Name or null.
export async function ohm_lib_save(text, asNew) {
  return guard(async () => {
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

/// Forget the linked library (the built-in one is used from then on).
export async function ohm_lib_forget() {
  libHandle = null;
  await idbDel(LIB_KEY);
}

// ── projects ────────────────────────────────────────────────────────────────────────

/// {name, text} or null.
export async function ohm_proj_open() {
  return guard(async () => {
    const [h] = await window.showOpenFilePicker({ id: "ohm", types: OHM });
    const text = await (await h.getFile()).text();
    projHandle = h;
    return { name: h.name, text };
  });
}

/// Save into the opened project file, or ask for one (`asNew`, or none yet). Name or null.
export async function ohm_proj_save(text, asNew, suggested) {
  return guard(async () => {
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

export function ohm_proj_forget() {
  projHandle = null;
}

// ── other files ─────────────────────────────────────────────────────────────────────

/// {name, bytes: Uint8Array} or null.
export async function ohm_pick_png() {
  return guard(async () => {
    const [h] = await window.showOpenFilePicker({ id: "png", types: PNG });
    const f = await h.getFile();
    return { name: f.name, bytes: new Uint8Array(await f.arrayBuffer()) };
  });
}

/// {name, text} or null: a frames file (or a whole library) for Import Frames.
export async function ohm_pick_frames() {
  return guard(async () => {
    const [h] = await window.showOpenFilePicker({ id: "frames", types: FRAMES });
    const f = await h.getFile();
    return { name: f.name, text: await f.text() };
  });
}

/// {name, text} or null.
export async function ohm_pick_dxf() {
  return guard(async () => {
    const [h] = await window.showOpenFilePicker({ id: "dxf", types: DXF });
    const f = await h.getFile();
    return { name: f.name, text: await f.text() };
  });
}

/// Write several text files into a folder the user picks. `files` is JSON [[name, text], …].
/// Number of files written, or null.
export async function ohm_write_folder(files) {
  return guard(async () => {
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

/// Hand a generated file to the browser: download it, or show it in a new tab (PDF).
export function ohm_download(name, mime, bytes, show) {
  const url = URL.createObjectURL(new Blob([bytes], { type: mime }));
  if (show && window.open(url, "_blank")) {
    setTimeout(() => URL.revokeObjectURL(url), 60000);
    return;
  }
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 60000);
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
