# Projekt-Prompt: „Gaukler“ – eine scriptbare Point-&-Click-Engine mit Beispielspiel „Wabbel Must Go!“

> **Status:** Entwurf v0.7 – wird iteriert. Wenn dieses Dokument fertig ist, ist es der vollständige Auftrag
> an den implementierenden Agenten. Alles, was hier steht, ist verbindlich; alles, was offen ist, steht in
> Abschnitt 24 („Offene Fragen“). Der Agent liest das ganze Dokument, bevor er beginnt.
>
> Dieses Dokument ist deutsch geschrieben. Code, Kommentare, Dokumentation im Repo, Spieler-UI und **alle
> Spieltexte sind englisch.** Zitate von Spieltexten in diesem Dokument sind deshalb englisch.

---

## 1. Auftrag und Leitprinzipien

Baue **Gaukler**, eine Engine für Point-&-Click-Abenteuer im Stil der LucasArts-SCUMM-Spiele (Maniac Mansion,
Monkey Island 2, Day of the Tentacle, Thimbleweed Park), und damit das Beispielspiel **„Wabbel Must Go!“**.

- Der **Rahmen** ist in **Rust** geschrieben und zeichnet mit **winit + softbuffer** in einen 320×240-Pixel-Puffer.
- Das **Spiel** ist vollständig in **JavaScript** geschrieben (QuickJS über **rquickjs**), mit einer internen
  DSL für Räume, Objekte, Akteure, Gegenstände, Dialoge, Cutscenes, Musik und Geräusche. Die Engine kennt kein
  einziges Detail des Beispielspiels; jedes andere Abenteuer muss sich ohne Rust-Änderung bauen lassen.
- **Live-Entwicklung:** Während das Spiel läuft, kann man Scripte, Bilder, Klänge, Musik, Raumdaten und den
  Font ändern. Die Engine bemerkt das selbst und lädt nach, **ohne den Spielzustand zu verlieren**.
- Ein eingebauter **Inspektor** zeigt den gesamten Spielzustand und erlaubt, ihn zu ändern.
- Ein eingebauter **Raum-Editor** erlaubt, klickbare Bereiche, Laufflächen, Positionen und Tiefenlinien direkt
  auf der Bühne zu zeichnen.
- Inspektor, Konsole und Editor-Werkzeuge leben in einem **zweiten nativen Fenster** im selben
  Retro-Pixel-Look wie das Spiel.
- **Musik und Geräusche von Anfang an:** Stimmungsmusik pro Raum, Effekte auf Aktionen, Schrittgeräusche.

Leitprinzipien (bei Zielkonflikten in dieser Reihenfolge):

1. **Zustand ist Daten.** Der gesamte veränderliche Spielzustand liegt in Rust, ist JSON-serialisierbar und
   hat eine stabile Struktur. JavaScript hält keinen Zustand. Daraus folgen Hot Reload, Inspektor,
   Speichern/Laden und Tests fast von selbst.
2. **Definition ≠ Zustand.** Scripte *definieren* (Namen, Bilder, Reaktionen, Standardwerte). Der Zustand
   *überlagert* nur, was sich zur Laufzeit geändert hat. Ändert man im Script einen Standardwert, wirkt das
   sofort überall dort, wo der Zustand ihn nicht überschrieben hat.
3. **Fehler halten das Spiel nicht an.** Ein Script-Fehler bricht nur die betroffene Aktion ab, erscheint im
   Dev-Modus sichtbar mit Datei und Zeile, und das Spiel läuft weiter.
4. **Platzhalter statt Blockade.** Fehlt ein Bild, zeichnet die Engine einen beschrifteten Platzhalter in
   sinnvoller Größe; fehlt ein Klang, bleibt es still (mit Warnung). Das Spiel ist von Anfang an ohne echte
   Grafik und ohne Audiodateien durchspielbar.
5. **Text-Formate, wo es geht.** Font, Klangeffekte und Musik haben (auch) menschen- und KI-lesbare
   Textformate, damit man sie im Editor bearbeiten und live nachladen kann.
6. **Klein und lesbar.** Wenige Abhängigkeiten, kein ECS, kein Framework. Klare Module, Tests für die
   kniffligen Teile.

Lokalisierung ist kein Thema (siehe Nicht-Ziele); Spieltexte stehen direkt in den Scripten.

---

## 2. Begriffe (SCUMM-Vokabular und wie Gaukler es nennt)

| Begriff | Bedeutung |
|---|---|
| **Raum** (`room`) | Eine Szene: Hintergrundbild, darin Objekte, Akteure, Laufflächen. Kann breiter als 320 px sein und scrollt dann. |
| **Objekt** (`object`) | Etwas Anklickbares in einem Raum: Tür, Glocke, Brunnen, Ausgang. Hat einen Namen, einen **Hotspot** (Klickfläche), eine **Laufziel-Position** und Blickrichtung, und optional **Zustandsbilder**. |
| **Zustandsbild** | In SCUMM „object image“: ein Bild, das über den Hintergrund gezeichnet wird und vom Objektzustand abhängt (Tür `closed` / `open`). Kann auch eine kleine Animation sein. Das ist es, was umgangssprachlich oft „Sprite“ genannt wird. |
| **Akteur** (`actor`) | Eine Figur, die laufen, sprechen und animiert werden kann: Helden und NSCs. |
| **Kostüm** (`costume`) | Die Animationen eines Akteurs (stehen, laufen, sprechen, Spezialanimationen) je Richtung, inklusive Ereignissen wie Schrittgeräuschen. |
| **Gegenstand** (`item`) | Etwas im Inventar. Hat ein Icon. Kann in der Welt auch als Objekt existieren (aufheben = Objekt verschwindet, Gegenstand ins Inventar). |
| **Verb** | Befehl aus dem Verb-Feld (§11). „Walk to“ ist implizit und hat keinen Knopf. |
| **Standardverb** | Das Verb, das ein Klick auf einen Hotspot ausführt, wenn kein Verb gewählt ist. |
| **Satzzeile** | Zeile zwischen Bühne und Verben, die den entstehenden Befehl zeigt: „Use mace with shift bell“. |
| **Lauffläche** (`walk area`) | Polygone (mit Löchern), auf denen Akteure laufen dürfen. In SCUMM „walkboxes“. |
| **Baseline** | Y-Linie, die bestimmt, ob ein Objekt vor oder hinter einem Akteur gezeichnet wird. So entstehen Vordergrundelemente, hinter denen man herläuft („walk-behinds“). |
| **Skalierung** | Akteure werden je nach Y-Position kleiner (weiter hinten) oder größer. |
| **Cutscene** | Ein Script, während dessen der Spieler keine Kontrolle hat; mit Esc überspringbar. |
| **Dialogbaum** | Gespräch, bei dem der Spieler aus einer Liste von Sätzen wählt. |
| **Party** | Die drei Helden. Man steuert immer einen aktiven Helden; die anderen folgen ihm. |
| **Musik / Atmo / Effekt** | Musik: Stück pro Raum oder Situation, überblendet. Atmo (ambience): Geräuschteppich pro Raum (Tropfen, Kneipenlärm). Effekt (sfx): einzelnes Geräusch zu einer Aktion. |

---

## 3. Technischer Rahmen

- **Rust**, Edition 2024 (das Repo existiert bereits: `Cargo.toml` mit Paket `adventure`, leere `main.rs`).
  Das Binary heißt `gaukler` (über `[[bin]]`), das Paket darf `adventure` bleiben.
- **Crates** (aktuelle Versionen prüfen; nichts weiteres ohne guten Grund):
  - `winit` + `softbuffer` – Fenster (zwei: Spiel und Dev), Pixelpuffer, Maus, Tastatur; auf macOS,
    Windows und Linux gleich (anfangs `minifb`, ersetzt wegen eines macOS-Fokusfehlers).
  - `rquickjs` – QuickJS-Bindung (mit Promise-/Modul-Unterstützung); Feature `scripting`, nur nativ.
  - `web-time` – Uhr, die auch im Browser funktioniert (`std::time::Instant` stürzt dort ab).
  - nur für den Browser (wasm): `wasm-bindgen` + `js-sys` – die Skripte laufen in der JS-Engine des
    Browsers (siehe §12.5).
  - `image` (nur PNG-Feature) – Laden und Schreiben von Bildern.
  - `png` – Schreiben indizierter PNGs (8-Bit-Palette) im `assettool`.
  - `rodio` – Audioausgabe und Mischen; Dekodierung von OGG Vorbis und WAV.
  - `notify` + `notify-debouncer-mini` (oder vergleichbar) – Dateiüberwachung.
  - `serde`, `serde_json` – Zustand, Raumdaten, Kostüme, Speicherstände.
  - `anyhow` – Fehlerbehandlung.
- Zielplattform zuerst **macOS**, darf aber nichts Plattformspezifisches enthalten (Linux/Windows sollen
  später einfach funktionieren).

Kommandozeile:

```
gaukler <game-dir> [--dev] [--scale N] [--dev-scale N] [--mute] [--load <slot>] [--resume]
gaukler <game-dir> --headless --test <name>    # automatisierter Durchlauf, siehe §19
gaukler <game-dir> --headless --shot <file.png> [--room <id>] [--state <json>]   # Einzelbild rendern
cargo run --bin assettool -- <command> …        # Asset-Pipeline, siehe §20
```

---

## 4. Projektstruktur

```
adventure/
├── Cargo.toml
├── PROMPT.md                  # dieses Dokument
├── src/
│   ├── main.rs                # CLI, Start, Hauptschleife (pollt beide Fenster)
│   ├── app.rs                 # Spielmodi (Spiel, Dialog, Cutscene, Editor), Eingabeverteilung
│   ├── gfx/                   # Framebuffer, Blitting mit Alpha, Spiegeln, Skalieren, Primitive, Platzhalter
│   ├── text/                  # Font-Format, Laden, Messen, Umbrechen, Zeichnen (mit Kontur)
│   ├── ui/                    # Widgets: Button, Label, TextBox, ListBox, TreeView, InventoryGrid, Portrait, Layout
│   ├── world/                 # Zustand (serde), Definitionen-Registry, Auflösung Definition+Zustand
│   ├── room/                  # Raumdaten (JSON), Hit-Tests, Z-Sortierung, Kamera
│   ├── actor/                 # Kostüme, Animation, Animationsereignisse, Bewegung, Skalierung
│   ├── path/                  # Laufflächen-Geometrie und Wegfindung
│   ├── audio/                 # Mixer-Anbindung, Musik/Atmo/Effekte, Synthesizer für .sfx und .song
│   ├── script/                # rquickjs-Bridge, native Funktionen, Task-Verwaltung
│   ├── assets/                # Asset-Cache (Bilder, Klänge, Kostüme, Font), Platzhalter, Hot Reload
│   ├── watch.rs               # Dateiüberwachung → Reload-Ereignisse
│   ├── dev/                   # Dev-Fenster: Inspektor, Konsole, Raum-Editor-Werkzeuge, Overlays
│   ├── save.rs                # Speichern/Laden/Snapshots, Einstellungen
│   ├── headless.rs            # Headless-Lauf, Tests, Screenshots
│   └── bin/assettool.rs       # Asset-Pipeline (Bildaufbereitung, Audio-Vorschau/Export)
├── engine/
│   ├── prelude.js             # JS-Teil der DSL (ins Binary eingebettet; im Dev-Modus von hier geladen und live nachgeladen)
│   └── API.md                 # Script-API-Referenz (vom Agenten gepflegt)
└── games/
    └── wabbel/
        ├── game.js            # Spiel-Metadaten, Party, Verben, Startraum, Theme, globale Standardreaktionen
        ├── scripts/           # alle weiteren .js-Dateien, beliebig verschachtelt
        │   ├── actors/…  items.js  dialogs/…  rooms/…  tests/…
        ├── rooms/             # <id>.room.json – Geometrie, vom Raum-Editor geschrieben
        ├── assets/
        │   ├── backgrounds/  objects/  costumes/  items/  portraits/  ui/
        │   ├── fonts/gaukler7.font
        │   ├── music/        # *.song (Text) oder *.ogg
        │   ├── ambience/     # *.ogg / *.wav / *.song
        │   └── sfx/          # *.sfx (Text) oder *.wav / *.ogg
        ├── raw/               # Original-Ausgaben der Bildgenerierung + prompts.md (nicht vom Spiel geladen)
        └── saves/             # Speicherstände, Snapshots, dev-autosave.json, settings.json (in .gitignore)
```

---

## 5. Darstellung, Bildschirmaufteilung, Fenster

- Logische Auflösung **320×240**, Bildschirm in 24-Bit-Farbe, PNG mit Alpha. **Jedes einzelne Bild-Asset hat
  höchstens 256 Farben** (eigene Palette pro Bild, siehe §20); der zusammengesetzte Bildschirm darf mehr haben. Pixel
  bleiben scharf: Skalierung nur ganzzahlig per Nearest-Neighbor (Standard ×3, `--scale`).
- Feste Logik-Rate 60 Hz; Rendern einmal pro Logik-Tick.
- Der Betriebssystem-Cursor wird ausgeblendet; die Engine zeichnet einen eigenen Pixel-Cursor (Fadenkreuz, das
  über einem Hotspot hervorgehoben wird; konfigurierbar als PNG).

### Spielfenster – Standard-Layout
Bühne **320×160**, darunter **80 px** für Satzzeile, Verben, Inventar und Party. Alle Maße in Pixeln; das Spiel
kann das Layout in `game.js` überschreiben.

```
y=0   ┌───────────────────────────────────────────────────────────────┐
      │ Bühne 320×160 – der Raum, scrollt, wenn er größer ist;        │
      │ Kamera folgt dem aktiven Helden                               │
y=160 ├───────────────────────────────────────────────────────────────┤
      │ Satzzeile 320×12   „Use mace with shift bell“                 │
y=172 ├──────────────────────┬──┬──────────────────┬────┬─────────────┤
      │ Verben 3×3           │  │ Inventar 4×2     │ ▲  │ Party       │
      │ x 0–149, je 50×22    │  │ x 152–279        │ ▼  │ x 294–319   │
      │                      │  │ Felder 32×32     │12px│ 3 Porträts  │
      │                      │  │                  │    │ je 26×22    │
y=240 └──────────────────────┴──┴──────────────────┴────┴─────────────┘
```

- Im **Dialogmodus** ersetzt eine Liste der Antwortmöglichkeiten die Satzzeile, die Verben und das Inventar
  (Bereich 320×80), mit Scrollpfeilen, wenn sie nicht passt.
- Während einer **Cutscene** ist der untere Bereich leer (oder abgedunkelt), der Cursor ausgeblendet.

### Dev-Fenster
- Mit `--dev` öffnet die Engine ein **zweites natives Fenster** „Gaukler Dev“: logisch **480×360**,
  Standard-Skalierung ×2 (`--dev-scale`), gezeichnet mit demselben Pixel-Font und denselben Widgets wie das
  Spiel (eigenes, dunkles Dev-Theme). Inhalt siehe §17.
- Die Hauptschleife aktualisiert und pollt beide Fenster pro Tick; Tastaturkürzel des Dev-Modus funktionieren
  in beiden Fenstern. Schließen des Dev-Fensters beendet das Spiel nicht; `F2` öffnet es wieder.
- In **M0** wird geprüft, dass zwei Fenster auf macOS zuverlässig funktionieren. Falls nicht:
  Ausweichlösung `--dev-docked` – ein Fenster, Dev-Oberfläche rechts neben bzw. unter dem Spiel.

---

## 6. Text und Pixel-Font

### Font
- Ein **proportionaler Pixel-Font**: **Versalhöhe 7 px**, **x-Höhe 5 px** (Kleinbuchstaben), Unterlängen
  2 px, eine Pixelzeile über den Versalien für Akzente/Umlautpunkte, **Zeilenhöhe 10 px**.
- Zeichenumfang: ASCII 32–126, typografische Zeichen `“ ” ‘ ’ – — … · • °`, gängige Latin-1-Buchstaben mit
  Diakritika (`ÄÖÜäöüß éèêëáàâíïóôúûñç`) für Namen wie „Schummerbrück“, und ein Ersatzzeichen für alles Fehlende.
- Der Agent **entwirft den Font selbst** – gut lesbar, im Stil klassischer Adventure-Fonts, nicht monospace
  (z. B. `i`, `l`, `.` schmal; `m`, `w` breit).
- Eigenes, **textbasiertes Font-Format** (`.font`), damit man es im Editor bearbeiten kann und es
  hot-reloadbar ist:

```
# gaukler7.font
name: Gaukler 7
cell-height: 10      # rows per glyph: 1 accent row, 7 cap rows, 2 descender rows
baseline: 8          # first row below the caps (0-based)
x-height: 5
line-height: 10
letter-spacing: 1
space-width: 3

glyph A
....
.##.
#..#
#..#
####
#..#
#..#
#..#
....
....

glyph a
....
....
....
.##.
...#
.###
#..#
.###
....
....
```

  (`#` = Pixel gesetzt, `.` = leer, genau `cell-height` Zeilen pro Glyphe, alle Zeilen einer Glyphe gleich
  breit – diese Breite ist die Glyphenbreite. Kerning ist nicht nötig.)

### Textdarstellung
- **Messen** und **wortweiser Umbruch** auf eine maximale Breite; harte Umbrüche mit `\n`; überlange Wörter
  werden hart getrennt. Leerzeichen am Zeilenende verschwinden.
- Ausrichtung links/zentriert/rechts.
- Stilvarianten beim Zeichnen: einfarbig, **mit 1-px-Kontur** (für Sprechtext über dem Bild), mit Schatten.
- Textfarbe pro Aufruf; Sprechtext in der Farbe des Akteurs.
- **Sprechtext** erscheint zentriert über dem Kopf des Akteurs, umbrochen auf höchstens ~200 px, immer
  vollständig innerhalb der Bühne. Anzeigedauer: `max(1.5 s, 0.06 s × Zeichenzahl)` (Faktor im Spiel
  einstellbar); Linksklick oder `.` beendet die Zeile sofort. Die Sprechanimation läuft, solange Text angezeigt
  wird. Optional pro Akteur ein „Sprechgeräusch“ (kurzer Effekt pro Silbe, wie Brabbeln), standardmäßig aus.

---

## 7. UI-Elemente (Widgets)

Alle Widgets zeichnen mit dem Pixel-Font, sind ohne Grafiken (prozedural: Flächen, 1-px-Rahmen,
Hervorhebung) voll funktionsfähig und können optional mit Bildern gestaltet werden (9-Slice für Rahmen).
Farben kommen aus einem Theme (Spiel: `game.js`; Dev-Fenster: eingebautes Dev-Theme). Dieselben Widgets
bauen Spiel-UI und Dev-Fenster.

| Widget | Verhalten |
|---|---|
| **Button** | Text oder Bild; Zustände normal/hover/gedrückt/hervorgehoben/deaktiviert. Das Standardverb des Hotspots unter dem Cursor wird hervorgehoben. Optionaler Klick-Sound aus dem Theme. |
| **Label** | Einzeilig oder umbrochen, mit Ausrichtung. |
| **TextBox** | Mehrzeiliger, umbrochener Text in einem Fenster; scrollt per Mausrad, Pfeil-Buttons und Tasten; optional „läuft mit“ (Konsole). |
| **ListBox** | Liste von Einträgen, die selbst umbrechen dürfen (hängender Einzug), Hover-Hervorhebung, Auswahl per Klick oder Zifferntaste, Scrollen. Für Dialogoptionen, Zauberauswahl, Dev-Listen. |
| **TreeView** | Auf-/zuklappbarer Baum mit Werten in einer zweiten Spalte (Inspektor). |
| **InventoryGrid** | Raster aus Icons, scrollbar zeilenweise; Hover zeigt den Namen in der Satzzeile. |
| **Portrait** | Party-Porträt; aktiver Held hervorgehoben; Klick wechselt den Helden. |
| **TextInput** | Einzeilige Eingabe (Dev: Konsole, Werte bearbeiten, IDs). |
| **Slider** | Lautstärken im Optionsmenü. |
| **Modal** | Zentriertes Fenster mit TextBox und Buttons (Speichern/Laden, Optionen, Bestätigungen, Fehler). |

Scripte können Text-Fenster und Auswahllisten öffnen (`await showText(…)`, `await choose([...])`) – z. B.
für Bücher, Aushänge, die Zauberauswahl.

---

## 8. Welt-Modell: Definitionen und Zustand

Das ist das Herz der Architektur.

**Definitionen** entstehen bei jedem (Neu-)Laden der Scripte: Räume, Objekte, Akteure, Gegenstände,
Dialoge, Verben und alle Reaktionen (JS-Funktionen). Sie gehören zum aktuellen JS-Kontext und werden bei
einem Reload komplett ersetzt.

**Zustand** (`World`, in Rust, `serde`) enthält nur Daten:

```jsonc
{
  "version": 1,
  "time": 123456,                        // game time in ms
  "rng": 987654321,                      // deterministic RNG state
  "room": "guardRoom",                   // room the camera shows
  "activeActor": "elowen",
  "party": ["elowen", "florian", "bruni"],
  "actors": {
    "elowen": { "room": "guardRoom", "pos": [140, 150], "facing": "left", "costume": "elowen",
                "follows": true, "inventory": ["spellbook", "gulden"], "vars": {} }
  },
  "objects": {                            // overrides of the definition only
    "guardRoom.shiftBell": { "state": "silent", "visible": true, "touchable": true, "vars": {} }
  },
  "dialogs": { "gnatz": { "used": ["price"], "vars": {} } },
  "audio": { "music": "tavern", "ambience": "tavernChatter" },
  "vars": { "questAccepted": true }       // free-form game variables (JSON values)
}
```

- Alle Zugriffe aus JS (`obj.state`, `actor.pos`, `vars.x`) gehen über native Funktionen direkt in diesen
  Zustand. Es gibt **keine Kopie** auf der JS-Seite.
- Gelesen wird immer „Zustand, sonst Standardwert aus der Definition“.
- Laufende Dinge, die keine Spiellogik sind (Animationsframes, laufende Wege, angezeigter Sprechtext,
  Kameraposition, Wiedergabeposition von Klängen), liegen in einem separaten, nicht gespeicherten `Runtime`-Teil.
  Welche Musik/Atmo gerade „gewünscht“ ist, gehört dagegen zum Zustand (Laden stellt sie wieder her).
- **Regel für Spielautoren** (in `engine/API.md` prominent): *Keine Spielzustände in JS-Variablen auf
  Modulebene.* Alles, was überdauern soll, gehört in `vars`, `actor.vars`, `obj.vars` oder in Objekt-/Akteurs-
  zustände. Der Dev-Modus warnt, wenn ein Script globale Variablen anlegt, die nicht Funktionen/Definitionen
  sind (Vergleich der globalen Schlüssel vor/nach dem Laden).
- IDs sind Strings in camelCase. Objekt-IDs sind raumweit eindeutig, global als `room.object` adressiert.
- **Verwaiste Einträge** (Zustand verweist auf etwas, das nach einem Reload nicht mehr definiert ist) werden nie
  stillschweigend gelöscht, sondern im Inspektor rot markiert und gezählt.

---

## 9. Räume, Objekte, Laufflächen, Tiefe

### Raumdaten (`rooms/<id>.room.json`, vom Editor geschrieben, von Hand lesbar)

```jsonc
{
  "size": [480, 160],
  "walkAreas": [
    { "id": "main", "outer": [[0,120],[480,120],[480,159],[0,159]],
      "holes": [[[200,130],[260,130],[260,150],[200,150]]] }
  ],
  "scale": { "far": { "y": 100, "scale": 0.55 }, "near": { "y": 159, "scale": 1.0 } },
  "objects": {
    "fountain": { "hotspot": [[200,90],[260,90],[262,150],[198,150]], "pos": [200, 88],
                  "walkTo": [230, 155], "face": "back", "baseline": 150 }
  },
  "spawns": { "start": { "pos": [60, 150], "face": "right" } },
  "sounds": { "footsteps": "cobblestone" }
}
```

- `hotspot`: Polygon. Ohne Polygon gilt als Klickfläche das Rechteck des aktuellen Zustandsbilds oder –
  wenn im Spiel eingestellt – seine deckenden Pixel.
- `pos`: Position des Zustandsbilds (linke obere Ecke) in Raumkoordinaten.
- `walkTo` + `face`: Wohin ein Held vor der Aktion läuft und wohin er dann schaut.
- `baseline`: Objekte und Akteure werden nach Y (Akteur: Fußpunkt; Objekt: Baseline) sortiert gezeichnet.
  Objekte ohne Baseline liegen hinter allen Akteuren. So entstehen Vordergrund-Elemente.
- Mehrere Laufflächen sind erlaubt; Bereiche lassen sich per Script sperren/freigeben
  (`here.walkArea("beyondWabbel").enabled = false`), z. B. solange Wabbel den Gang blockiert.
- `sounds.footsteps`: Untergrund des Raums (siehe §16). Optional auch pro Lauffläche überschreibbar
  (Teppich in der Taverne, Holzdielen davor).
- Zusätzlich optional `layers`: Parallax- oder Vordergrundbilder mit eigener Baseline/Scroll-Faktor.

### Kamera
- Folgt dem aktiven Helden mit Totzone, wird an den Raumrändern begrenzt.
- Beim Heldenwechsel im selben Raum scrollt sie weich (ausklingend) zum neuen Helden statt zu springen;
  in einem anderen Raum springt sie direkt.
- Script: `camera.follow(actor)`, `await camera.panTo(x)`, `camera.at(x)`.

### Hit-Test-Reihenfolge
Akteure (deren aktuelles Bild, deckende Pixel) und Objekte werden in umgekehrter Zeichenreihenfolge getestet;
das Vorderste gewinnt. Nicht-anfassbare (`touchable: false`) oder unsichtbare werden übersprungen. Die Helden
der Party sind anklickbar (für „Give … to …“ und „Talk to“), der aktive Held selbst nur bei gewähltem
Verb („Look at“ auf sich selbst); ein einfacher Klick geht durch ihn hindurch auf den Boden. Handlungen an
sich selbst laufen ohne Hinlaufen, der Held dreht sich dabei zum Spieler.

---

## 10. Akteure, Kostüme, Animation, Wegfindung

### Kostüme (`assets/costumes/<id>/costume.json`)

```jsonc
{
  "anchor": [16, 47],                                 // foot point within the frame
  "fps": 8,
  "animations": {
    "stand_right": { "frames": ["stand_right.png"] },
    "walk_right":  { "sheet": "walk_right.png", "frameSize": [32, 48], "frames": [0,1,2,3,4,5],
                     "events": { "1": "step", "4": "step" } },
    "talk_right":  { "sheet": "talk_right.png", "frameSize": [32, 48], "frames": [0,1], "fps": 6 },
    "stand_front": { "frames": ["stand_front.png"] },
    "stand_back":  { "frames": ["stand_back.png"] },
    "cast":        { "sheet": "cast.png", "frameSize": [48, 48], "frames": [0,1,2,3], "loop": false,
                     "anchor": [24, 47], "events": { "2": "sfx:sparkle" } }
  }
}
```

- Richtungen: `left`, `right`, `front`, `back`. Fehlt `…_left`, wird `…_right` gespiegelt.
- **Rückfallkette**, damit wenig Grafik genügt: `walk_front` → `walk_right` → `stand_*` mit prozeduralem
  Wippen (1–2 px auf und ab im Schritttakt). `talk_*` → `stand_*`. Fehlt das Kostüm ganz: farbiger
  Platzhalter-Kegel mit Namen in Kostümgröße.
- **Animationsereignisse** (`events`, Frame-Index → Name): `step` löst ein Schrittgeräusch aus (§16),
  `sfx:<id>` spielt einen Effekt, jeder andere Name wird an Scripte gemeldet (`await actor.untilEvent("hit")`).
  Bei der prozeduralen Wipp-Animation entstehen `step`-Ereignisse automatisch im Schritttakt.
- Skalierung per Nearest-Neighbor gemäß Raum-Skalierung; Laufgeschwindigkeit skaliert mit.

### Wegfindung
- Laufflächen sind Polygone mit Löchern. Weg = **Sichtbarkeitsgraph** über die konkaven Ecken + Start/Ziel,
  **A\***, danach Gehen entlang der Strecke.
- Klick außerhalb der Lauffläche: Ziel ist der nächstgelegene Punkt auf der Lauffläche.
- Akteure sind untereinander nicht blockierend (wie bei SCUMM).
- Unit-Tests: konvexe/konkave Polygone, Löcher, Ziel außerhalb, Start auf Kante, unerreichbare Bereiche.

### Party (entschieden: Helden folgen)
- Drei Helden; einer ist aktiv. Wechsel per Porträt-Klick oder Taste `1`/`2`/`3`.
- Jeder Held hat **sein eigenes Inventar** und eigene Standard-Sprüche (Persönlichkeit!).
- **Folgen:** Die anderen Helden folgen dem aktiven Helden standardmäßig. Im selben Raum laufen sie mit etwas
  Abstand hinterher und bleiben in seiner Nähe stehen (nicht im Weg, nicht übereinander). Beim Raumwechsel
  erscheinen sie kurz nach ihm am Eingang. Per Script oder Dialog („Wait here.“) abschaltbar; dann bleibt
  ein Held, wo er ist, und ein Wechsel zu ihm schaltet auch den Raum um.
- „Give X to <Held>“ überträgt den Gegenstand ins Inventar des anderen Helden (Standardverhalten,
  per Script überschreibbar), wenn beide im selben Raum sind.

---

## 11. Verben und Interaktion

### Verben (entschieden: die 9 klassischen)
Ron Gilberts Einwand gegen ein einziges „Use“: Dann probiert der Spieler alles mit allem durch, statt
nachzudenken. Mehrere Verben machen die Absicht des Spielers sichtbar und erlauben bessere Gags. Deshalb die
9 Verben von Monkey Island 2 in einem 3×3-Raster (ein 2×4-Raster hätte einen Platz zu wenig):

| | | |
|---|---|---|
| Give | Pick up | Use |
| Open | Look at | Push |
| Close | Talk to | Pull |

- **„Walk to“ hat keinen Knopf.** Es ist implizit: Klick auf freien Boden, Klick auf einen Ausgang, und als
  Standardverb von Ausgängen und reinen „Stell-dich-hier-hin“-Hotspots. Für Rätsel wie „stell dich unter die
  Glocke“ genügt ein Hotspot mit Standardverb `walkTo` und einem eigenen Handler.
- Raster, Beschriftungen und Satz-Vorlagen sind in `game.js` konfigurierbar; andere Spiele können andere
  Verben definieren. Die Engine selbst kennt nur `walkTo` und `lookAt` besonders (implizites Gehen,
  Rechtsklick).

### Maus
- **Kein Verb gewählt, Linksklick auf einen Hotspot:** führt dessen **Standardverb** aus. Standard: Objekte
  `lookAt`, NSCs `talkTo`, Ausgänge `walkTo`, Gegenstände im Inventar `lookAt`; pro Objekt überschreibbar
  (`defaultVerb: "open"` für eine Tür). Beim Überfahren wird das Standardverb in der Verbleiste hervorgehoben
  und die Satzzeile zeigt den ganzen Satz („Talk to Gnatz“).
- **Linksklick auf freien Boden:** Held läuft hin.
- **Verb gewählt:** Die Satzzeile zeigt „Use …“; Linksklick auf ein Ziel führt den Satz aus. Danach ist wieder
  kein Verb gewählt.
- **Zwei-Objekt-Verben:** „Use X with Y“, „Give X to Y“. Nach dem ersten Objekt wartet die Satzzeile auf das
  zweite. Gegenstände können erste und zweite Position sein. „Use“ mit einem Gegenstand, der allein benutzbar
  ist, führt sofort aus: Er hat eine `use`-Reaktion und nichts, womit er benutzt wird (kein eigenes `useWith`,
  und kein Objekt, Akteur oder Gegenstand reagiert in `useWith` auf ihn). Die prelude meldet das als
  `useAlone`.
- **Rechtsklick:** Ist ein Verb oder halber Satz gewählt, bricht er ihn ab. Sonst: „Look at“ auf den Hotspot
  (schneller Blick, auch bei NSCs).
- **Satz-Vorlagen** pro Verb: `"Use {0} with {1}"`, `"Give {0} to {1}"`, `"Talk to {0}"`.

### Ablauf einer Aktion
Held läuft zum `walkTo` des Ziels (Gegenstände im Inventar: kein Weg), dreht sich zu `face`, dann läuft der
Handler. Ein neuer Klick während des Hinlaufens ersetzt die Aktion. Während ein Handler läuft, ist die
Steuerung für diesen Helden gesperrt; Hover, Inventar-Scrollen und Satzzeile funktionieren weiter.
**Ausgänge** sind Objekte mit `exit: { to: "room", spawn: "fromMarket" }`; Doppelklick auf einen Ausgang
wechselt sofort.

### Tasten
`Esc` Cutscene überspringen / Menü, `.` Sprechzeile überspringen, `Space` Pause, `1`–`3` Held wechseln,
`F5` Schnellspeichern, `F9` Schnellladen, `M` Ton aus/an, `F1` Tastenhilfe. Dev-Modus zusätzlich: `F2`
Dev-Fenster öffnen/fokussieren, `F3` Raum-Editor, `F4` Overlays (Hotspots, Laufflächen, Baselines, Pfade),
`` ` `` Konsole fokussieren, `Ctrl+R` alles neu laden, `F12` Screenshot nach `saves/shots/`.

---

## 12. Scripting

### 12.1 Laden
- Beim Start und bei jedem Reload: **neue** QuickJS-Runtime + Kontext. Zuerst `prelude.js`, dann `game.js`,
  dann **alle** `.js` unter `scripts/` (rekursiv, alphabetisch) als ES-Module. Neue Dateien werden automatisch
  aufgenommen. Module dürfen einander importieren (Hilfsfunktionen); Definitionen registrieren sich über
  globale DSL-Funktionen per ID, daher ist die Reihenfolge egal, Verweise werden über IDs zur Laufzeit aufgelöst.
- Nach dem Laden **validiert** die Engine: unbekannte IDs (z. B. `exit.to`, Gegenstand in `useWith`, Musik-ID),
  Objekte mit Definition aber ohne Geometrie, Geometrie ohne Definition, fehlende Bilder und Klänge, Bilder mit
  mehr als 256 Farben (werden trotzdem angezeigt). Alles
  erscheint als Warnung in der Konsole, nichts bricht ab.
- Lädt ein neuer Kontext nicht fehlerfrei (Syntaxfehler, Exception beim Auswerten), **bleibt der alte Kontext
  aktiv** und der Fehler wird angezeigt.

### 12.2 Asynchrone Scripte (Tasks)
- Spiel-Scripte sind `async`-Funktionen. Alles, was Zeit braucht (`say`, `walkTo`, `wait`, `play`, Dialoge,
  `sound(..., { wait: true })`), gibt ein Promise zurück.
- Umsetzung: Die native Schicht startet eine Operation in Rust und gibt eine Operations-ID zurück; `prelude.js`
  verwaltet eine Tabelle `id → resolve/reject`. Rust meldet pro Tick abgeschlossene Operationen
  (`__engine_complete([…])`) und führt danach die QuickJS-Job-Queue aus, bis sie leer ist.
- Jede Ausführung eines Handlers ist ein **Task** mit Besitzer (Held, Raum, Cutscene, global). Tasks können
  abgebrochen werden (Raumwechsel beendet die `ambient`-Tasks des alten Raums). Ein abgebrochener Task erhält
  eine `Cancelled`-Ablehnung, die die prelude still verschluckt.
- **Keine Endlosschleifen-Falle:** Eine Script-Ausführung ohne `await`, die länger als 100 ms läuft, wird per
  QuickJS-Interrupt-Handler abgebrochen und als Fehler gemeldet.

### 12.3 DSL – Beispiele (verbindlicher Stil)

```js
// games/wabbel/game.js
game({
  title: "Wabbel Must Go!",
  startRoom: "marketSquare",
  startSpawn: "start",
  party: ["elowen", "florian", "bruni"],
  activeActor: "bruni",
  verbs: {
    give:   { label: "Give",    sentence: "Give {0} to {1}", targets: 2 },
    pickUp: { label: "Pick up" },
    use:    { label: "Use",     sentence: "Use {0} with {1}", targets: "1or2" },
    open:   { label: "Open" },    lookAt: { label: "Look at" },  push: { label: "Push" },
    close:  { label: "Close" },   talkTo: { label: "Talk to" },  pull: { label: "Pull" },
    walkTo: { label: "Walk to", hidden: true },
  },
  verbGrid: [["give", "pickUp", "use"], ["open", "lookAt", "push"], ["close", "talkTo", "pull"]],
  defaultVerbs: { object: "lookAt", actor: "talkTo", exit: "walkTo", item: "lookAt" },
  theme: { verb: "#5c8a3c", verbHover: "#b5e35a", sentence: "#ffffff", inventoryBg: "#1a1020",
           clickSound: "uiClick" },
  talkSpeed: 0.06,
});
```

```js
// games/wabbel/scripts/actors/bruni.js
actor("bruni", {
  name: "Bruni",
  costume: "bruni",
  talkColor: "#ff8a5c",
  walkSpeed: 55,                       // px/s at scale 1
  portrait: "portraits/bruni.png",
  startItems: ["liesel", "cheeseSandwich"],
  // default reactions when an object defines nothing for the verb:
  fallback: {
    pickUp: ["That stays where it is.", "Won't fit in my backpack. And I've got a big backpack."],
    push:   "I could. But why would I?",
    pull:   "Pulling is for oxen. And for elves with stage fright.",
    use:    "Nothing comes to mind. Except axe.",
    default: "Nope.",
  },
});
```

```js
// games/wabbel/scripts/rooms/guardRoom.js
room("guardRoom", {
  name: "Guard Room",
  background: "backgrounds/guardRoom.png",
  music: "dungeon",                    // keeps playing if the previous room had the same track
  ambience: "dripping",

  async enter({ from }) {
    if (!vars.klapperichOffDuty) actors.klapperich.place("guardRoom", "atTable");
  },

  // runs while a hero is in this room; restarted after every reload → must be idempotent
  async ambient() {
    while (true) {
      await wait(rnd(3000, 7000));
      if (actors.klapperich.isIn("guardRoom")) {
        await actors.klapperich.play("shuffleCards");
        sound("cardShuffle", { at: actors.klapperich });   // positional: panned by x
      }
    }
  },

  objects: {
    shiftBell: {
      name: "shift bell",
      state: "silent",
      states: {
        silent:  "objects/guardRoom/bell.png",
        ringing: { anim: "objects/guardRoom/bell_ringing.png", frameSize: [24, 32], fps: 10, loop: false },
      },
      lookAt: "A big brass bell engraved “END OF SHIFT”. The clapper is missing.",
      push: byActor({
        bruni:   "Can't reach it. And I'm not standing on tiptoe. On principle.",
        default: "It swings without a sound. Without a clapper it's more of a brass hat.",
      }),
      useWith: {
        async mace({ actor, obj }) {
          await cutscene(async () => {
            await actor.play("swing");
            obj.state = "ringing";
            await sound("bellBong", { wait: true });
            music("quittingTime");
            await actors.klapperich.say("The bell! After three hundred and twelve years!", "QUITTING TIME!");
            await actors.klapperich.walkTo("doorToCorridor");
            actors.klapperich.leave();                 // in no room anymore
            vars.klapperichOffDuty = true;
            music("dungeon");
          });
        },
        liesel: "Liesel is for chopping. Not for ding-donging.",
      },
    },
    doorToCorridor: {
      name: "heavy door",
      exit: { to: "wobblyCorridor", spawn: "fromGuardRoom" },
      async walkTo({ actor, proceed }) {
        if (!vars.klapperichOffDuty) return actors.klapperich.say("Halt! Passage only with permit Q-17!");
        sound("doorCreak");
        return proceed();                             // default exit behaviour
      },
    },
    cardTable: {
      name: "card table",
      lookAt: () => vars.klapperichOffDuty
        ? "An abandoned card table. Under the cards sits a cube-shaped cake mould."
        : "Klapperich is playing cards against himself. And losing.",
    },
  },
});
```

```js
// games/wabbel/scripts/items.js
item("gulden", {
  name: "gold gulden",
  icon: "items/gulden.png",
  lookAt: "A genuine gold gulden. Smells faintly of orc.",
  useWith: {
    async truhe({ actor }) { /* … */ },
  },
});
item("wobbleCube", { name: "Wobble Cube", icon: "items/wobbleCube.png",
  lookAt: "Green jelly in the shape of a perfect cube. It jiggles seductively." });
```

Reaktionsformen überall, wo ein Handler erwartet wird:
- **String** → der aktive Held sagt ihn.
- **Array von Strings** → der Reihe nach, bei jedem Aufruf der nächste (letzter wiederholt sich); Zähler im Zustand.
- **Funktion** `async (ctx) => …` mit `ctx = { actor, verb, obj, item, target, room, proceed }`.
- **`byActor({ elowen, florian, bruni, default })`** → je nach aktivem Helden.

Auflösungsreihenfolge für „Use X with Y“: `Y.useWith[X]` → `X.useWith[Y]` → `Y.useWith.default` →
`X.useWith.default` → `actor.fallback.use` → `game.fallback.use`. „Give X to Y“ nutzt analog `receive` am Empfänger.

### 12.4 Script-API (Überblick; Details legt der Agent fest und dokumentiert sie in `engine/API.md`)

| Bereich | API |
|---|---|
| Registrierung | `game`, `room`, `actor`, `item`, `dialog`, `test` |
| Zugriff | `actors.<id>`, `items.<id>`, `rooms.<id>`, `here` (aktueller Raum), `active` (aktiver Held), `party` |
| Zustand | `vars`, `actor.vars`, `obj.vars`, `obj.state`, `obj.visible`, `obj.touchable`, `obj.name` (überschreibbar) |
| Akteure | `await a.say(...lines)`, `await a.walkTo(objId \| [x,y] \| spawnId)`, `a.face(dir)`, `await a.play(anim)`, `await a.untilEvent(name)`, `a.place(room, spawn \| [x,y])`, `a.leave()`, `a.isIn(room)`, `a.costume = …`, `a.follows = bool` |
| Inventar | `a.give(itemId)`, `a.take(itemId)`, `a.has(itemId)`, `owner(itemId)` |
| Ablauf | `await wait(ms)`, `start(asyncFn)` (Hintergrund-Task), `await cutscene(asyncFn)`, `await all(...)` |
| Räume | `await goTo(room, spawn)`, `camera.*`, `here.walkArea(id).enabled` |
| UI | `await choose([...])`, `await showText(title, text)`, `await dialog.run(id)`, `message(text)` (Text mittig ohne Sprecher) |
| Audio | `music(id \| null, { fade })`, `ambience(id \| null, { fade })`, `sound(id, { at, volume, pitch, wait })`, `stopSound(handle)` (§16) |
| Sonstiges | `rnd(a,b)` (deterministisch), `log(...)` |

### 12.5 Im Browser (Web-Version, `web/`)
- `web/build.sh` packt `game.js`, `scripts/`, `rooms/` und `assets/` in ein Paket, das ins wasm-Modul
  einkompiliert wird (`src/vfs.rs` liest daraus), und baut nach `web/dist`.
- Statt QuickJS führt die JS-Engine des Browsers prelude und Skripte aus (`src/script/browser.rs`), mit
  derselben Schnittstelle (`__host`, `__dispatch`, `__complete` …). Jede Datei läuft als eigener
  Funktionsrumpf (eigener Scope, strict, wie ein Modul; `import`/`export` gibt es dort nicht).
- Ein Browser führt Promise-Fortsetzungen erst aus, wenn Rust zurückgekehrt ist. Damit sie wie unter
  QuickJS dem richtigen Task zugeordnet werden, laufen `__dispatch` und `__complete` über eine Warteschlange,
  jeweils in einem eigenen Browser-Task; dazwischen sind alle Fortsetzungen des vorigen fertig. Script-Effekte
  erscheinen dadurch einen Frame später. Den Endlosschleifen-Schutz gibt es dort nicht.
- Fehler und Warnungen der Engine-Konsole erscheinen in der Konsole des Browsers.
- Ton über WebAudio (`src/audio/web.rs`): Ein `ScriptProcessorNode` holt Blöcke von 4096 Frames (~93 ms)
  aus demselben Mixer wie nativ rodio. Der Browser startet Ton erst nach einer Nutzeraktion; der Kontext
  wird beim ersten Klick oder Tastendruck fortgesetzt. Weil der Mixer im einzigen Thread der Seite läuft,
  würde das Rendern eines Songs beim ersten Betreten eines Raums (100+ ms) eine Lücke reißen; deshalb
  werden Musik und Ambiente beim Start vorgerendert (die Seite zeigt so lange „Loading…“).
- Speicherstände und Einstellungen liegen im `localStorage` der Seite (`vfs::write`): Schlüssel
  `gaukler:<spiel>/saves/<datei>`, z. B. `gaukler:wabbel/saves/slot-1.json`. Textdateien stehen als
  `t:<text>` darin (in den Entwicklerwerkzeugen lesbar), Vorschaubilder als `b:<base64>`. Ein Slot braucht
  etwa 20 KB, weit unter dem Limit von einigen MB je Site. Ist der Speicher voll oder abgeschaltet, meldet
  das Spiel den Fehler wie nativ einen Schreibfehler. Nativ schreibt `vfs::write` atomar (temporäre Datei,
  dann umbenennen).
- Das `Esc`-Menü hat dort kein „Quit“: Eine Seite kann sich nicht selbst schließen, die Spielschleife
  stünde danach nur still.

---

## 13. Dialoge

```js
dialog("gnatz", {
  async intro({ actor }) {
    await actors.gnatz.say("Welcome to the Underbrew Dungeon! Ticket?");
  },
  options: [
    { id: "price", text: "How much is admission?", once: true,
      async run() { await actors.gnatz.say("One gulden per party. Plus the toll waiver.", "In triplicate."); } },
    { id: "hero", text: byActor({ florian: "Don't you know who I am?", default: "We're heroes!" }),
      async run() { await actors.gnatz.say("Not on my list."); } },
    { id: "pay", text: "Here's your gulden.", when: () => active.has("gulden") && vars.waiverSigned,
      async run({ end }) { /* … */ end(); } },
    { id: "bye", text: "Bye.", exit: true },
  ],
});
```

- Optionen: `text` (String/Funktion/`byActor`), `when` (Bedingung), `once` (verschwindet nach Wahl),
  `goto` (Unterdialog), `exit`, `run`. Gewählte Optionen werden im Zustand vermerkt (`used`) und erscheinen
  danach in gedimmter Farbe.
- Der gewählte Satz wird vom aktiven Helden gesprochen, bevor `run` läuft (abschaltbar mit `silent: true`).
- Gestartet mit `await dialog.run("gnatz")`, typischerweise aus `talkTo`.

---

## 14. Cutscenes

- `await cutscene(async () => …)` sperrt die Eingabe, blendet Cursor und Verb-Leiste aus.
- **Überspringen mit Esc** wie bei SCUMM: Die Cutscene läuft im **Schnellmodus** zu Ende – `wait` und `say`
  kehren sofort zurück, `walkTo` teleportiert ans Ziel, nicht-loopende Animationen springen ans Ende,
  Effekte werden nicht abgespielt, `music()`/`ambience()` werden aber übernommen. So ist der Endzustand
  garantiert derselbe wie beim Zuschauen.
- Ein `onSkip`-Block (`cutscene(fn, { onSkip })`) ist erlaubt, für Fälle, in denen etwas anderes passieren soll.

---

## 15. Hot Reload

Die Engine überwacht den Spielordner (entprellt, ~150 ms) und, im Dev-Modus, `engine/prelude.js`.

| Änderung | Reaktion |
|---|---|
| `.js` (inkl. neuer/gelöschter Dateien) | Neuen JS-Kontext aufbauen (§12.1). Bei Erfolg: alten verwerfen – alle laufenden Tasks enden, eine laufende Cutscene wird **sauber beendet** (Eingabe frei, Akteure bleiben, wo sie sind), offene Dialoge werden geschlossen und `ambient` des aktuellen Raums neu gestartet. Der `World`-Zustand bleibt unverändert. Musik und Atmo laufen ohne Unterbrechung weiter, sofern ihre ID gleich bleibt. |
| `.png` | Bild im Cache ersetzen; Größenänderungen sind erlaubt. |
| `rooms/*.room.json` | Geometrie neu laden; Akteure außerhalb der Lauffläche auf den nächsten gültigen Punkt setzen; laufende Wege neu berechnen. |
| `costume.json` | Kostüm neu laden; laufende Animation auf gleichnamige Animation umstellen. |
| `.font` | Font neu laden, alle Textlayouts verwerfen. |
| `.sfx`, `.wav`, `.ogg` (Effekt) | Im Cache ersetzen; beim nächsten Abspielen gilt die neue Version. |
| `.song`, `.ogg` (Musik/Atmo) | Läuft das Stück gerade: an derselben Position (bei `.song`: gleiche Pattern-Zeile) mit der neuen Version weiterspielen. So lässt sich Musik live „komponieren“. |

- Dateien, die die Engine **selbst** schreibt (Raum-Editor, Speicherstände), lösen keinen Reload-Zyklus aus
  (Hash-Vergleich mit dem zuletzt geschriebenen Inhalt).
- Kurze Einblendung „↻ guardRoom.js reloaded“ in der Konsole des Dev-Fensters und als kleiner Hinweis oben
  rechts auf der Bühne (nur Dev-Modus).
- **Rust-Code** ist nicht hot-reloadbar. Damit auch Neustarts den Zustand nicht verlieren: Im Dev-Modus
  schreibt die Engine beim Beenden `saves/dev-autosave.json`; `--resume` startet genau dort.

---

## 16. Audio

### Kanäle und Verhalten
- **Musik:** ein Stück zur Zeit, Endlosschleife (mit optionalem Loop-Punkt). Wechsel mit Überblendung
  (Standard 1 s). Läuft beim Raumwechsel schon dasselbe Stück, läuft es nahtlos weiter.
- **Atmo:** ein Geräuschteppich pro Raum, ebenfalls überblendet; unabhängig von der Musik.
- **Effekte:** beliebig viele gleichzeitig (Obergrenze z. B. 16, älteste werden verdrängt). Optional
  **positional**: `at: actor | obj | [x, y]` → Stereo-Panorama nach X-Position auf der Bühne, Lautstärke nach
  Skalierung (weiter hinten = leiser).
- **Schritte:** `step`-Ereignisse aus Kostümen (§10) spielen `sfx/steps/<untergrund>` des Raums bzw. der
  Lauffläche, mit zufälliger Tonhöhe ±5 % und Lautstärke nach Skalierung. Pro Akteur abschaltbar oder durch
  ein eigenes Geräusch ersetzbar (Wabbel gleitet nicht lautlos – er schmatzt).
- Raumdefinition: `music`, `ambience`; Script: `music()`, `ambience()`, `sound()` (§12.4).
- **Lautstärken** Musik / Atmo / Effekte im Optionsmenü (Slider), gespeichert in `saves/settings.json`
  (nicht im Spielstand). `M` schaltet alles stumm. `--mute` und der Headless-Modus starten ohne Audiogerät.
- Fehlt eine Datei: Warnung im Dev-Modus, sonst Stille.

### Formate
- **Aufnahmen:** OGG Vorbis (Musik, Atmo) und WAV (Effekte), dekodiert über `rodio`.
- **Eingebauter Synthesizer** mit zwei Textformaten, damit das Beispielspiel ohne fremde Audiodateien
  vollständig vertont werden kann, alles KI- und menschenlesbar ist und live nachgeladen werden kann:
  - **`.sfx`** – parametrische Effekte im Stil von sfxr/jsfxr: Wellenform (Rechteck mit Pulsbreite,
    Dreieck, Sägezahn, Sinus, Rauschen), Hüllkurve (Attack/Sustain/Decay/Release), Frequenz mit Gleiten und
    Vibrato, Arpeggio, Tiefpass/Hochpass, Lautstärke; optional mehrere Schichten. Beispiel:
    ```
    # bellBong.sfx
    layer: wave=sine freq=220 decay=1.8 vibrato=4:0.01 volume=0.8
    layer: wave=triangle freq=440 decay=0.9 volume=0.4
    layer: wave=noise freq=4000 attack=0 decay=0.03 volume=0.3
    ```
  - **`.song`** – kleiner Text-Tracker: Tempo, Instrumente (aus denselben Bausteinen wie `.sfx`, plus
    Drum-Kit aus Rauschen/Sinus-Kicks), Patterns mit mehreren Spuren in Notenschreibweise, Reihenfolge,
    Loop-Punkt. Ziel: Musik, die nach Renaissance-Tanzboden klingt, gespielt von einem Chip (Laute → gezupftes Dreieck,
    Schalmei/Krummhorn → schmales, gefiltertes Rechteck, Dudelsack/Drehleier → Bordun aus Sägezahn,
    Blockflöte → Sinus mit Vibrato, Rahmentrommel/Landsknechtstrommel → Rauschen). Skizze (Feinheiten legt der Agent fest):
    ```
    # tavern.song
    tempo: 132
    instrument lute:  wave=triangle decay=0.25 volume=0.6
    instrument shawm: wave=square duty=0.2 lowpass=2400 attack=0.02 release=0.1 volume=0.45
    instrument drone: wave=saw lowpass=900 volume=0.25
    instrument drum:  drum=frame
    pattern A
      shawm: D5 -  F5 G5 | A5 -  G5 F5 | E5 -  C5 -  | D5 -  -  -
      lute:  D3 A3 D4 A3 | F3 C4 F4 C4 | C3 G3 C4 G3 | D3 A3 D4 A3
      drone: D3 -  -  -  | -  -  -  -  | -  -  -  -  | -  -  -  -
      drum:  x  .  x  x  | x  .  x  .  | x  .  x  x  | x  .  x  .
    order: A A B A
    loop: 0
    ```
  - Der Synthesizer rendert beim Laden in PCM-Puffer und spielt diese über `rodio` ab.
  - `assettool sfx <file.sfx>` / `assettool song <file.song>` spielen eine Datei sofort ab und können sie als
    WAV exportieren; im Dev-Fenster gibt es außerdem eine Audio-Liste mit Abspielknopf.

---

## 17. Entwicklungsmodus: das Dev-Fenster

Das Dev-Fenster (§5) hat oben eine Leiste mit Tabs: **Inspector · Room Editor · Audio · Console** sowie
rechts FPS, aktueller Raum und Reload-Status. Die Konsole ist zusätzlich unten in jedem Tab als
einklappbarer Streifen sichtbar (letzte Zeilen, Fehler rot).

### Inspector
- TreeView des gesamten Zustands: `vars`, Party, Akteure, Objekte des aktuellen Raums (und aller Räume),
  Gegenstände (wer hat was), Dialog-Zustände, Audio-Zustand, Runtime-Infos (laufende Tasks, aktuelle
  Animation, gespielte Klänge).
- **Bearbeiten:** Zahlen, Strings, Bools direkt; Objektzustände als Auswahlliste der definierten Zustände;
  Gegenstände per Liste zu einem Helden hinzufügen/entfernen; Akteur in einen Raum/Spawn setzen;
  Raum wechseln; `vars` hinzufügen/löschen.
- `Alt`+Klick auf ein Objekt/einen Akteur im **Spielfenster** wählt es im Inspector aus; das Gewählte wird im
  Spielfenster mit einem Rahmen markiert.
- Verwaiste Zustandseinträge rot markiert.
- **Snapshots:** benannte Zustands-Schnappschüsse anlegen und zurückspringen („before wabbel“). Technisch
  Speicherstände in `saves/snapshots/`.

### Room Editor (`F3`)
- Die Spielzeit steht still; das **Spielfenster** zeigt die Overlays und ist die Zeichenfläche. Das
  **Dev-Fenster** zeigt Werkzeugpalette, Objektliste und Eigenschaften des Gewählten.
- Objektliste mit Status: ✓ vollständig, ⚠ ohne Hotspot/Laufziel, ✗ Geometrie ohne Definition.
- **Werkzeuge:** Auswahl/Verschieben, Hotspot-Polygon (Punkte setzen, ziehen, auf Kante einfügen, löschen),
  Rechteck-Hotspot, Lauffläche (Außenkontur + Löcher, Untergrund für Schritte), Laufziel-Punkt + Blickrichtung,
  Baseline (horizontale Linie), Bildposition (Zustandsbild ziehen), Spawn-Punkte, Skalierungslinien
  (zwei Y-Werte mit Faktor; eine Vorschau-Figur zeigt die Größe an der Mausposition).
- Bühne im Editor scrollbar; optional Lupe ×2 um den Cursor.
- Ganze Pixel; Pfeiltasten verschieben den gewählten Punkt um 1 px.
- `Ctrl+Z`/`Ctrl+Shift+Z` Undo/Redo, `Ctrl+S` speichern (zusätzlich automatisch 1 s nach der letzten Änderung).
- Die JSON-Datei wird **stabil sortiert und hübsch formatiert** geschrieben (git-freundliche Diffs).
- Neuen Hotspot für ein in JS definiertes, aber geometrieloses Objekt: in der Liste anklicken, zeichnen. Ein
  Objekt nur in der Geometrie anlegen geht auch (ID eingeben); die Konsole schlägt dann einen JS-Rumpf vor,
  den man kopieren kann.
- „Play“-Knopf: Editor zu, Spiel läuft weiter im selben Zustand.

### Audio
Liste aller Musikstücke, Atmos und Effekte mit Abspielen/Stopp, aktuell laufende Klänge mit Pegelanzeige,
Lautstärkeregler.

### Console
- Log-Ausgaben (`log()`), Warnungen, Fehler mit `file:line` und JS-Stacktrace; Klick auf einen Fehler
  kopiert den Ort.
- **REPL:** JavaScript-Eingabe im aktuellen Kontext (`active.give("wobbleCube")`, `await goTo("brewCellar")`).
  Verlauf mit Pfeiltasten.
- Anzeige der Maus-Position im Spielfenster in Raumkoordinaten und des Hotspots darunter.

---

## 18. Speichern und Laden

- Speicherstand = `World` als JSON + Metadaten (Datum, Raum, Spielzeit, Vorschaubild 80×60 als PNG
  daneben). Slots in `saves/`.
- Spieler-UI: Modal mit 8 Slots (Save/Load) und Options (Lautstärken), erreichbar über `F5`/`F9` und das
  `Esc`-Menü außerhalb von Cutscenes.
- Laden ersetzt den `World`-Zustand, betritt den Raum neu (ohne `enter`-Script, aber mit `ambient`) und stellt
  Musik und Atmo wieder her.
- Speicherstände enthalten eine `version`; die Engine lädt ältere Versionen tolerant (fehlende Felder = Standard).

---

## 19. Headless-Modus und automatisierte Tests

Damit der Agent (und später der Mensch) das Spiel prüfen kann, ohne hinzuschauen:

- `--headless` läuft ohne Fenster und ohne Audiogerät, ohne Frame-Begrenzung (so schnell wie möglich);
  Sprechtext wird sofort weitergeschaltet. Audio-Aufrufe werden protokolliert, damit Tests sie prüfen können.
- **Durchspiel-Tests** werden in JS geschrieben:

```js
test("fullWalkthrough", async (t) => {
  await t.as("bruni");
  await t.do("talkTo", "mayorPomp"); await t.choose("quest");       // dialog option by id
  await t.goTo("tavern");
  await t.do("talkTo", "grunzhilde"); await t.choose("armWrestle");
  t.expect(actors.bruni.has("gulden"), "Bruni has the gulden");
  // …
  t.expect(vars.gameWon);
});
```

- `t.do(verb, target, [item])` spielt wie ein Spieler: Verb-Knopf (versteckte Verben wie `walkTo` nur als
  Standardverb des Ziels, also schlichter Klick), Klick auf den Gegenstand im Inventar, dann Klick auf das
  Ziel an einer Stelle, an der der echte Hit-Test es findet; danach läuft der Held wirklich hin und die echten
  Handler laufen (keine Abkürzung). Kann ein Spieler den Schritt so nicht ausführen (Ziel nicht anklickbar,
  Satz wartet auf ein zweites Ziel, Gegenstand nicht im Inventar des aktiven Helden …), schlägt der Test mit
  dem Grund fehl.
  `t.shot("name")` speichert einen Screenshot nach `saves/shots/test-name.png`. `t.sounds()` liefert die
  seit dem letzten Aufruf gespielten Klang-IDs.
- Ergebnis: Konsolenausgabe mit Schritten, Exit-Code 0/1. Fehlgeschlagene Erwartungen und JS-Fehler mit Ort.
- `--shot` rendert ein Einzelbild eines Raums in einem gegebenen Zustand (für Layout-Prüfungen durch den
  Agenten: Bilder kann er sich mit seinem Read-Werkzeug ansehen).
- Rust-Unit-Tests für: Font-Parser, Textmessung und Umbruch, Polygon-Hit-Test, Wegfindung, Z-Sortierung,
  Zustand-Serialisierung (Rundreise), Definition-über-Zustand-Auflösung, `.sfx`/`.song`-Parser,
  Synthesizer (Länge und Pegel gerenderter Puffer), Satzbildung der Verben.

---

## 20. Asset-Pipeline und Grafikerzeugung mit `codex`

### Stil
Handgemalt wirkende **Pixelart in 320×240** im Geist von Monkey Island 2 / Fate of Atlantis: warme Farben,
weiche Verläufe, klare Silhouetten, dunkle (nicht schwarze) Konturen bei Figuren, keine Schrift im Bild.
**Höchstens 256 Farben pro Bild** – wie bei VGA, damit es retro wirkt. Das Zugeständnis an die Moderne:
Jedes Bild hat seine **eigene** Palette, frei aus 24 Bit gewählt (keine gemeinsame Bildschirm-Palette, kein
Palettenwechsel zur Laufzeit nötig). Die Pixel bleiben echt und groß (keine Subpixel-Effekte, kein
Anti-Aliasing gegen den Hintergrund bei Figuren).

Regeln für die Farbgrenze:
- Gezählt werden die verschiedenen RGB-Werte der deckenden Pixel; voll transparente Pixel zählen nicht.
  Sprites haben binäres Alpha (deckend oder transparent), Hintergründe sind voll deckend.
- Alle Frames eines Kostüms bzw. einer Zustandsbild-Animation teilen sich **eine** Palette, damit Farben beim
  Animieren nicht flackern. Ein Sheet ist damit automatisch ein Bild mit ≤ 256 Farben.
- Gespeichert wird als **indiziertes PNG** (8-Bit-Palette, Transparenz über `tRNS`); so sieht man die Grenze
  auch in Pixel-Editoren wie Aseprite. Die Engine lädt trotzdem jedes PNG.
- Effekte zur Laufzeit (Abdunkeln bei Cutscenes, Überblendungen) dürfen auf dem Bildschirm mehr Farben
  erzeugen; die Grenze gilt für Assets.

Motivwelt (siehe §21.2): deutschsprachiger Raum um 1500, Spätgotik und Frührenaissance – Fachwerk,
Treppengiebel, Butzenscheiben, Kachelöfen, Kreuzgewölbe in Kellern, Wappen und Zunftzeichen;
Landsknechtsmode mit geschlitzten, bunten Wämsern, Pluderhosen und Federbaretten; Bürger in Schauben.
Details wie Aushänge, Siegel und Wappen dürfen an Holzschnitte der Zeit erinnern, das Gesamtbild bleibt
farbige Adventure-Pixelart.

### Zielgrößen
| Asset | Größe |
|---|---|
| Hintergrund | 320×160 (scrollende Räume: 480×160 oder 400×160) |
| Helden bei Skalierung 1,0 | Florian ~48 px hoch, Elowen ~44 px, Bruni ~36 px (breit) |
| NSCs | 30–60 px hoch, Wabbel ca. 56×56 |
| Inventar-Icons | 30×30 |
| Porträts | 24×20 |
| Objekt-Zustandsbilder | nach Bedarf, ausgeschnitten mit Alpha |

### Ablauf
1. **Referenzblätter zuerst:** Für jeden Helden und wichtigen NSC wird zuerst ein Charakter-Referenzbild
   erzeugt (Vorder-, Seiten-, Rückansicht nebeneinander) und in `raw/ref/` abgelegt. Alle weiteren Bilder dieser
   Figur werden mit dem Referenzbild als Eingabe erzeugt, damit die Figur konsistent bleibt.
2. **Erzeugen mit `codex`** (Bildgenerierung ist dort aktiv). Aufrufmuster (in M11 verifizieren und in
   `tools/README.md` festhalten):
   ```bash
   codex exec -i games/wabbel/raw/ref/elowen.png "Use your image generation tool to create an image and save it as games/wabbel/raw/costumes/elowen/walk_right.png: <style preamble> <subject>. Character on a flat magenta background (#FF00FF), 6 walk-cycle frames side by side in equal cells, side view facing right."
   ```
   Alle Bildprompts stehen versioniert in `games/wabbel/raw/prompts.md` (Stil-Präambel + je Asset ein Eintrag),
   damit man einzelne Bilder gezielt neu erzeugen kann.
3. **Aufbereiten mit `assettool`** (Rust, `src/bin/assettool.rs`, Crate `image`):
   - `bg <in> <out> --size 320x160` – auf exakte Größe bringen (Flächenmittel-Verkleinerung), optional
     `--sharpen` gegen Matsch.
   - Alle Befehle, die Bilder schreiben, **reduzieren auf höchstens 256 Farben** (`--colors N`, Standard 256,
     kleiner erlaubt): Quantisierung per k-Means in einem wahrnehmungsnahen Farbraum (z. B. OKLab) mit
     Median-Cut als Startwert; Dithering optional (`--dither none|ordered|fs`, Standard `none`, weil KI-Bilder
     schon genug Rauschen haben). Ausgabe als indiziertes PNG (Crate `png`).
   - `sprite <in> <out> --height 44` – Chroma-Key (Magenta, mit Toleranz und Entfernen des Farbsaums), auf
     Inhalt zuschneiden, auf Zielhöhe verkleinern, Alpha binarisieren.
   - `sheet <in> <outdir> --frames 6 --height 44` – Streifen in Einzelbilder zerlegen, gemeinsam ausrichten
     (Fußpunkt unten mittig), als Sheet und passendes `costume.json`-Fragment schreiben.
   - `icon <in> <out> --size 30` – Icon mit Alpha.
   - `sprite`, `sheet` und `icon` verkleinern mit `--scale area` (Flächenmittel, Standard) oder
     `--scale kopf`: inhaltsadaptive Verkleinerung nach Kopf, Shamir, Peers („Content-Adaptive Image
     Downscaling“, SIGGRAPH Asia 2013; `src/imgproc/kopf.rs`). Jedes Zielpixel ist ein Kern aus Orts- und
     Farb-Gauß, per EM an das Bild angepasst; dünne Linien, Augen und Muster behalten eigene Pixel statt zu
     Matsch gemittelt zu werden. Das Bild wird vorher per Flächenmittel auf das 4-Fache der Zielgröße
     gebracht; etwa eine Sekunde pro Figur, die Einzelbilder eines Sheets laufen parallel.
   - `--outline` (alle Bildbefehle): Randpixel der Silhouette nehmen die nächstliegende dunklere
     Palettenfarbe desselben Farbtons („selective outline“).
   - `contact <dir> <out.png>` – Kontaktbogen aller Assets zur Sichtprüfung, mit Farbanzahl je Bild.
   - `check <dir>` – prüft alle Bilder auf Zielgröße und Farbgrenze und listet Verstöße; Exit-Code 1 bei Fehlern.
   - `palette <in> <out>` – reduziert ein vorhandenes (z. B. von Hand bemaltes) Bild auf ≤ 256 Farben.
   - `sfx <file>` / `song <file>` – Audio abspielen bzw. als WAV exportieren (§16).
4. KI-Bilder sind „Pseudo-Pixelart“ mit unregelmäßigem Raster; das Herunterrechnen auf echte Zielgröße ist
   Pflicht. Sieht ein Ergebnis schlecht aus: Prompt anpassen und neu erzeugen, nicht von Hand flicken.
5. Animationen dürfen minimal sein (Rückfallkette §10). Priorität: Hintergründe > Stand-Posen der Helden
   > NSC-Posen > Icons > Laufanimationen > Spezialanimationen.

---

## 21. Das Beispielspiel: „Wabbel Must Go!“

### 21.1 Prämisse
In the sleepy little Free Imperial City of **Schummerbrück** the annual **Beer Festival** is just days away – but the
**Brewery Key** to the old brewing cellar has vanished – and by the city's Brewing Ordinance: no key, no festival. The cellar lies deep beneath the town in the
**Underbrew Dungeon**, a former storage vault that has since become a (rather bureaucratically run) dungeon.
Mayor Pankraz Pomp hires the only adventuring party currently in town – because they can't pay their tab at
the tavern.

Ton: gutmütiger Fantasy-Humor à la Monkey Island / Scheibenwelt im Gewand des späten Heiligen Römischen Reichs. Niemand stirbt, Probleme werden mit Witz,
Freundlichkeit und Götterspeise (jelly) gelöst.

### 21.2 Setting und Weltbau
Grob inspiriert vom **Heiligen Römischen Reich deutscher Nation um 1500** (Spätgotik, Frührenaissance),
mit offener Magie und den typischen Tropes der **OSR-Fantasy** (Old School Renaissance: B/X, AD&D 1e und
Nachfolger). Es ist kein historisches Spiel: keine realen Personen, Orte oder Ereignisse; Anspielungen ja,
Geschichtsunterricht nein. Die Welt soll man in Bildern, Musik und Nebensätzen spüren, nie in Erklärtexten.

**Die Welt**
- **Das Reich:** ein Flickenteppich aus Fürstentümern, Bistümern und Reichsstädten unter einem fernen Kaiser,
  der nie vorbeikommt. Überall Zölle, Siegel, Privilegien und Ordnungen. Daher Gnatz' Zollhäuschen vor dem
  Verlies und Formulare in dreifacher Ausfertigung.
- **Schummerbrück** ist eine kleine **Freie Reichsstadt**: Stadtmauer, Fachwerk, Treppengiebel, Marktbrunnen,
  Pranger, Rathaus mit Ratsglocke, Zunfthäuser der Bäcker und Brauer, ein Nachtwächter. Der Rat erlässt
  Ordnungen für alles, auch fürs Bier: Nach der **Schummerbrück Brewing Ordinance** darf das Fest nur mit dem
  Brauschlüssel eröffnet werden. Ohne Schlüssel kein Fass, ohne Fass kein Fest.
- **Die Kirche der Sonnengöttin Aurelia:** prächtig, mächtig, mit Fürstbischöfen, Reliquien („a genuine ray
  of the Holy Dawn, in a jar“) und käuflichen **Sunbriefs** (Ablassbriefe auf Aurelianisch). Florian glaubt
  das alles aufrichtig und ist damit der netteste Mensch der Stadt.
- **Leute:** Landsknechte, Marketenderinnen, Zunftmeister, Ratsherren, Gaukler, Bader, Ablasskrämer,
  fahrende Scholaren. Florians gelbe Pracht passt bestens zur Landsknechtsmode.
- **Wissen und Technik:** Der Buchdruck ist neu und aufregend (Aushänge, Flugblätter, gedruckte Formulare –
  Gnatz ist hingerissen). Alchemie, Astrologie und Humanismus blühen; Gelehrte latinisieren ihre Namen.
- **Magie** ist ein ehrbares Handwerk mit Zunft und Gesellenbrief. Elowen ist Magiergesellin auf der Walz und
  hat ihre Gesellenprüfung „technically passed“.
- **Geld:** Gulden (Gold), Taler (Silber), Kreuzer und Heller. Die Party ist pleite.

**OSR-Tropes** (als liebevoller Humor; Gaukler hat keine Würfel- oder Werte-Mechanik)
- **Der Dungeon als mythische Unterwelt** unter der Stadt, mit eigener **Ökologie**: Der Gallertwürfel hält
  die Gänge sauber (Wabbel ist buchstäblich der Hausmeister), der Mimik tarnt sich als Möbel (Truhe ist
  einfach Wirt geworden), Pilzvolk (Sporian), Untote mit Dienstplan (Klapperich).
- **Die Zehn-Fuß-Stange** (`tenFootPole`): Bruni trägt eine, sie passt unerklärlicherweise ins Inventar.
  Mit ihr kann man jedes Objekt anstupsen; die Standardantwort ist vorsichtiges Stochern, viele Objekte haben
  eigene Antworten (Wabbel verschluckt sie und gibt sie poliert zurück, Truhe beißt hinein, Klapperich
  fühlt sich in seiner Würde verletzt).
- **Zufallsbegegnungen:** Im Verlies hängt ein „Wandering Monster Schedule“ als Dienstplan an der Wand.
- **Klassen als Berufe:** Bruni besteht darauf, dass „Dwarf“ ein Beruf ist (wie in B/X). Elowen ist
  „Magic-User“ und findet den Ausdruck unhöflich. Florian sagt bei jeder Gelegenheit „Lawful Good“.
- **Reaktionswürfe, Rettungswürfe, Gold für Erfahrung, Fackeln, Proviant, Mietlinge:** gelegentliche Sprüche
  („I have saved against boredom for three hundred years.“), Requisiten und Aushänge („Hirelings wanted.
  Must bring own torch.“) – sparsam, nie als Pflicht zum Verständnis.

### 21.3 Die Helden
- **Elowen Tauglanz** (`elowen`) – schlanke Elfen-Magierin, blondes langes Haar, hellblaue Robe, klammert sich
  an ihr Zauberbuch. Schüchtern, ungeschickt, entschuldigt sich bei Möbeln. Kann lesen, schreiben und zaubern –
  ihre Zauber gehen aber schief, wenn sie nervös ist. Schreibt heimlich Gedichte an den Rand ihres Zauberbuchs.
  Sprechfarbe Hellblau. *Fähigkeit:* „Use spellbook with …“ öffnet eine Zauberauswahl (Light, Frost, Spark).
- **Ser Florian Strahlemann** (`florian`) – muskulöser, gutaussehender Paladin mit Dreitagebart, gelbe Kleidung
  über Kettenrüstung, Schild mit dem Sonnensymbol der Göttin **Aurelia**, Streitkolben. Eitel, herzensgut,
  hält jede Situation für eine Gelegenheit zur Ansprache. Sprechfarbe Goldgelb. *Fähigkeit:* Streitkolben,
  Charme (manche NSCs reden nur mit ihm offen).
- **Brunhild „Bruni“ Kupferzopf** (`bruni`) – breite Zwergin mit rundem, freundlichem Gesicht, rote Haare,
  geflochtener Bart, rote Kleidung, nietenbesetzte Lederrüstung, Zweihandaxt namens **Liesel**. Praktisch,
  trocken, bärenstark, kann nur Runen „schreiben – in Stein“. Sprechfarbe Orangerot. *Fähigkeit:* Kraft
  (Armdrücken, schwere Dinge).

Jeder Held hat eigene Standardsprüche für alle Verben (mindestens zwei Varianten pro Verb) und eigene
„Look at“-Texte für wichtige Objekte. „Look at“ auf einen anderen Helden zeigt, was der Betrachter
über ihn denkt; „Talk to“ öffnet ein kurzes Gespräch mit Fragen je nach Paar und einem fortschrittsabhängigen
Hinweis in der Stimme des Angesprochenen. Jeder Held hat eigene Schrittgeräusche (Florian: Kettenrasseln,
Bruni: schwere Stiefel, Elowen: leise Schritte).

### 21.4 Die NSCs
| NSC | Ort | Kauzigkeit |
|---|---|---|
| **Mayor Pankraz Pomp** (`mayorPomp`) | Market Square | Bürgermeister der Freien Reichsstadt, pelzbesetzte Schaube, schwere Amtskette. Hält jede Antwort für eine Rede, verwechselt die Namen der Helden. Auftraggeber. |
| **Truhe** (`truhe`) | Tavern „The Greedy Chest“ | Der Wirt ist ein Mimik – die Theke selbst. Frisst gelegentlich Bierkrüge. Knarzt beim Reden. |
| **Granny Grunzhilde** (`grunzhilde`) | Tavern | Halb-Orkin, ehemalige Marketenderin eines Landsknechtfähnleins, strickt, ungeschlagene Armdrück-Meisterin seit 40 Jahren. Hält Bruni für „a good girl“. |
| **Mutter Krume** (`mutterKrume`) | Bakery | Bäckerin, will alle füttern, schwärmt für Florian. Ihre Götterspeise wird bei der Sommerhitze nicht fest, und ihre Würfel-Backform ist verschwunden. |
| **Gnatz** (`gnatz`) | Dungeon Gate | Goblin-Zöllner im Zollhäuschen vor dem Verlies – im Reich wird schließlich an jeder Brücke Zoll erhoben. Liebt Siegel, Stempel und frisch gedruckte Formulare („the toll waiver, in triplicate“). |
| **Klapperich** (`klapperich`) | Guard Room | Skelett eines Landsknechts der alten Stadtwache – geschlitztes Wams, Pluderhosen, Barett mit Feder, Katzbalger. Wartet seit 312 Jahren auf das Schichtende-Läuten. Die Glocke hat keinen Klöppel. |
| **Sporian** (`sporian`) | Mushroom Grotto | Philosophischer Riesenpilz, spricht langsam und in Weisheiten; das Hinweissystem des Spiels. |
| **Wabbel** (`wabbel`) | Wobbly Corridor | Gallertwürfel und Hausmeister des Verlieses. Ordnungsliebend, höflich, schrecklich einsam. Blockiert den Gang. |
| **Mortimer** (`mortimer`) | Brew Cellar | Nekromant-Azubi und Studienabbrecher, nennt sich humanistisch „Mortimerus Tenebricus“, schreibt Verse in schlechtem Latein, schwarzer Talar, schlechtes Selbstwertgefühl. Hat den Schlüssel „only borrowed“, weil der Braukeller so eine schöne Akustik für Lesungen hat. |

### 21.5 Räume (8), Karte und Klang

```
  Tavern ── Market Square ── Bakery
                 │
           Dungeon Gate
                 │
            Guard Room ── Mushroom Grotto
                 │
          Wobbly Corridor
                 │
            Brew Cellar
```

| # | Raum (`id`) | Größe | Engine-Merkmale | Musik / Atmo / Schritte |
|---|---|---|---|---|
| 1 | **Market Square** (`marketSquare`) | 480×160 | Scrollen, Brunnen als Vordergrund (Baseline), Aushang (`showText`), Zustand „festival“ fürs Finale | Stadtthema: Renaissance-Tanz (Laute, Schalmei, Trommel) / Vögel, Brunnen / Kopfsteinpflaster |
| 2 | **The Greedy Chest** (`tavern`) | 320×160 | NSC-Animationen, Theke als Walk-behind, Armdrücken (charakterabhängig) | Landsknechtslied (Pfeife, Trommel, Dudelsack) / Gemurmel, Krüge / Holzdielen |
| 3 | **Bakery** (`bakery`) | 320×160 | Objektzustände (Schüssel leer/voll), Dialog mit Charme-Variante für Florian | Stadtthema leise / Ofenknistern / Fliesen |
| 4 | **Dungeon Gate** (`dungeonGate`) | 320×160 | starke Tiefenskalierung, Zollhäuschen mit Klappe (Zustandsbild), Formular | Bürokraten-Pavane (Krummhorn) / Wind / Kies |
| 5 | **Guard Room** (`guardRoom`) | 320×160 | animiertes Zustandsbild (Glocke), Cutscene, Akteur verlässt das Spiel | Dungeon-Thema / Tropfen / Stein |
| 6 | **Mushroom Grotto** (`mushroomGrotto`) | 320×160 | Ambient-Animation (Sporen), fortschrittsabhängige Hinweise | Sphärisch / Blubbern / Moos |
| 7 | **Wobbly Corridor** (`wobblyCorridor`) | 400×160 | gesperrte Lauffläche, große Cutscene, transparente Figur (Alpha) | Dungeon-Thema; Liebesmotiv in der Cutscene / Glibbern / Stein, nass |
| 8 | **Brew Cellar** (`brewCellar`) | 320×160 | Dialogbaum mit Unterdialogen, heldenspezifische Optionen, Finale-Auslöser | Melancholisches Portativ (Mortimer) / Hall / Stein |

Zusätzliche Musik: Titel/Abspann, „Quitting Time“ (kurzer Jingle), Finale „Beer Festival“ (Bauerntanz mit Dudelsack und Drehleier).

### 21.6 Rätsel-Abhängigkeiten

```
Mayor Pomp (quest) ──────────────────────────────────────────────────┐
Grunzhilde: arm wrestling (only Bruni wins) → gulden ────┐           │
Gnatz: waiver → signature (only Elowen) ─────────────────┴→ admission → Guard Room, Mushroom Grotto
shiftBell + mace (only Florian) → Klapperich off duty → door to Wobbly Corridor open
                                                     └→ cubeMould (card table)
Sporian: talk as Elowen → elowenBrave (her spells now work)
cubeMould → Mutter Krume → liquidJelly (in the mould)
liquidJelly + spellbook/Frost (Elowen, brave) → wobbleCube
wobbleCube → Wabbel → cutscene: love at first wobble → path to Brew Cellar open
Mortimer: dialog, Elowen reads her own poem → breweryKey
breweryKey → Mayor Pomp → finale: Beer Festival on the Market Square
```

### 21.7 Lösungsweg (Soll-Ablauf; Grundlage des Durchspiel-Tests)
1. Market Square: Aushang lesen, mit **Pomp** reden → Quest; er erwähnt, dass man nur mit Ticket ins Verlies kommt.
2. Tavern: Mit **Truhe** reden (Gags, Hinweis auf Grunzhilde). Mit **Grunzhilde** reden → Armdrücken.
   Florian verliert (bewundert dabei sein Spiegelbild im Krug), Elowen quiekt nur. **Bruni** gewinnt → **gulden**.
   (Give gulden to Truhe → Truhe frisst sie fast; Gag, Münze wird ausgespuckt.)
3. Bakery: Mit **Mutter Krume** reden: Götterspeise wird nicht fest, Würfelform verschwunden („I lent it to
   some rattly fellow for his card games“). Florian bekommt einen Keks.
4. Dungeon Gate: **Gnatz** will einen Gulden **und** einen unterschriebenen **waiver**, gibt das Formular aus.
   Use waiver: Bruni „runes only, and only in stone“, Florian unterschreibt mit einem Autogramm über das
   ganze Blatt (ungültig, neues Formular), **Elowen** unterschreibt winzig klein → gültig.
   Gulden + Formular an Gnatz → Eintritt; die Klappe des Zollhäuschens geht zu (Stempelgeräusch), der Eingang ist frei.
5. Guard Room: **Klapperich** lässt niemanden zur schweren Tür. Glocke ansehen (kein Klöppel).
   **Florian**: Use mace with shift bell → Cutscene, Klapperich geht in den Feierabend (taucht im Finale
   wieder auf). Kartentisch → **cubeMould** nehmen.
6. Mushroom Grotto (jederzeit nach Schritt 4 erreichbar): **Sporian** gibt fortschrittsabhängige Hinweise.
   Redet **Elowen** mit ihm, entsteht ein kleines Gespräch über Lampenfieber → `elowenBrave`.
   (Vorher: Elowens Frostzauber lässt es nur auf Florians Kopf schneien.)
7. Wobbly Corridor: **Wabbel** blockiert. Versuche geben Gags: Florian drückt → Schild wird blitzblank geputzt;
   Bruni + Liesel → Axt wird eingesogen und poliert wieder ausgespuckt; Talk to Wabbel → er ist einsam,
   „never met anyone quite like me“. Look at Wabbel → „a perfect cube“. Give cheeseSandwich →
   „Delicious. But I'm still lonely.“
8. Zurück in die Bakery: Give cubeMould to Mutter Krume → **liquidJelly**.
   **Elowen**: Use spellbook with liquidJelly → Zauberauswahl → Frost → **wobbleCube**.
9. Wobbly Corridor: Give wobbleCube to Wabbel → Cutscene mit Liebesmotiv: Wabbel verliebt sich, beide
   wackeln davon. Lauffläche zum Brew Cellar wird freigegeben.
10. Brew Cellar: Dialog mit **Mortimer**. Drohen/Kämpfen führt zu nichts (Gags). Er will nur, dass jemand seine
    Gedichte hört. Option „listen to a poem“ (schreckliches Gedicht in Küchenlatein, Portativ dazu), dann – nur als **Elowen** –
    „I… write poems too.“ → sie liest stotternd ihres vor → Mortimer ist gerührt, gibt den **breweryKey**
    zurück und wird als Festbarde eingeladen.
11. Market Square: Give breweryKey to Pomp → **Finale**-Cutscene: Beer Festival, Wimpel und Stände
    (Zustandsbilder), Bauerntanz, Klapperich trinkt Bier (läuft durch die Rippen), Wabbel und Wobble Cube schunkeln,
    Mortimer liest vor, Pomp hält eine viel zu lange Rede. Abspann als scrollender Text mit Abspannmusik.

### 21.8 Gegenstände (`id`)
spellbook (Elowen, fest), mace (Florian, fest), liesel – die Axt (Bruni, fest), cheeseSandwich (Bruni, Gag),
pocketMirror (Florian, Gag), tenFootPole (Bruni, OSR-Gag, §21.2), gulden, waiver (Zustände blank/signed – Icon und Name wechseln),
cubeMould, liquidJelly, wobbleCube, breweryKey, cookie (Florian, von Krume, Gag).

### 21.9 Umfang Text und Klang
Jedes Objekt hat mindestens „Look at“; wichtige Objekte haben für jeden Helden eigenen Text. Jede
Nicht-Lösung, die ein Spieler plausibel versucht, bekommt eine eigene witzige Antwort statt der Standardantwort.
Jede Aktion mit sichtbarer Wirkung hat einen Effekt (Tür, Glocke, Stempel, Zauber, Schmatzen, Münze …).
Ziel: ca. 30–45 Minuten Spielzeit beim ersten Durchspielen.

---

## 22. Meilensteine und Abnahme

Jeder Meilenstein endet mit: `cargo build` ohne Warnungen, `cargo test` grün, `cargo clippy` sauber, kurzer
Notiz im Commit, was neu ist. Ab M4 zusätzlich: Durchspiel-Test(s) grün.

| M | Inhalt | Abnahme |
|---|---|---|
| **M0** | Spielfenster + Dev-Fenster (zwei Fenster auf macOS prüfen), 320×240-Puffer, Skalierung, Hauptschleife, PNG-Laden, Blitting mit Alpha, eigener Cursor | Testbild in beiden Fenstern, `--shot` funktioniert |
| **M1** | Font-Format + Gaukler-7-Font, Messen, Umbruch, Kontur; Widgets; Standard-Layout | Demo-Bildschirm mit allen Widgets; Umbruch-Tests |
| **M2** | Räume, Raum-JSON, Objekte mit Zuständen, Z-Sortierung, Kamera/Scrollen, Hit-Test, Platzhalter | Testraum, Hover zeigt den Satz in der Satzzeile |
| **M3** | Akteure, Kostüme mit Rückfallkette und Ereignissen, Wegfindung, Skalierung, Folgen der Party | Held läuft per Klick um Hindernisse, die anderen folgen |
| **M4** | QuickJS, prelude, DSL, Tasks, Verben und Maussteuerung, Satzzeile, Inventar, Sprechtext, Reaktionsformen | Mini-Spiel mit 2 Räumen komplett in JS; erster Headless-Test |
| **M5** | Audio: `rodio`, Musik/Atmo mit Überblendung, Effekte positional, Schritte; Synthesizer für `.sfx` und `.song`; `assettool sfx/song` | Raumwechsel blendet Musik über; Schritte je Untergrund; Synth-Tests |
| **M6** | Hot Reload (JS, PNG, Raum, Kostüm, Font, Audio), Fehleranzeige, Autosave/`--resume` | Script und `.song` während des Spiels ändern → neu, Zustand gleich |
| **M7** | Dev-Fenster: Inspector, Console/REPL, Room Editor, Audio-Tab, Overlays, Snapshots | Hotspot in der Engine zeichnen, speichern, sofort klickbar |
| **M8** | Dialoge, Cutscenes mit Überspringen, Party-Wechsel und Geben, Speichern/Laden/Optionen-UI | Dialog-Test, Skip ergibt gleichen Zustand wie Zuschauen |
| **M9** | „Wabbel Must Go!“ vollständig mit Platzhaltergrafik | Komplett-Durchspieltest grün; per Hand spielbar |
| **M10** | Musik und Effekte für das Spiel als `.song`/`.sfx` | Jeder Raum hat Musik und Atmo, jede wichtige Aktion einen Effekt |
| **M11** | Grafiken mit codex + `assettool`, Kontaktbogen | Alle Räume/Figuren/Icons echt; `assettool check` ohne Verstöße; Screenshots je Raum |

---

## 23. Nicht-Ziele (Version 1)

Lokalisierung/mehrere Sprachen, Sprachausgabe, Gamepad/Touch, Hot Reload von Rust-Code, ein JS-Editor in
der Engine (man nutzt den eigenen Editor), Shader/Nachbearbeitungseffekte, Netzwerk, Mod-Verwaltung,
Distribution/Installer, Zwischensequenzen als Video, MIDI/MOD-Import.

---

## 24. Offene Fragen (für die nächste Iteration)

**Bereits entschieden:**
- *Namen:* Engine „Gaukler“, „Ser Florian“ bleibt (für Deutsche ebenso exotisch), Spieltitel „Wabbel Must Go!“. Alle deutschen Eigennamen bleiben auch im
  englischen Spiel deutsch, als Charme: Schummerbrück, Elowen Tauglanz, Ser Florian Strahlemann, Brunhild
  „Bruni“ Kupferzopf, Liesel, Pankraz Pomp, Truhe, Grunzhilde, Mutter Krume, Gnatz, Klapperich, Sporian,
  Wabbel, Mortimer. Rollenbezeichnungen davor sind englisch („Mayor Pomp“, „Granny Grunzhilde“). In Texten
  darf das Spiel gelegentlich augenzwinkernd darauf eingehen, aber keine Übersetzungswitze erklären.
- *Bühne:* 320×160, darunter 80 px für Satzzeile, Verben, Inventar, Party.
- *Party:* Helden folgen dem aktiven Helden (abschaltbar).
- *Dev-Werkzeuge:* zweites natives Fenster im selben Pixel-Look.
- *Font:* 7 px Versalien, 5 px x-Höhe, 10 px Zeilenhöhe.
- *Verben:* die 9 klassischen, 3×3; „Walk to“ implizit; Linksklick = Standardverb, Rechtsklick = abbrechen
  bzw. „Look at“.
- *Audio:* von Anfang an – Musik pro Raum, Atmo, Effekte, Schritte.
- *Grafik:* 320×240; jedes Bild höchstens 256 Farben mit eigener Palette, indiziertes PNG (§20).
- *Sprache:* Code, Kommentare und Spieltexte englisch; keine Lokalisierung.
- *Setting:* grob das Heilige Römische Reich um 1500, mit Magie und OSR-Tropes (§21.2).
- *Musikquelle:* Musik und Effekte des Beispielspiels entstehen vollständig mit dem eingebauten Synthesizer
  (`.song`, `.sfx`); OGG/WAV bleiben für andere Spiele unterstützt.

**Noch offen:** nichts. Das Dokument ist bereit für die Implementierung, sofern keine neuen Wünsche kommen.
