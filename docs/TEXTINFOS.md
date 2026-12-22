# Aufgehobene Textinfos

Jo möchte keine erklärenden Texte in der Oberfläche (22.12.2026). Diese Hinweise sind
deshalb nicht mehr zu sehen. Ihr Wortlaut steht weiter in den Sprachdateien
(`src/lib/i18n/locales/<datei>.ts`, Schlüssel in der ersten Spalte), bis sich ein
guter Ort dafür findet, etwa eine Hilfe-Seite, ein Fragezeichen-Knopf oder ein
Tooltip.

| Schlüssel | Wo er stand | Text |
|---|---|---|
| `calendar.bandHint` | Kalender, über dem Tagesband | waagerecht scrollen für frühere Jahre; Rahmen gehen über den Jahreswechsel |
| `grid.diveHint` | Ablageraster beim Ziehen | Kurz über einem Ordner verweilen öffnet ihn. Dateien schütteln öffnet dieses Raster. |
| `reader.panel.hint` | Projektdateien-Panel | Auf die Map ziehen legt eine Karte an; rechter Kartenrand verknüpft. Karte hierher ziehen verknüpft sie mit der Datei. |
| `mapview.hint` | Kartenansicht, unten | Klick auf einen Marker wählt die Fotos aus |
| `board.notes.hint` | Notizen-Thread | Auf die Map ziehen oder „Platzieren“ legt in die Mitte. Karten der Map kommen mit „In den Thread“ hierher zurück. |
| `panel.insteadHint` | Rechtsklick-Menü der Panel-Knöpfe | Neben der Seitenleiste haben höchstens zwei Bereiche Platz: ein neues Panel schließt die anderen. |
| `preview.keysHint` | Vorschau-Spalte ohne Auswahl | ↑ ↓ blättert, Leertaste zeigt groß. |
| `reader.hint` | Kopf des Lesefensters | Text markieren und auf die Map ziehen |
| `leinwand.hint` | Leinwand, unten | Klick auf einen Ordner öffnet ihn daneben. Dateien zwischen Fenstern ziehen verschiebt sie (mit {key} kopieren). Leere Fläche ziehen verschiebt die Ansicht. |
| `sizeselect.hint` | Auswahl nach Größe | Markiert in der aktuellen Ansicht – entspricht „{pattern}“ im Auswahlfeld. |
| `board.story.hint` | Story-Panel | Präsentation: Pfeiltasten/Leertaste blättern, O zeigt alles, Esc beendet. Im Wiki wird jede Story ein Story-Tiddler für das Pinboard. |
| `webpane.startInfo` | Startseite des Web-Fensters | Das Web-Fenster hat eigene Cookies und Logins, getrennt von deinem Browser, und keinen Zugriff auf brausa oder deine Dateien. Downloads und gespeicherte Seiten landen im offenen Projekt (bzw. im aktuellen Ordner). „Auf die Map“ legt die Markierung als Karte mit Link auf die Projektmap. |
| `webpane.startLocal` | Startseite des Web-Fensters | Lokale Webseiten: Rechtsklick auf eine HTML-Datei → „Im Web-Fenster öffnen“. |
| `settings.hiddenHint` | Einstellungen, unter „Ausgeblendete Formate“ (jetzt nur als Tooltip) | Dateien dieser Endungen werden nicht angezeigt. „Systemdateien zeigen“ blendet sie wieder ein. |
| `panel.dragHint` | Fußzeile des zweiten Panels | Ziehen verschiebt, mit ⌥/Strg kopieren |

Geblieben sind Zustandsmeldungen (z. B. „Kann nicht abgespielt werden“, „Lädt …“,
leere Map) und die Unterzeilen der Knöpfe im Unterordner-Dialog.
