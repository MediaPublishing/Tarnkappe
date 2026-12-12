# Text schwärzen · Kennnummern prüfen

Der Branch basiert auf dem Fix-Commit 7d7b2e9c60b176d6c68ea7e55613f75b378533e9. Keine neue Bibliothek, Verbindung, Einstellung oder Änderung an der allgemeinen Erkennung. Der Umfang ist die permanente Textkopie unter „Text schwärzen“.

## Abnahmekriterien

* Bei „Ticket: TK-4821“ und einer späteren Wiederholung „tk-4821“ sind beide Stellen in der Vorschau geschwärzt. Die Liste zeigt eine Gruppe mit zwei Vorkommen.
* Ein Klick auf den Treffer gibt beide Stellen frei. Die Vorschau nennt die Zahl sichtbar gelassener Fundstellen. „Alle schwärzen“ stellt die sichere Auswahl wieder her. Platzhalter bleiben gesperrt.
* Eindeutig beschriftete Kunden-, Personal-, Fall- und Vorgangsnummern sowie Aktenzeichen werden im gleichen Text vorgeschlagen. Keine Suche im nächsten Absatz, keine neue Regel für beliebige Zahlen, Kalenderdaten, Versionen oder unbeschriftete Codes. Globale Ausnahmen bleiben wirksam. Eigene Angaben für diesen Text haben Vorrang.
* Die Kopie enthält exakt die Vorschau. Die neue Erkennung legt keine Zuordnungen an und befragt kein Modell. Beim Verlassen wird die Auswahl wie bisher verworfen.
* Prüfung mit synthetischen Beispielen im echten egui-Eingabefeld und auf dem privaten Test-Pasteboard. Sichtprüfung im Screenshotmodus bei 1000 × 700 und 900 × 620, hell und dunkel.

Die Muster sind bewusst begrenzt. Kontext wie seltene Berufsbezeichnungen oder eine ungebräuchliche Schreibweise einer Kennnummer muss der Nutzer weiterhin selbst prüfen.

## Ergebnis

36 Tests bestanden, 8 gezielt ausgefiltert, 1 ignoriert. Der Test paste_toggle_reselect_and_copy_in_text_tab betätigt das Eingabefeld, die Gruppenauswahl, „Alle schwärzen“ und die Kopierfunktion über egui. Der Inhalt des privaten macOS-Pasteboards stimmt mit der Vorschau überein. Der Wechsel zur Übersicht leert das Formular. Alle vier Bildschirmfotos des lokalen Builds wurden geprüft. Original, Vorschau, Gruppenzähler und Kopierknopf sind beim Beispiel auch bei 900 × 620 vollständig zu sehen. Kein manueller Systemtest mit fremden Apps.
