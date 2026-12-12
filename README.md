# Tarnkappe

Tarnkappe ersetzt persönliche Daten beim Einfügen in AI-Chats durch Platzhalter und stellt die Originale bei Bedarf wieder her. Die Verarbeitung läuft lokal auf deinem Mac.

[Für Mac herunterladen](https://github.com/MediaPublishing/Tarnkappe/releases/download/v0.2.2/Tarnkappe-0.2.2.dmg) · v0.2.2 · 10,3 MB · Apple Silicon, macOS 12 oder neuer

[Website](https://tarnkappe.pages.dev/) · [Anleitung](tarnkappe/README.md) · [Mitmachen](CONTRIBUTING.md)

## Von Gmail zu ChatGPT und zurück

[30 Sekunden Demo ansehen](https://tarnkappe.pages.dev/#so-gehts) oder in der App unter **Übersicht → Demo ansehen** selbst ausprobieren. Die Demo nutzt erfundene Daten und eine vorbereitete Antwort. Die Zuordnungen entstehen lokal.

[![Die ursprüngliche Gmail-Nachricht und der Text mit Platzhaltern in ChatGPT](tarnkappe/site/assets/tarnkappe-demo.webp)](https://tarnkappe.pages.dev/#so-gehts)

## Screenshots

**Übersicht** mit Schutzstatus und Verlauf

![Tarnkappe-Übersicht mit Schutzstatus und Verlauf](tarnkappe/site/assets/uebersicht-022.webp)

**App-Regeln** für Anonymisierung, Originale und Ausnahmen

![Tarnkappe-Regeln pro App](tarnkappe/site/assets/apps.webp)

**Dateien** lokal anonymisieren und wiederherstellen

![Dateiansicht von Tarnkappe](tarnkappe/site/assets/files.webp)

## Bauen und testen

Unter macOS mit Rust im Stammverzeichnis ausführen.

```sh
cargo build --locked
cargo test --locked
```

Lizenz [GPL-3.0-or-later](LICENSE).
