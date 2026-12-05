# Bilderrahmen-Generator

Rust-Applikation, die parametrische Bilderrahmen als **3D-druckoptimierte STL-Dateien** erzeugt.
Der Rahmen lässt sich **ohne Werkzeug und ohne Kleber** zusammensetzen.

## Funktionen

- **Bildgrösse** frei wählbar oder als Format (9×13 bis A4), Hoch-/Querformat
- **Rahmenform**: rechteckig, abgerundete Ecken, achteckig, oval
- **Profil** der Vorderkante: flach, 45°-Fase oder abgerundet; optionale Innenfase am Fenster
- **Rahmenbreite**, Bildüberdeckung, Vorderwand, Glas-/Bild-/Rückwanddicke einstellbar
- **Aufhängung**: integriertes Schlüsselloch oder integrierter Zackenaufhänger (in die obere Leiste eingelassen)
- **Standfuss**: aufsteckbare Füsse mit wählbarer Neigung
- **Automatische Teilung**: Ist der Rahmen grösser als das Druckbett, wird er in 2 oder 4 Teile mit
  Schwalbenschwanz-Steckverbindungen zerlegt (Rückwand ebenso)
- 3D-Vorschau, Export aller STL-Dateien inkl. Montageanleitung und Konfiguration

## Werkzeuglose Konstruktion

| Teil | Prinzip |
|---|---|
| Rahmen | wird mit der Sichtseite nach unten gedruckt; Falz für Glas, Bild und Rückwand |
| Rahmenteile | Schwalbenschwanz-Verbindungen, senkrecht ineinandergesteckt; Glas und Rückwand halten die Teile zusätzlich in der Ebene |
| Rückwand | liegt bündig in der Falz |
| Drehriegel | werden auf geschlitzte Schnapp-Zapfen an der Rahmenrückseite gedrückt, rasten ein und lassen sich über die Rückwand drehen |
| Aufhängung | Schlüsselloch bzw. Zackenleiste direkt im Rahmen, Tasche für den Nagelkopf |
| Standfuss | Fuss mit schräger Nut wird auf die untere Leiste gesteckt |

## Druckoptimierung

- Alle Teile liegen bereits in Druckrichtung und brauchen **keine Stützstrukturen**
- Schrägen (Fasen, Rundungen, Zapfenköpfe) sind echte Flächen, keine Treppenstufen
- Abgerundetes Profil: der untere Teil ist als 45°-Fase ausgeführt, damit kein Überhang entsteht
- Schlüsselloch-Tasche mit 45°-Übergang zur Lippe
- Fase in der Riegelbohrung gegen den „Elefantenfuss“
- Netze sind wasserdicht und mannigfaltig (jede Kante genau zweimal benutzt), was in den Tests geprüft wird

## Bauen und Starten

```sh
cargo build --release
./target/release/bilderrahmen-generator            # grafische Oberfläche
```

Ohne Oberfläche:

```sh
bilderrahmen-generator standard-konfig > rahmen.json      # Konfiguration erzeugen, anpassen
bilderrahmen-generator export -k rahmen.json -a ausgabe/  # STL-Dateien schreiben
bilderrahmen-generator export --breite 130 --hoehe 180     # Standardwerte mit eigener Bildgrösse
```

## Ausgabe

| Datei | Inhalt |
|---|---|
| `rahmen.stl` bzw. `rahmen_teil_N.stl` | Rahmen (ggf. geteilt) |
| `rueckwand.stl` bzw. `rueckwand_teil_N.stl` | Rückwand |
| `drehriegel.stl` | alle Drehriegel auf einer Platte |
| `standfuesse.stl` | Standfüsse (falls gewählt) |
| `anleitung.txt` | Druck- und Montageanleitung |
| `konfiguration.json` | verwendete Parameter |

## Aufbau des Codes

- `src/extrude.rs` – Geometrie-Engine: Schichten mit korrespondierenden Konturen werden zu einem
  wasserdichten Netz verbunden (eingeschränkte Delaunay-Triangulierung je z-Ebene, Seitenwände
  ohne T-Stösse)
- `src/design.rs` – Konstruktion aller Bauteile
- `src/gui.rs` – Oberfläche (egui) mit 3D-Vorschau
- `src/mesh.rs` – Netz, STL-Export, Dichtheitsprüfung
- `src/params.rs` – Parameter

## Tests

```sh
cargo test --release
```

Die Tests erzeugen alle Kombinationen aus Form, Profil, Aufhängung und Standfuss sowie geteilte
Grossformate und prüfen jedes Netz auf Dichtheit, positives Volumen und Passung aufs Druckbett.
