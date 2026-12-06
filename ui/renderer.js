const api = window.portpilot;
const $ = (id) => document.getElementById(id);

const STATE_TEXT = {
  grau: "Erkannt",
  gelb: "Kopiert …",
  gruen: "Fertig",
  rot: "Fehler",
};

const STICK_ICON =
  '<svg viewBox="0 0 48 48" aria-hidden="true">' +
  '<rect x="4" y="14" width="30" height="20" rx="4" fill="currentColor" />' +
  '<path d="M34 18h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-8z" fill="currentColor" opacity=".55" />' +
  '<rect x="37" y="21.5" width="3" height="2" rx=".5" fill="#fff" opacity=".8" />' +
  '<rect x="37" y="24.5" width="3" height="2" rx=".5" fill="#fff" opacity=".8" />' +
  '<circle cx="11" cy="24" r="2.5" fill="#fff" opacity=".85" />' +
  "</svg>";

const sticksEl = $("sticks");
const stickEls = [];
for (let i = 0; i < 6; i++) {
  const div = document.createElement("div");
  div.className = "stick empty";
  div.innerHTML = `${STICK_ICON}<div class="drive"></div><div class="state"></div>`;
  sticksEl.appendChild(div);
  stickEls.push({
    el: div,
    label: div.querySelector(".drive"),
    state: div.querySelector(".state"),
  });
}

function renderSlots(slots) {
  slots.forEach((slot, i) => {
    const { el, label, state } = stickEls[i];
    const empty = slot.drive === "";
    el.dataset.status = slot.status;
    el.classList.toggle("empty", empty);
    label.textContent = empty ? `Port ${i + 1}` : slot.drive;
    state.textContent = empty ? "Frei" : STATE_TEXT[slot.status] || "";
  });
}

let running = false;

// Ordnerfelder auf dem Stick, jeweils mit Kontrollkästchen und Fehleranzeige
const stickFolders = ["target", "delete"].map((name) => ({
  name,
  input: $(`${name}-folder`),
  enabled: $(`${name}-enabled`),
  errorEl: $(`${name}-error`),
  error: null,
}));

// Start nur möglich, wenn die Überwachung nicht läuft und alle aktivierten Ordner gültig sind.
function updateControls() {
  let invalid = false;
  for (const f of stickFolders) {
    const showError = f.enabled.checked && f.error !== null;
    if (showError) invalid = true;
    f.input.disabled = !f.enabled.checked;
    f.input.classList.toggle("invalid", showError);
    f.errorEl.textContent = showError ? f.error : "";
  }
  $("start").disabled = running || invalid;
  $("stop").disabled = !running;
}

async function validateFolder(f) {
  const value = f.input.value;
  const error = await api.validateStickFolder(value);
  if (f.input.value !== value) return; // inzwischen weitergetippt
  f.error = error;
  updateControls();
}

function renderStatus(payload) {
  running = payload.running;
  updateControls();
  const status = $("status");
  status.textContent = running ? "Überwachung aktiv" : "Gestoppt";
  status.className = `pill ${running ? "running" : "stopped"}`;
}

const themeButtons = document.querySelectorAll(".segmented [data-theme]");

function applyTheme(theme) {
  if (theme === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = theme;
  themeButtons.forEach((b) =>
    b.classList.toggle("active", b.dataset.theme === theme),
  );
}

themeButtons.forEach((btn) =>
  btn.addEventListener("click", () => {
    applyTheme(btn.dataset.theme);
    api.setTheme(btn.dataset.theme);
  }),
);

// ---------- Quellen: beliebig viele Zeilen mit Bezeichnung und Ordner ----------

let sources = [];
let selectedSource = 0;
const sourcesEl = $("sources");
const sourceTemplate = $("source-row");

function saveSources() {
  api.updateSettings({ sources, "selected-source": selectedSource });
}

function selectSource(index) {
  selectedSource = index;
  api.setSource(index); // stoppt eine laufende Überwachung
}

function renderSources() {
  const scrollTop = sourcesEl.scrollTop;
  sourcesEl.style.maxHeight = "";
  sourcesEl.textContent = "";
  sources.forEach((src, i) => {
    const row = sourceTemplate.content.firstElementChild.cloneNode(true);
    const radio = row.querySelector('input[type="radio"]');
    const label = row.querySelector(".source-label");
    const folder = row.querySelector(".source-folder");
    radio.checked = i === selectedSource;
    radio.addEventListener("change", () => selectSource(i));
    label.value = src.label;
    label.addEventListener("input", () => {
      src.label = label.value;
      saveSources();
    });
    folder.value = src.folder;
    row.querySelector(".source-select").addEventListener("click", async () => {
      const picked = await api.selectFolder();
      if (!picked) return;
      src.folder = folder.value = picked;
      saveSources();
    });
    row.querySelector(".source-add").addEventListener("click", () => {
      sources.splice(i + 1, 0, { label: "", folder: "" });
      if (selectedSource > i) selectedSource++;
      saveSources();
      renderSources();
      sourcesEl.children[i + 1].querySelector(".source-label").focus();
    });
    const remove = row.querySelector(".source-remove");
    remove.disabled = sources.length === 1;
    remove.addEventListener("click", () => {
      sources.splice(i, 1);
      if (i === selectedSource) {
        selectSource(Math.min(i, sources.length - 1));
      } else if (i < selectedSource) {
        selectedSource--;
      }
      saveSources();
      renderSources();
    });
    sourcesEl.appendChild(row);
  });
  limitSourcesHeight();
  sourcesEl.scrollTop = scrollTop;
}

// Höchstens zwei Zeilen sichtbar; ab der dritten erscheint ein Scrollbalken.
const VISIBLE_SOURCE_ROWS = 2;
function limitSourcesHeight() {
  const rows = sourcesEl.children;
  const scrolling = rows.length > VISIBLE_SOURCE_ROWS;
  sourcesEl.classList.toggle("scrolling", scrolling);
  if (!scrolling) {
    sourcesEl.style.maxHeight = "";
    return;
  }
  const top = sourcesEl.getBoundingClientRect().top;
  const last = rows[VISIBLE_SOURCE_ROWS - 1].getBoundingClientRect().bottom;
  const padBottom = parseFloat(getComputedStyle(sourcesEl).paddingBottom);
  sourcesEl.style.maxHeight = `${last - top + padBottom + sourcesEl.scrollTop}px`;
}

(async () => {
  const { version, settings, slots } = await api.init();
  $("version").textContent = `Version ${version}`;
  sources = settings.sources;
  selectedSource = settings["selected-source"];
  renderSources();
  for (const f of stickFolders) {
    f.input.value = settings[`${f.name}-folder`];
    f.enabled.checked = settings[`${f.name}-enabled`];
    await validateFolder(f);
  }
  $("open-explorer").checked = settings["open-explorer"];
  $("suppress-autoplay").checked = settings["suppress-autoplay"];
  applyTheme(settings.theme || "system");
  renderSlots(slots);
})();

// Änderungen an den Ordnereinstellungen stoppen eine laufende Überwachung
for (const f of stickFolders) {
  f.input.addEventListener("input", () => {
    if (running) api.stop();
    api.updateSettings({ [`${f.name}-folder`]: f.input.value });
    validateFolder(f);
  });
  f.enabled.addEventListener("change", () => {
    if (running) api.stop();
    api.updateSettings({ [`${f.name}-enabled`]: f.enabled.checked });
    updateControls();
  });
}
$("open-explorer").addEventListener("change", (e) =>
  api.updateSettings({ "open-explorer": e.target.checked }),
);
$("suppress-autoplay").addEventListener("change", (e) =>
  api.updateSettings({ "suppress-autoplay": e.target.checked }),
);

$("start").addEventListener("click", () => api.start());
$("stop").addEventListener("click", () => api.stop());
// ---------- Info-Dialog ----------

function setLink(el, text, url) {
  el.textContent = text;
  el.href = url;
  el.onclick = (e) => {
    e.preventDefault();
    api.openUrl(url);
  };
}

async function showAbout() {
  const info = await api.info();
  $("about-name").textContent = info.name;
  $("about-version").textContent = `Version ${info.version}`;
  $("about-description").textContent = info.description;
  $("about-license").textContent = info.license;
  $("about-copyright").textContent = info.copyright;
  const repo = $("about-repository");
  repo.textContent = "";
  if (info.repository) {
    const a = document.createElement("a");
    setLink(a, info.repository.replace(/^https:\/\//, ""), info.repository);
    repo.appendChild(a);
  } else {
    repo.textContent = "–";
  }
  $("about-tauri").textContent = info.tauri;
  $("about-webview").textContent = info.webview || "–";
  $("about").showModal();
  $("about-close").focus();
}

$("info").addEventListener("click", showAbout);
$("about-close").addEventListener("click", () => $("about").close());
// Klick auf den abgedunkelten Hintergrund schließt den Dialog
$("about").addEventListener("click", (e) => {
  if (e.target === e.currentTarget) e.currentTarget.close();
});

api.onLog((msg) => {
  const log = $("log");
  log.value += msg + "\n";
  log.scrollTop = log.scrollHeight;
});
api.onSlots(renderSlots);
api.onStatus(renderStatus);
