# Mitmachen bei Tarnkappe

Danke, dass du Tarnkappe verbessern willst.

## Fehler melden oder Ideen vorschlagen

- In der App: **Hilfe & Feedback**. Dort per E-Mail an info@etraininghq.com oder als GitHub-Issue.
- Bitte nie echte Kunden- oder Personendaten in Issues schreiben. Beispieltexte mit erfundenen Werten reichen.

## Code beitragen (Pull Request)

1. Repository forken und einen Branch anlegen.
2. Bauen und testen (Rust, macOS):
   ```
   cargo build
   cargo test
   target/debug/tarnkappe --screenshot /tmp/tarnkappe-preview.png --tab apps
   ```
3. Kleine, gezielte Änderungen mit Test, wo es geht (Erkennung: `tarnkappe/src/detect.rs`, Zwischenablage-Logik: `tarnkappe/src/core.rs`).
4. Pull Request mit kurzer Beschreibung: Was ändert sich für Nutzer, wie hast du es geprüft?

Grundsätze: Alles bleibt lokal. Keine neuen Netzwerkverbindungen außer zu 127.0.0.1 (lokale KI) und der Update-Prüfung bei GitHub.
