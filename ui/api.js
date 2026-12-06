// Verbindung zum Rust-Backend (Tauri).
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

window.portpilot = {
  init: () => invoke("init"),
  validateStickFolder: (value) => invoke("validate_stick_folder", { value }),
  selectFolder: () => invoke("select_folder"),
  updateSettings: (partial) => invoke("update_settings", { partial }),
  setTheme: (theme) => invoke("set_theme", { theme }),
  setSource: (index) => invoke("set_source", { index }),
  start: () => invoke("start"),
  stop: () => invoke("stop"),
  info: () => invoke("info"),
  openUrl: (url) => invoke("open_url", { url }),
  onLog: (cb) => listen("log", (e) => cb(e.payload)),
  onSlots: (cb) => listen("slots", (e) => cb(e.payload)),
  onStatus: (cb) => listen("status", (e) => cb(e.payload)),
};

// Kein Browser-Kontextmenü (Neu laden, Untersuchen …), außer in Textfeldern zum Kopieren
document.addEventListener("contextmenu", (e) => {
  if (!e.target.closest("input, textarea")) e.preventDefault();
});
