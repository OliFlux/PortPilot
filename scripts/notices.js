// Erzeugt THIRD-PARTY-NOTICES.md: Lizenzen aller Rust-Bibliotheken, die in die .exe einfließen.
// Die Lizenztexte werden aus den heruntergeladenen Quellen der Bibliotheken gelesen
// (Cargo-Registry), gleiche Texte werden nur einmal aufgeführt.

const { execFileSync } = require("child_process");
const crypto = require("crypto");
const fs = require("fs");
const path = require("path");

const root = path.join(__dirname, "..");
const out = path.join(root, "THIRD-PARTY-NOTICES.md");

// Lies die Tauri-Konfiguration ein, um den Produktnamen zu erhalten.
const conf = JSON.parse(
  fs.readFileSync(path.join(root, "src-tauri", "tauri.conf.json"), "utf8"),
);
const productName = [`${conf.productName}`];

const metadata = JSON.parse(
  execFileSync(
    "cargo",
    [
      "metadata",
      "--format-version",
      "1",
      "--locked",
      "--filter-platform",
      "x86_64-pc-windows-msvc",
    ],
    {
      cwd: path.join(root, "src-tauri"),
      encoding: "utf8",
      maxBuffer: 64 * 1024 * 1024,
    },
  ),
);

const packages = new Map(metadata.packages.map((p) => [p.id, p]));
const nodes = new Map(metadata.resolve.nodes.map((n) => [n.id, n]));

// Nur normale Abhängigkeiten (keine reinen Build- oder Test-Abhängigkeiten)
const used = new Set();
const stack = [metadata.resolve.root];
while (stack.length) {
  const id = stack.pop();
  if (used.has(id)) continue;
  used.add(id);
  for (const dep of nodes.get(id).deps) {
    if (dep.dep_kinds.some((k) => k.kind === null)) stack.push(dep.pkg);
  }
}
used.delete(metadata.resolve.root);

const LICENSE_FILE = /^(licen[cs]e|copying|notice|unlicense)/i;
const texts = new Map(); // Hash -> { text, crates: [] }
const crates = [];

for (const id of used) {
  const pkg = packages.get(id);
  const dir = path.dirname(pkg.manifest_path);
  const files = fs
    .readdirSync(dir)
    .filter(
      (f) => LICENSE_FILE.test(f) && fs.statSync(path.join(dir, f)).isFile(),
    )
    .sort();
  if (pkg.license_file && !files.includes(pkg.license_file))
    files.push(pkg.license_file);

  const refs = [];
  for (const file of files) {
    const full = path.join(dir, file);
    if (!fs.existsSync(full)) continue;
    const text = fs.readFileSync(full, "utf8").replace(/\r\n/g, "\n").trim();
    const hash = crypto
      .createHash("sha256")
      .update(text)
      .digest("hex")
      .slice(0, 12);
    if (!texts.has(hash)) texts.set(hash, { text, crates: [] });
    texts.get(hash).crates.push(`${pkg.name} ${pkg.version}`);
    refs.push(hash);
  }
  crates.push({
    name: pkg.name,
    version: pkg.version,
    license: (pkg.license || "siehe Lizenzdatei").replace(/\//g, " OR "),
    repository: pkg.repository || "",
    refs,
  });
}

crates.sort(
  (a, b) => a.name.localeCompare(b.name) || a.version.localeCompare(b.version),
);

const lines = [
  "# Lizenzen verwendeter Bibliotheken",
  "",
  `${productName[0]} selbst steht unter der MIT-Lizenz (siehe \`LICENSE\`).`,
  "Die ausführbare Datei enthält die folgenden Rust-Bibliotheken anderer Autoren.",
  "Ihre Lizenzbedingungen und Urheberrechtshinweise sind unten vollständig wiedergegeben.",
  "",
  "Der Quellcode der Bibliotheken unter der Mozilla Public License 2.0 (MPL-2.0) ist",
  "unverändert über die jeweils angegebene Projektseite bzw. https://crates.io erhältlich.",
  "",
  "Diese Datei wird mit `npm run notices` erzeugt.",
  "",
  "## Übersicht",
  "",
  "| Bibliothek | Version | Lizenz | Lizenztext |",
  "| --- | --- | --- | --- |",
];
for (const c of crates) {
  const name = c.repository ? `[${c.name}](${c.repository})` : c.name;
  const refs = c.refs.length
    ? c.refs.map((h) => `[${h.slice(0, 6)}](#text-${h})`).join(", ")
    : "–";
  lines.push(`| ${name} | ${c.version} | ${c.license} | ${refs} |`);
}
lines.push("", "## Lizenztexte", "");
for (const [hash, { text, crates: users }] of texts) {
  lines.push(`<a id="text-${hash}"></a>`, "", `### ${hash.slice(0, 6)}`, "");
  lines.push(
    `Verwendet von: ${users.join(", ")}`,
    "",
    "```text",
    text.replace(/```/g, "'''"),
    "```",
    "",
  );
}

// Bibliotheken ohne eigene Lizenzdatei: Lizenz, Autoren und Verweis auf den Standardtext
const missing = crates.filter((c) => c.refs.length === 0);
if (missing.length) {
  lines.push("## Bibliotheken ohne beiliegende Lizenzdatei", "");
  lines.push(
    "Für diese Bibliotheken gilt der Standardtext der genannten Lizenz (https://spdx.org/licenses/).",
    "",
  );
  for (const c of missing) {
    const pkg = [...used]
      .map((id) => packages.get(id))
      .find((p) => p.name === c.name && p.version === c.version);
    const authors = pkg.authors.length
      ? pkg.authors.join(", ")
      : "die Autoren der Bibliothek";
    const spdx = c.license
      .split(/\s+(?:OR|AND)\s+/)
      .map((l) => l.replace(/[()]/g, ""))
      .map((l) => `[${l}](https://spdx.org/licenses/${l}.html)`)
      .join(", ");
    lines.push(
      `- **${c.name} ${c.version}**: ${c.license} (${spdx}), Copyright © ${authors}`,
    );
  }
  lines.push("");
}

fs.writeFileSync(out, lines.join("\n"));
console.log(
  `  • THIRD-PARTY-NOTICES.md (${crates.length} Bibliotheken, ${texts.size} Lizenztexte)`,
);
if (missing.length) {
  console.log(
    `  ! Ohne eigene Lizenzdatei: ${missing.map((c) => `${c.name} (${c.license})`).join(", ")}`,
  );
}
