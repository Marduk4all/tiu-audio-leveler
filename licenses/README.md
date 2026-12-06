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

`ffmpeg` (nur für AAC-Ausgabe) wird **nicht**
mitgeliefert, sondern nur aufgerufen, wenn es installiert ist.

## Eingebettete Schriften (nur Desktop-App)

Die grafische Oberfläche nutzt egui, das Schriften in das Programm einbettet
(Crate `epaint_default_fonts`):

| Schrift | Lizenz | Datei |
|---|---|---|
| Hack, Noto Emoji | SIL Open Font License 1.1 | `OFL-1.1-Hack-Noto.txt` |
| Ubuntu Light | Ubuntu Font Licence 1.0 | `Ubuntu-font-1.0.txt` |
