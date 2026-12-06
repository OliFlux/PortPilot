// Legt die portable Version in dist/ ab:
// dist/portpilot-v<Version>-win32-x64.exe plus Lizenz- und Änderungsdateien.

const fs = require("fs");
const path = require("path");

const root = path.join(__dirname, "..");
const conf = JSON.parse(
  fs.readFileSync(path.join(root, "src-tauri", "tauri.conf.json"), "utf8"),
);
const releaseDir = path.join(root, "src-tauri", "target", "release");
const distDir = path.join(root, "dist");

// Tauri benennt die exe je nach Version nach dem Paket- oder dem Produktnamen
const exe = [`${conf.mainBinaryName}.exe`]
  .map((name) => path.join(releaseDir, name))
  .find((file) => fs.existsSync(file));
if (!exe) {
  console.error(
    `Keine exe in ${releaseDir} gefunden. Zuerst "npm run build" ausführen.`,
  );
  process.exit(1);
}

const arch =
  process.arch === "arm64" ? "arm64" : process.arch === "ia32" ? "ia32" : "x64";
const exeName = `${conf.mainBinaryName}-v${conf.version}-win32-${arch}.exe`;

fs.mkdirSync(distDir, { recursive: true });
fs.copyFileSync(exe, path.join(distDir, exeName));
console.log(`  • ${exeName}`);

for (const file of [
  "LICENSE",
  "LICENSE.md",
  "LICENSES.md",
  "THIRD-PARTY-NOTICES.md",
  "CHANGELOG.md",
]) {
  const src = path.join(root, file);
  if (!fs.existsSync(src)) continue;
  fs.copyFileSync(src, path.join(distDir, file));
  console.log(`  • ${file}`);
}
