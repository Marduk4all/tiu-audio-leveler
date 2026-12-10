# Lizenzen mitgelieferter Fremdbestandteile

## Audioformate (Kommandozeile und Desktop-App)

Seit Version 0.4 sind diese Bibliotheken unverändert fest eingebaut:

| Bestandteil | Zweck | Lizenz | Datei | Quellcode |
|---|---|---|---|---|
| Symphonia 0.6.1 | MP3, M4A/AAC/ALAC, FLAC, OGG, AIFF lesen | MPL 2.0 | `MPL-2.0.txt` | <https://github.com/pdeljanov/Symphonia> |
| LAME (in `mp3lame-sys` 0.2.0) | MP3 schreiben | LGPL | `LGPL-LAME-COPYING.txt` | <https://crates.io/crates/mp3lame-sys> |
| libopus 1.3.1 (als Rust-Übersetzung in `unsafe-libopus` 0.2.0) | Opus schreiben und lesen | BSD 3-Clause | `BSD-libopus-LICENSE.txt` | <https://github.com/DCNick3/unsafe-libopus> |
| `mp3lame-encoder` 0.3.0, `mp3lame-sys` 0.2.0 | Rust-Anbindung an LAME | LGPL 3.0 | `mp3lame-rust-LICENSE.txt`, `GPL-3.0.txt` | <https://github.com/DoumanAsh/mp3lame-encoder> |

Wer LAME ändern oder austauschen möchte, kann das Programm aus dem offenen
Quellcode dieses Projekts neu bauen (`cargo build --release`); die genauen
Versionen stehen in `Cargo.lock`.

### LGPL-Hinweis zu LAME (Prüfung vom 2026-12-07)

Eingebunden ist nur die Bibliothek `libmp3lame` (LAME-Quellcode, LGPL 2 oder
neuer, mitgeliefert im Crate `mp3lame-sys` 0.2.0, Verzeichnis `lame-4.0`); der
GPL-lizenzierte Decoder `mpglib` und das Kommandozeilenprogramm `lame` sind
nicht enthalten. Die Rust-Anbindung steht unter LGPL 3.0. Das Programm bindet
die Bibliothek statisch ein. Dafür gilt:

- **Lizenztexte** liegen jeder Auslieferung bei (dieser Ordner, auch in der
  macOS-App unter `Contents/Resources/licenses`).
- **Quellcode und Neubau:** Der vollständige Quellcode dieses Programms ist
  öffentlich (<https://github.com/Marduk4all/tiu-audio-leveler>). Mit
  `cargo build --release` lässt sich das Programm mit einer geänderten oder
  anderen Version von LAME neu bauen (Ersatz des Crates `mp3lame-sys` oder
  `[patch]` in `Cargo.toml`); die verwendeten Versionen stehen in `Cargo.lock`.
- **Rückübersetzung zum Zweck der Fehlersuche bei solchen Änderungen** wird
  durch die Lizenz dieses Programms (MIT/Apache-2.0) nicht verboten.
- LAME wird unverändert verwendet.

Dies ist eine technische Einschätzung des Projekts, keine Rechtsberatung. Wer
das Programm in einem Produkt weitergibt, prüft die Pflichten selbst.

`ffmpeg` (nur für AAC-Ausgabe) wird **nicht**
mitgeliefert, sondern nur aufgerufen, wenn es installiert ist.

## Eingebettete Schriften (nur Desktop-App)

Die grafische Oberfläche nutzt egui, das Schriften in das Programm einbettet
(Crate `epaint_default_fonts`):

| Schrift | Lizenz | Datei |
|---|---|---|
| Hack, Noto Emoji | SIL Open Font License 1.1 | `OFL-1.1-Hack-Noto.txt` |
| Ubuntu Light | Ubuntu Font Licence 1.0 | `Ubuntu-font-1.0.txt` |

## KI-Rauschminderung (seit Version 0.5)

Fest eingebaut, ohne Netzwerkzugriff zur Laufzeit:

| Bestandteil | Zweck | Lizenz | Datei | Quellcode |
|---|---|---|---|---|
| DeepFilterNet3: libDF (Commit `7b14b89`, eingebunden in `vendor/deepfilter`, auf Inferenz verkleinert) und Modellgewichte (`DeepFilterNet3_onnx.tar.gz`) | KI-Rauschminderung | MIT oder Apache-2.0 (Code und Gewichte, laut Projekt) | `DeepFilterNet-LICENSE-MIT`, `DeepFilterNet-LICENSE-APACHE` | <https://github.com/Rikorose/DeepFilterNet> |
| tract 0.21.4 (ONNX-Inferenz in Rust) und Abhängigkeiten | Ausführen des Modells | MIT oder Apache-2.0 | siehe Crates | <https://github.com/sonos/tract> |

Hinweise: Die Abhängigkeit `tiny-keccak` (über `rust-ini`) steht unter CC0-1.0
(Public Domain), `ar_archive_writer` (nur beim Bauen von tract) unter Apache-2.0
mit LLVM-Ausnahme. Die Sicherheitsmeldung RUSTSEC-2026-0217 (NNEF-Parser von
tract) betrifft uns nicht, weil nur das eingebaute ONNX-Modell geladen wird;
begründete Ausnahme in `deny.toml`.
