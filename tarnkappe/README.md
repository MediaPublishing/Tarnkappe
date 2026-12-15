# Tarnkappe

[Website](https://tarnkappe.pages.dev/) · [Tarnkappe 0.2.5 herunterladen](https://github.com/MediaPublishing/Tarnkappe/releases/download/v0.2.5/Tarnkappe-0.2.5.dmg)

Mac-App (Rust + egui), die persönliche Daten beim Einfügen in KI-Chats automatisch durch Platzhalter ersetzt und beim Einfügen anderswo wieder die Originalwerte einsetzt. Alles lokal, keine Cloud.

## Erster Start

Öffne in der Einführung oder unter **Übersicht → Demo ansehen** das [Beispiel mit Gmail und ChatGPT](https://tarnkappe.pages.dev/#so-gehts). Mit den Pfeiltasten gehst du vor und zurück. Die Demo arbeitet mit erfundenen Daten und einer vorbereiteten Antwort. Anschließend kannst du in der Einführung selbst kopieren und einfügen.

Für Gmail und ChatGPT im selben unterstützten Browser muss die Tab-Erkennung aktiv sein. Erlaube Tarnkappe in macOS den Zugriff auf den Browser. Mit aktivem Einfüge-Wächter prüft Tarnkappe bei Cmd+V den Tab erneut. Ist die Adresse unbekannt, maskiert Tarnkappe in diesen Browsern vorsorglich auch auf normalen Webseiten. Eine ausdrücklich gesetzte App-Regel hat Vorrang. Prüfe den Text vor dem Senden und wechsle für die Antwort zurück zu Gmail, solange die Zuordnungen noch verfügbar sind.

## Text schwärzen

Füge unter **Text schwärzen** bis zu 12.000 Zeichen ein. Vergleiche Original und Vorschau. Du kannst einzelne Treffer abwählen oder eigene Begriffe ergänzen, einen pro Zeile mit insgesamt bis zu 500 Zeichen. Achte nach Änderungen auf die neue Auswahl. Gleiche Treffer werden gemeinsam geschwärzt. Erkannte Platzhalter bleiben immer ausgewählt.

Bei **Ticket: TK-4821** schlägt die Vorschau auch weitere Vorkommen von **TK-4821** im selben Text vor. Das gilt ebenso für beschriftete Kunden-, Personal-, Fall- und Vorgangsnummern sowie Aktenzeichen. Wenn du den Haken entfernst, siehst du, wie viele erkannte Stellen offen bleiben. Mit **Alle schwärzen** wählst du wieder alle Treffer aus. Die Prüfung läuft lokal und legt keine Zuordnung an. Prüfe unbeschriftete oder ungewöhnlich formatierte Kennungen selbst.

**Geschwärzten Text kopieren** schreibt reinen Text mit Balkenzeichen in die Zwischenablage. Aus diesen Balken kann Tarnkappe die Werte nicht zurückholen. Es entsteht keine neue Zuordnung durch die Vorschau. Das Quelldokument, bestehende Zuordnungen und frühere Kopien bleiben unberührt. Beim Bereichswechsel oder Schließen des Fensters leert die App die Eingabefelder. Prüfe vor der Weitergabe, ob andere Hinweise Rückschlüsse auf Personen erlauben. Diese Funktion bearbeitet keine PDF-Seiten oder Bilder.

## PDF schwärzen

1. Öffne **PDF schwärzen**. Ziehe eine einzelne PDF ins Fenster oder wähle sie über den Dateidialog aus. Die Funktion unter **Dateien** liefert bei PDFs weiterhin eine Textkopie mit Platzhaltern.
2. Kontrolliere die Vorschläge. Die Erkennung nutzt auslesbaren Text, die aktivierten Kategorien, eigene Begriffe und Ausnahmen. Sie kann Angaben übersehen oder falsch zuordnen. Seiten ohne auswertbaren Text, Bilder, Handschrift, QR-Codes und Scans musst du selbst markieren. Tarnkappe führt keine OCR aus.
3. Ziehe großzügige Rechtecke über sensible Stellen. Ein Klick entfernt einen Balken. Mit „Original unter Balken zeigen“ kannst du die Auswahl kontrollieren. Schalte diese Ansicht vor dem Bestätigen aus.
4. Bestätige jede Seite einzeln mit „Seite geprüft“. Änderungen setzen die Bestätigung der betroffenen Seite zurück. Wähle „Kopie speichern …“ und einen freien Dateinamen ohne sensible Angaben. Öffne die Kopie zur Kontrolle und gib nur diese weiter.

Die App rendert die Seiten lokal mit bis zu 216 dpi. Die markierten Pixel werden vor der verlustfreien Kompression durch Schwarz ersetzt. Die neue PDF enthält pro Seite ein undurchsichtiges RGB-Bild. Sie übernimmt keine Text- oder OCR-Ebene, PDF-Kommentare, Formularobjekte, digitalen Signaturen, Anhänge, ursprünglichen Metadaten oder früheren Dateiversionen. Sichtbare, bereits in den Seiteninhalt eingebettete Werte bleiben außerhalb der Balken als Bild lesbar. Kommentare oder darübergelegte Abdeckungen im Original können in der Vorschau fehlen. Prüfe deshalb auch zuvor verdeckte Bereiche.

Die Ausgabe ist eine statische Kopie. Durchsuchen und Auswählen von Text entfallen. Eine spätere OCR kann weiterhin sichtbaren Text erkennen. Bereits gespeicherte Originale bleiben unverändert. Verschlüsselte PDFs werden abgelehnt. Grenzen sind 100 MiB pro Eingang, 200 Seiten und 256 MiB für die komprimierten Seitenbilder bzw. die Ausgabe.

### PDF-Prüfung reproduzieren

Unter macOS im Repository-Stamm mit Python, ReportLab, pypdf, Pillow, Poppler und Tesseract mit englischen Sprachdaten. Diese Tools werden nur für den zusätzlichen Test benötigt.

```sh
export TARNKAPPE_PDF_FIXTURE="$(mktemp -d)"
python3 tarnkappe/scripts/pdf-fixture.py "$TARNKAPPE_PDF_FIXTURE"
cargo test --locked pdf_fixture_roundtrip -- --ignored --nocapture
python3 tarnkappe/scripts/pdf-verify.py "$TARNKAPPE_PDF_FIXTURE"
```

## Mac-Verhalten

- Hell- und Dunkelmodus folgen dem System (Einstellungen › Darstellung: System, Hell, Dunkel).
- **Beim Anmelden öffnen** (Standard an, sichtbar in der Einführung): legt `~/Library/LaunchAgents/ch.tarnkappe.app.plist` an, das die installierte App per `open -g … --args --background` still in der Menüleiste startet. Wirkt nur, wenn Tarnkappe als App-Paket läuft; ausschalten entfernt die Datei.
- Fenster schließen blendet die App aus, sie läuft in der Menüleiste weiter. Ein Doppelklick auf die App oder ein Klick im Dock holt das Fenster zurück.
- Für Bildschirmfotos: `--light`, `--dark`, `--size 900x620`.

## Wie es lokal arbeitet

Standard: feste Regeln direkt in der App (Muster, Prüfziffern für IBAN, Steuer-ID, KVNR usw., Anreden, Grußformeln, Tabellenspalten, Vornamenliste). Kein Server, keine Cloud.

**Optional: lokale KI.** Tarnkappe sucht automatisch nach Ollama (Port 11434) und LM Studio (Port 1234) auf 127.0.0.1 und zeigt das Ergebnis unter Einstellungen › Lokale KI. Eingeschaltet prüft das lokale Modell jede Kopie im Hintergrund und ergänzt, was die Regeln übersehen (Namen mitten im Satz, Firmen, Kunden- oder Aktennummern). Liegt die anonymisierte Fassung schon in der Zwischenablage, wird sie nachgebessert. Jeder Fund muss wörtlich im Text stehen, sonst wird er verworfen. Verbindungen gehen fest kodiert nur an 127.0.0.1. Modell automatisch (bevorzugt qwen, llama3.2, gemma) oder frei wählbar. Gilt auch für Dateien (Text, PDF, Word, Excel, PowerPoint).

## Bedienung

- **Automatik:** Text wie gewohnt kopieren. Ist eine KI-App (ChatGPT, Claude, Gemini, Perplexity …) oder ein KI-Tab im Browser (chatgpt.com, claude.ai, gemini.google.com …) vorne, liegt die anonymisierte Fassung in der Zwischenablage (`[NAME_1]`, `[EMAIL_1]`, `[TELEFON_1]` …). In jeder anderen App liegen die Originale. Kopierte KI-Antworten mit Platzhaltern werden beim Wechsel in Mail & Co. zurückgeschrieben, inklusive HTML/RTF-Formatierung.
- **Apps (eigener Bereich in der Seitenleiste):** pro App eine von drei Stufen: *Anonymisieren* (nur Platzhalter), *Originale* (Platzhalter werden zurückgeschrieben) oder *Nicht anfassen* (Tarnkappe greift nicht ein, z. B. Terminal, Passwort-Manager). Dazu eine Grundregel für alle anderen Apps. Apps per Suche (installierte Programme) oder aus der Liste der gerade geöffneten hinzufügen, keine App-Kennung tippen. Eine Regel für einen Browser gilt für alle seine Tabs. Websites: Liste der KI-Websites und Liste „Nicht anfassen“ (z. B. Online-Banking). Ältere Einstellungen werden übernommen (ausgeschaltete KI-App = Originale). Die Tastenkürzel wirken überall; in „Nicht anfassen“-Apps wird danach der vorherige Inhalt zurückgelegt.
- **Hilfe & Feedback:** Fehler, Idee oder Frage beschreiben, Vorschau ansehen, dann per E-Mail an info@etraininghq.com, als GitHub-Issue oder selbst per Pull Request beitragen ([CONTRIBUTING.md](../CONTRIBUTING.md)). Technische Angaben (Version, macOS, Einstellungen) nur mit Häkchen, nie Inhalte. Dazu die FAQ inklusive DSGVO-Hinweisen.
- **Updates:** einmal am Tag Abfrage der GitHub-Releases (`MediaPublishing/Tarnkappe`, abschaltbar). Installation nur nach geprüfter SHA-256-Summe, Apple-Notarisierung und Team-ID `F7ZC4PZ39V`; Austausch beim Neustart.
- **Menüleiste:** Maskensymbol mit Schalter „Schutz aktiv“, Sofort-Aktionen, Fenster öffnen, Zuordnungen vergessen, Beenden. Fenster schliessen = läuft im Hintergrund weiter.
- **Kürzel:** ⌃⌥⌘V fügt einmalig das Original ein (auch in KI-Apps), ⌃⌥⌘A fügt anonymisiert ein (z. B. in Firefox).
- **Einfüge-Wächter:** prüft jedes Cmd+V, bevor es ankommt (auch Einfügen aus Clipboard-Managern). Braucht *Bedienungshilfen*.
- **Dateien:** ins Fenster ziehen oder in `~/Tarnkappe/Ablage` legen. Ergebnis in `Anonymisiert` bzw. `Wiederhergestellt`. Unterstützt Text, CSV, JSON, HTML, E-Mail (.eml), RTF, Word, Excel, PowerPoint, PDF (als Text). Dateinamen und Autor-Metadaten werden mit anonymisiert.
- **Ganze Ordner:** ins Fenster ziehen oder in `Ablage` legen. Es entsteht ein Ordner mit derselben Struktur in `Anonymisiert` bzw. `Wiederhergestellt`; Ordner- und Dateinamen werden mit ersetzt. Nicht unterstützte Dateien (Bilder, Programme) werden bewusst nicht mitkopiert. Enthält eine Datei Platzhalter, wird der ganze Ordner wiederhergestellt.
- **Was ersetzt wird (Dateien):** „Alles Persönliche“ (Automatik) oder „Nur bestimmte Begriffe“, z. B. `Alfred, Projekt Phoenix`. Im Begriffs-Modus wird nur genau das ersetzt, im Inhalt und im Dateinamen, ohne Gross-/Kleinschreibung zu beachten. Idee aus der Community (Berthold M.).
- **Excel:** Zellen werden einzeln geprüft; Personen-Spalten erkennt Tarnkappe über die echte Tabellenstruktur. Eine Spalte „Name“ zählt nur als Personenspalte, wenn darin auch bekannte Vornamen stehen, damit Länder, Orte oder Anlagennamen stehen bleiben.
- **Rechtsklick im Finder (Schnellaktion):** im Bereich Dateien einmal „Einrichten“ klicken. Danach Rechtsklick auf eine Datei → Schnellaktionen → „Mit Tarnkappe anonymisieren“: der Text (Text, RTF, Word inkl. .doc/.odt, Excel, PowerPoint, PDF) kommt anonymisiert in die Zwischenablage, mit Mitteilung. Technisch ein Automator-Ablauf in `~/Library/Services`, der nur den Dateipfad als Auftrag an die laufende App übergibt und Tarnkappe bei Bedarf im Hintergrund startet. „Entfernen“ legt ihn in den Papierkorb. Idee aus der Community (Berthold M.).
- **Zuordnungen:** nur im Arbeitsspeicher, automatisch vergessen nach 1–24 h oder beim Beenden.

## Clipboard-Manager

Anonymisierte Zwischenstände tragen `org.nspasteboard.TransientType` und `AutoGeneratedType` (nspasteboard.org). Maccy, Paste, Raycast, Alfred, CopyClip und ClipCopy speichern sie deshalb nicht. Das fertige, wiederhergestellte KI-Ergebnis wird normal gespeichert. Passwort-Einträge (`ConcealedType`) und kopierte Dateien bleiben unangetastet.

## Bauen und prüfen

Die App liegt im Unterordner `tarnkappe/`; der Ordner darüber ist nur der Cargo-Arbeitsbereich. Befehle im Ordner `tarnkappe/` ausführen, Kompilate liegen in `.../target/`.

```
cargo build                    # Entwicklungsbau
cargo test                     # Erkennung, Zwischenablage-Ablauf (eigene Test-Zwischenablage), Word-Rundlauf
./scripts/bundle-mac.sh        # dist/Tarnkappe.app mit Symbol, ad-hoc signiert (nur lokal)
NOTARY_PROFILE=<Profil> ./scripts/release-mac.sh   # Developer ID + Hardened Runtime, DMG, Notarisierung, .sha256
../target/debug/tarnkappe --screenshot shots/now.png [--tab home|files|apps|vault|settings] [--onboarding 1|2|3]
TARNKAPPE_QA_SCROLL=600 ../target/debug/tarnkappe --screenshot shots/x.png --tab apps   # weiter unten fotografieren
../target/release/tarnkappe --make-icon assets   # Symbol neu zeichnen
```

Tests nutzen `TARNKAPPE_PASTEBOARD` (benannte Test-Zwischenablage) und `TARNKAPPE_HOME` (Test-Ordner), damit die echte Zwischenablage und `~/Tarnkappe` unberührt bleiben.

## Grenzen

- Erkennung per Regeln und Plausibilitätsprüfung (IBAN-Prüfsumme, Luhn, Namen über Anrede, Gruss, Kopfzeilen, Vornamensliste, E-Mail-Adresse). Namen ohne Kontext können durchrutschen: dafür „Eigene Begriffe“.
- Dateien, die direkt aus dem Finder in einen Chat gezogen werden, sieht Tarnkappe nicht. Immer die Kopie aus `Anonymisiert` verwenden.
- Bilder und gescannte PDFs werden nicht erkannt (kein OCR).
- Browser-Tab-Erkennung per AppleScript: macOS fragt beim ersten Mal pro Browser. Firefox/Zen haben keine Schnittstelle.
- Windows/Linux: kompiliert mit einfacher Zwischenablage, ohne App-/Tab-Erkennung und Wächter.

## Veröffentlichen

1. Version in `Cargo.toml` und `assets/Info.plist` erhöhen.
2. Einmalig: `xcrun notarytool store-credentials <Profil>` (Apple-ID mit App-spezifischem Passwort oder API-Schlüssel).
3. `NOTARY_PROFILE=<Profil> ./scripts/release-mac.sh`, oder einfach **`Notarisieren.command` im Finder doppelklicken**: prüft das Profil (Standard `token-monitor-notary`), legt bei Bedarf ein neues an, notarisiert, heftet das Ticket an und prüft mit Gatekeeper. Ausgabe in `receipts/notarize-output.log`.
4. GitHub-Release `v<Version>` im Repository `MediaPublishing/Tarnkappe` mit `Tarnkappe-<Version>.dmg` und `.dmg.sha256`. Ab dann finden installierte Apps das Update.

## Landingpage

`site/` ist eine statische Seite (HTML, CSS, etwas JS, `_headers` für Cloudflare Pages). Vor dem Livegang: Impressum und Datenschutzerklärung ergänzen, Domain in Meta-Angaben eintragen.
