# PortPilot

![alt text](image.png)

PortPilot kopiert den Inhalt eines Quellordners automatisch auf eingesteckte USB-Sticks –
bis zu sechs gleichzeitig. Gedacht ist es für das Bespielen vieler Sticks mit denselben Dateien,
etwa Präsentationen, Handbücher oder Software in mehreren Sprachen.

Windows-Programm auf Basis von [Tauri 2](https://tauri.app) (Rust), portabel als einzelne `.exe`.

> [!WARNING]
> PortPilot **beschreibt jeden eingesteckten Wechseldatenträger** und kann auf Wunsch vorher ein
> Verzeichnis darauf **löschen**. Vor dem Start der Überwachung alle Sticks und externen Laufwerke
> entfernen, die nicht beschrieben werden sollen.

## Funktionen

- Beliebig viele Quellordner mit eigener Bezeichnung, einer davon ist aktiv.
- Kopieren etwa 1 Sekunde nach dem Einstecken; Statusanzeige je Stick:
  grau (erkannt), gelb (kopiert …), grün (fertig), rot (Fehler).
- Optional: Zielordner auf dem Stick, Verzeichnis auf dem Stick vorher löschen,
  Dateiexplorer nach dem Kopieren öffnen.
- Automatische Wiedergabe von Windows während der Überwachung unterdrücken – ohne die
  Windows-Einstellung zu ändern.
- Protokoll mit Zeitstempeln, helles/dunkles Design.

## Sicherheit

- Warnung beim Programmstart, wenn bereits USB-Datenträger eingesteckt sind.
- Ziel- und Löschverzeichnis müssen relativ zum Stick sein (keine Laufwerksangaben, kein `..`);
  das Stammverzeichnis eines Sticks wird nie gelöscht.
- Verknüpfungen (Junctions, symbolische Links) auf dem Stick werden nicht verfolgt.
- Quellordner und Stick werden direkt vor dem Kopieren geprüft: nur lokale Laufwerke,
  Wechseldatenträger und Netzwerkfreigaben, keine Internet-, FTP- oder WebDAV-Adressen.
- Das Programm lässt sich nicht schließen, solange noch kopiert wird.

## Benutzung

1. `portpilot-v<Version>-win32-x64.exe` in einen beliebigen Ordner legen und starten.
2. Quellordner auswählen, optional Ziel- und Löschverzeichnis festlegen.
3. **Start** klicken und Sticks einstecken.

Die Einstellungen werden in `settings.json` neben der `.exe` gespeichert.
Voraussetzung ist die WebView2-Laufzeit, die in Windows 10 und 11 bereits enthalten ist.

## Selbst bauen

Voraussetzungen: [Node.js](https://nodejs.org), [Rust](https://rustup.rs) und die
[Tauri-Voraussetzungen für Windows](https://tauri.app/start/prerequisites/).

```bash
npm install
npm run dev     # Entwicklung mit automatischem Neuladen
npm run dist    # portable .exe samt Lizenzdateien in dist/
```

## Lizenz

[MIT](LICENSE) © 2026 Oliver Erdelt.
Lizenzen der verwendeten Bibliotheken: [LICENSES.md](LICENSES.md) und
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
