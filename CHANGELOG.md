# Changelog

Alle wichtigen Änderungen an PortPilot werden in dieser Datei festgehalten.

Das Format orientiert sich an [Keep a Changelog](https://keepachangelog.com/de/1.1.0/),
die Versionsnummern folgen [Semantic Versioning](https://semver.org/lang/de/).

## [1.1.0] - 2026-11-16

Umstellung auf Tauri 2 und frei konfigurierbare Quellen.

### Hinzugefügt

- Beliebig viele Quellordner statt der festen Quellen Deutsch und Englisch.
  - Jede Quelle hat eine frei wählbare Bezeichnung, die direkt in der Zeile bearbeitet wird.
  - Über `+` wird unter der Zeile eine neue Quelle eingefügt, über `−` wird sie gelöscht. Die letzte verbleibende Quelle lässt sich nicht löschen.
  - Die aktive Quelle wird per Optionsfeld gewählt und ist fett hervorgehoben. Ein Wechsel stoppt eine laufende Überwachung.
- Neue Option „Automatische Wiedergabe während der Überwachung unterdrücken“ (standardmäßig an): Solange die Überwachung läuft, öffnet Windows beim Einstecken eines Sticks weder Explorer noch Auswahldialog. Die Windows-Einstellung selbst bleibt unverändert und gilt nach dem Stoppen oder Beenden wieder.
- Die Quellenliste zeigt höchstens zwei Zeilen; ab der dritten Quelle erscheint ein Scrollbalken, damit das Fenster nicht mitwächst.

### Geändert

- Umstellung von Electron auf Tauri 2: Die Programmlogik (USB-Überwachung, Kopieren, Prüfungen, Einstellungen) ist jetzt in Rust umgesetzt. Die portable `.exe` ist dadurch deutlich kleiner und benötigt die in Windows enthaltene WebView2-Laufzeit.
- Das Programmfenster ist etwas breiter (850 statt 800 Pixel), damit die Quellenzeilen Platz haben.
- In `settings.json` werden die Quellen jetzt als Liste (`sources`) mit der gewählten Quelle (`selected-source`) gespeichert.
- Jede Datei wird direkt nach dem Kopieren vollständig auf den Stick geschrieben, statt im Windows-Schreibcache zu bleiben. Grün bedeutet damit: Die Daten sind wirklich auf dem Stick.
- Neben der `.exe` liegt jetzt `THIRD-PARTY-NOTICES.md` mit den Lizenzen aller verwendeten Bibliotheken.

### Sicherheit

- Verknüpfungen (symbolische Links, Junctions) auf dem Stick werden nicht mehr verfolgt: Führt der Ziel- oder Löschpfad über eine Verknüpfung oder ist eine zu überschreibende Datei bzw. ein Ordner eine Verknüpfung, bricht der Vorgang mit Fehler ab. So kann ein präparierter Stick nicht dazu führen, dass außerhalb des Sticks gelöscht oder geschrieben wird.
- Aus dem Info-Dialog lässt sich nur noch die Projektseite öffnen, keine beliebigen Adressen.

### Aktualisierung von 1.0.0

- Eine vorhandene `settings.json` wird weiterverwendet: Die bisherigen Ordner für Deutsch und Englisch werden automatisch als die Quellen „Deutsch“ und „Englisch“ übernommen.

## [1.0.0] - 2026-10-16

Erste Version von PortPilot als Electron-Anwendung (Neuumsetzung der bisherigen Python-Version).

### Hinzugefügt

- Automatisches Kopieren eines Quellordners auf eingesteckte USB-Sticks, etwa 1 Sekunde nach der Erkennung.
- Gleichzeitige Überwachung von bis zu 6 USB-Sticks mit Statusanzeige je Platz:
  grau (erkannt), gelb (kopiert …), grün (fertig), rot (Fehler).
- Zwei Quellordner (Deutsch / Englisch), zwischen denen umgeschaltet werden kann.
- Optionaler Zielordner auf dem Stick; ohne Zielordner wird ins Stammverzeichnis kopiert.
- Optionales Löschen eines Verzeichnisses auf dem Stick vor dem Kopieren.
- Option, den Dateiexplorer nach dem Kopieren zu öffnen.
- Start/Stop der Überwachung mit Statusanzeige und Protokoll mit Zeitstempeln.
- Helles, dunkles und automatisches Design (folgt der Windows-Einstellung).
- Info-Dialog mit Versionsnummer.
- Einstellungen werden in `settings.json` neben der `.exe` (portable) gespeichert.

### Sicherheit

- Beim Programmstart Warnung, wenn bereits USB-Datenträger eingesteckt sind, damit kein wichtiger Datenträger beschrieben wird.
- Ziel- und Löschverzeichnis müssen relativ zum Stick sein: keine Laufwerksangaben, kein führendes `\`, keine `.`/`..`, nur erlaubte Zeichen. Das Stammverzeichnis des Sticks kann nie gelöscht werden.
- Quellordner und Stick werden unmittelbar vor dem Kopieren geprüft: erlaubt sind nur lokale Laufwerke, Wechseldatenträger und Netzwerkfreigaben, keine Internet-, FTP- oder WebDAV-Adressen.
- Ungültige Ordnerangaben werden direkt in der Oberfläche angezeigt und verhindern den Start.
- Es kann nur eine Instanz des Programms gleichzeitig laufen.
- Das Programm lässt sich nicht schließen, solange noch kopiert wird.
