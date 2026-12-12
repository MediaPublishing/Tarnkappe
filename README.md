# Tarnkappe

Tarnkappe ersetzt persönliche Daten beim Einfügen in AI-Chats durch Platzhalter und stellt die Originale bei Bedarf wieder her. Die Verarbeitung läuft lokal auf deinem Mac.

[Für Mac herunterladen](https://github.com/MediaPublishing/Tarnkappe/releases/download/v0.2.4/Tarnkappe-0.2.4.dmg) · v0.2.4 · 10,4 MB · Apple Silicon, macOS 12 oder neuer

[Website](https://tarnkappe.pages.dev/) · [Anleitung](tarnkappe/README.md) · [Mitmachen](CONTRIBUTING.md)

## Von Gmail zu ChatGPT und zurück

[30 Sekunden Demo ansehen](https://tarnkappe.pages.dev/#so-gehts) oder in der App unter **Übersicht → Demo ansehen** selbst ausprobieren. Die Demo nutzt erfundene Daten und eine vorbereitete Antwort. Die Zuordnungen entstehen lokal.

[![Die ursprüngliche Gmail-Nachricht und der Text mit Platzhaltern in ChatGPT](tarnkappe/site/assets/tarnkappe-demo.webp)](https://tarnkappe.pages.dev/#so-gehts)

## Eine Textkopie zum Weitergeben

Unter **Text schwärzen → Beispiel laden** siehst du, wie du einen Supportfall ohne Kontaktdaten weitergeben kannst. Korrigiere die Treffer oder ergänze einen eigenen Begriff. Die kopierten Balken bleiben auch beim Einfügen in Mail erhalten. [Die drei Ansichten vergleichen](https://tarnkappe.pages.dev/#schwaerzen).

![Text schwärzen mit Vorschau und einzeln wählbaren Treffern](tarnkappe/site/assets/text-schwaerzen.webp)

## PDF schwärzen

Prüfe die Vorschläge auf jeder Seite und ziehe zusätzliche Balken über vertrauliche Bereiche, auch auf Scans. Die neue PDF enthält nur die bereinigten Seitenbilder. In den markierten Bereichen werden die Pixel ersetzt. Textsuche, Formularfunktionen und digitale Signaturen entfallen. Das Original bleibt unverändert.

[Geschwärzte Beispiel-PDF](tarnkappe/site/assets/beispiel-geschwaerzt.pdf) · [Anleitung und Prüfverfahren](tarnkappe/README.md#pdf-schwärzen)

![PDF schwärzen mit Vorschau der markierten Kontaktdaten](tarnkappe/site/assets/pdf-schwaerzen.webp)

## Screenshots

**Übersicht** mit Schutzstatus und Verlauf

![Tarnkappe-Übersicht mit Schutzstatus und Verlauf](tarnkappe/site/assets/uebersicht-024.webp)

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
