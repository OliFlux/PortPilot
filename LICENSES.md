# Lizenzen

PortPilot besteht aus eigenem Code und aus Bibliotheken anderer Autoren mit eigenen Lizenzen.

| Bestandteil                                                                                                        | Lizenz                                                          | Copyright                                                                             |
| ------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------- | ------------------------------------------------------------------------------------- |
| PortPilot: Programmcode (`src-tauri/src/`, `scripts/`), Oberfläche, Symbole (`assets/`, `src-tauri/icons/`, `ui/`) | MIT, siehe [LICENSE](LICENSE)                                   | Copyright (c) 2026 Oliver Erdelt                                                      |
| Rust-Bibliotheken in der `.exe` (u. a. Tauri, serde, regex, chrono, windows-sys)                                   | MIT, Apache-2.0, Unicode-3.0, MPL-2.0, BSD-3-Clause, Zlib u. a. | jeweilige Autoren, siehe [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)             |
| Microsoft Edge WebView2-Laufzeit                                                                                   | Microsoft-Lizenz                                                | Microsoft Corporation – nicht in PortPilot enthalten, wird von Windows bereitgestellt |

`THIRD-PARTY-NOTICES.md` wird mit `npm run notices` aus `Cargo.lock` erzeugt und bei `npm run dist` automatisch
aktualisiert und neben die `.exe` gelegt.
