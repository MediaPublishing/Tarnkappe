# Tarnkappe · lokales Review vom 12.12.2026

Basis für alle Zeilenangaben ist `c0a24ce45e1590e728cd29ede597fa8ffe86629e` in MediaPublishing/Tarnkappe. Pfade relativ zu `tarnkappe/src`. Das Review deckt die folgenden Pfade ab. Es ist kein vollständiges Sicherheitsaudit.

## Reproduziert und behoben

| Schwere | Fundstelle auf der Basis | Wirkung und Änderung |
| --- | --- | --- |
| Hoch | detect.rs 109–112, 979–994, 1530–1564 | Der eigene Begriff „example“ ließ bei nordlicht@example.org den lokalen Teil und die Endung sichtbar. Reguläre Treffer zuerst auflösen, eigene Begriffe über die vollständigen Treffer legen. Rückweg mit derselben Adresse getestet. |
| Hoch | core.rs 518–561, 648–690, 757 und ui.rs 1174–1181, tray.rs 81 | Ein App-Wechsel konnte nach dem Vergessen die vorberechnete Klartextfassung zurückschreiben. Einzelnes, vollständiges und zeitbedingtes Vergessen verwerfen diese Fassung und die Modellhinweise. Verbleibende Zuordnungen funktionieren weiter. Das verändert keine externen Verläufe. |
| Hoch | core.rs 500–540, 603–619, 746–750, 1035–1054 | Auch während einer Pause konnten Kopien in die optionale lokale Modellwarteschlange gelangen. Leertext ließ den alten Auftrag stehen. Jetzt nur Kopien aus der normalen Zone bei aktivem Schutz vormerken. Nur die Kennung speichern, jeweils einen Auftrag starten, Kopie und Freigabe vor Verarbeitung und Ergebnisübernahme prüfen. Nach dem Fortsetzen wird die vorgefundene Kopie regelbasiert geprüft. |
| Mittel | files.rs 79–85, 151–165, 440–480 | Bei „Nur bestimmte Begriffe“ erhielt das aktivierte Modell unnötig den Text. Die Treffer konnten andere Kopien beeinflussen. Der Modus überspringt jetzt diesen Schritt. Ein lokales Testmodell prüft den Unterschied zum regulären Dateimodus. |
| Mittel | detect.rs 1131–1136, 1158–1167 | „Tel: 1234567“ verschluckte die Folgezeile mit 2026. Ohne Zeilenübergriff erkannte die Ortsregel „2026 Version“ als PLZ und Ort. Die Telefonnummer darf sieben Ziffern enthalten, die Folgezeile „2026 Version 0.2.4“ bleibt erhalten. |

## Weitere geprüfte Grenzen

* main.rs 54–100 trennt die Vorschau von aktiver App, gespeicherten Einstellungen und Systemintegration. core.rs 882–910 prüft vor dem Einfügen die aktive App. platform.rs 211–232 trennt Tests vom allgemeinen Pasteboard. Beim Kürzel in core.rs 975–1031 schützt ein zusätzlicher Zählervergleich vor dem Einfügen und Zurückschreiben veralteter Kopien.
* llm.rs 36–41 und 190–201 verbinden sich per Loopback. Eine bereits gestartete Anfrage kann nach einer Pause lokal weiterlaufen. Verspätete Ergebnisse werden verworfen. **Restrisiko mittel**. Ein laufender Mehrteiler hat keine Abbruchprüfung zwischen Textblöcken. Modellprotokolle liegen außerhalb der App. Die Einstufung einer Kopie hängt weiterhin von der beobachteten Vordergrund-App ab.
* quick.rs 1–7 und 227–257 nutzen für die Finder-Aktion absichtlich umkehrbare Platzhalter. files.rs 267–290 überspringt Symlinks beim Ordnerdurchlauf. **Restrisiko mittel**. Die alten Dateiexporte in files.rs 440–490 verwenden normale Dateischreibzugriffe nach Namenswahl. Bei gleichzeitigen Jobs sollte die Zieldatei exklusiv reserviert werden.
* Die permanente Textkopie in redact.rs 57–150 sperrt Platzhalter und schreibt Klartext ohne Zuordnungen. PDF als Text in files.rs ist ein anderer Weg als der bildbasierte PDF-Export in pdf.rs 118–134, 222–310. Letzterer schreibt ein neues Dokument mit überschriebenen Pixeln und exklusiver Zieldatei. Unmarkierte sichtbare Angaben bleiben lesbar.
* updater.rs 62–85, 216–249 prüft HTTPS-Ziele, Prüfsumme, Gatekeeper, Signatur und Entwicklerteam. feedback.rs 108–147 erzeugt Links für die Übergabe an externe Programme. Beides nur im Code geprüft.
* **Niedrig**. Im Checkout kein versionierter CI-Workflow gefunden. Ein reproduzierbarer macOS-Testlauf mit synthetischen Fixtures ist vor einer Übernahme sinnvoll. Keine Automation angelegt.

## Lokale Abnahme

`cargo test --offline --locked -- --skip files::tests --skip quick::tests --skip only_checked_pages_and_no_original_overwrite --skip apps::tests --test-threads=1`

Private Testzwischenablage, lokale Modellattrappe und synthetische Texte. Basis 25 bestanden. Negativkontrollen im Verlauf für Überlappung, Vergessen, Warteschlange, Pause, Telefon und Dateimodus. Keine produktiven Dienste oder echten Dokumente verwendet. Acht Tests mit Dateibereinigung, Systeminventar oder fremder Datei herausgefiltert, ein separater PDF-Fixture-Test ignoriert. Keine reale Tastatureingabe über Bedienungshilfen, keine Finder-Installation und kein Update durchgeführt. Die unveränderten PDF-Pixeltests sind Bestandteil der Auswahl.

Nach den Korrekturen bestanden 33 Tests bei unveränderter Auswahl der Ausschlüsse.
