# Backlog: Funktionsumfang in Richtung Auphonic

Stand: 2026-12-05, Ausgangsversion 0.3.0. Status: Version 0.4 (A1, A2, A3, A5, B1) als v0.4.0 veröffentlicht (2026-12-07); Version 0.5 (B3, B2, B11, A6) als v0.5.0 veröffentlicht (2026-12-10), Fehlerbehebung v0.5.1 (Brummen wird bei KI-Rauschminderung wieder erkannt, 2026-12-10), v0.5.2 (KI-Umschaltmodus smooth, Menü Rauschreduktion, Leveler-Standard 100 %, Preset ki-rauschminderung, 2026-12-11); Version 0.6 (B5 Enthallung, erste Stufe) als v0.6.0 vorbereitet; alles andere ist Planung.

**Offen aus 0.4:** Hörtest des Brummfilters an echten Aufnahmen; LGPL-Pflichten für LAME (technisch geprüft und in `licenses/README.md` dokumentiert, 2026-12-07; Rechtsberatung steht aus); Videoeingabe bleibt bei A7. Erledigt: Release-Bau auf Windows und Linux (v0.4.0).

## Bewertung

**Nötigkeit**

- **P1 – nötig:** ohne das ist das Programm im Alltag klar unterlegen oder für viele Nutzer unbrauchbar.
- **P2 – wichtig:** deutlicher Mehrwert, typischer Grund, Auphonic zu nutzen.
- **P3 – nett:** Nischen oder Komfort.
- **– nicht empfohlen:** passt nicht zu „lokal, offline, ohne Konto“.

**Aufwand** (grobe Schätzung inklusive Tests, GUI, CLI, Doku)

- **S:** bis 3 Tage
- **M:** 1–2 Wochen
- **L:** 3–5 Wochen
- **XL:** mehr als 5 Wochen

**Risiko:** Unsicherheit, ob Klang oder Technik überzeugen (niedrig / mittel / hoch).

## Ausgangslage

Vorhanden: Adaptive Leveler, spektrale Rauschminderung mit automatischem oder gelerntem Profil, Griffgeräusch-Absenkung, Hochpass, Kompressor, Pausen-Absenkung, Lautheitsnormalisierung (Datei/Album), True-Peak-Limiter, Presets, Batch, JSON-Report, GUI mit A/B-Vorschau, CLI. Nur WAV/RF64, mono/stereo.

## Vorgabe zur Auslieferung (festgelegt am 2026-12-05)

Grundsatz: **herunterladen, entpacken, läuft.** Nutzer sollen für die Kernfunktionen nichts nachinstallieren. (Wie bisher setzt nur die Linux-Desktop-App GTK 3 und die üblichen Grafikbibliotheken voraus.)

| Bereich | Vorgabe |
|---|---|
| Einlesen weiterer Formate, FLAC-Ausgabe, KI-Rauschminderung (A1, A2, B2) | fest eingebaut. Modelllizenz für B2 vorher prüfen. |
| MP3-Ausgabe (A3) | mitliefern (LAME, entschieden am 2026-12-05); LGPL-Pflichten vor Release prüfen |
| Opus-Ausgabe und -Eingabe (A3) | fest eingebaut (libopus als reine Rust-Übersetzung `unsafe-libopus`, BSD) |
| AAC-Ausgabe und Video (A3, A7) | optional über ein vorhandenes `ffmpeg`; ohne `ffmpeg` funktioniert alles andere |
| Transkriptionsmodelle (E1) | nur auf ausdrücklichen Wunsch nachladen |

Opus war zunächst über `ffmpeg` entschieden (2026-12-05) und ist seit dem 2026-12-06 fest eingebaut, damit es ohne Installation unter allen Systemen läuft. MPL-2.0 und LGPL-3.0 sind in `deny.toml` zugelassen.

## Backlog

### A. Formate, Metadaten, Alltagstauglichkeit

| ID | Feature | Prio | Aufwand | Risiko | Hinweise |
|---|---|---|---|---|---|
| A1 ✅ | Eingabe MP3, M4A/AAC, FLAC, OGG, AIFF | P1 | M | niedrig | `symphonia` (MPL-2.0, steht noch nicht in `deny.toml`). Opus separat prüfen. Seek für Mehrpass nötig. Fest eingebaut. |
| A2 ✅ | Ausgabe FLAC | P1 | S | niedrig | |
| A3 ✅ | Ausgabe MP3, AAC, Opus mit Bitrate und Mono-Downmix | P1 | M | mittel | MP3 mitliefern (LAME, LGPL); AAC über optionales `ffmpeg` (patentbehaftet); Opus fest eingebaut. |
| A4 | Mehrere Ausgabeformate pro Lauf | P2 | S | niedrig | nach A2/A3 |
| A5 ✅ | Metadaten übernehmen und bearbeiten (Titel, Autor, Album, Cover, ID3/Vorbis/MP4) | P1 | M | niedrig | nach A1/A3 |
| A6 ✅ | BWF `bext`, iXML, Cue-Marker erhalten | P2 | S | niedrig | wichtig für Video und Rundfunk |
| A7 | Video rein/raus (Tonspur bearbeiten, Bild unverändert kopieren) | P2 | M | niedrig | über optionales, vorhandenes `ffmpeg` |
| A8 | Überwachter Ordner (Watch Folder) | P3 | S | niedrig | CLI zuerst |
| A9 | Variablen in Dateinamen und Metadaten | P3 | S | niedrig | Dateinamen-Muster gibt es schon |

### B. Klangbearbeitung

| ID | Feature | Prio | Aufwand | Risiko | Hinweise |
|---|---|---|---|---|---|
| B1 ✅ | Brummfilter 50/60 Hz + Harmonische, automatisch erkannt | P1 | S–M | niedrig | Pre-Chain ist vorbereitet |
| B2 ✅ | KI-Rauschminderung für wechselnde Geräusche („Dynamic Denoiser“) | P1 | L | mittel | Umgesetzt mit DeepFilterNet3 (`vendor/deepfilter` = libDF Commit 7b14b89, tract 0.21.4, Modell eingebaut). Einstellung `denoise.engine = ai`, `--ai`, `--ai-reduction-db`; Vorstufe in 48 kHz mit exakt gleicher Länge. Hörtest durch den Nutzer: klingt besser als der spektrale Entrauscher. Offen: tract-Sicherheitsmeldung RUSTSEC-2026-0217 (in `deny.toml` begründet ignoriert, Behebung ab tract 0.21.16 kollidiert mit wgpu), Brummfilter/Hochpass laufen nach der KI. |
| B3 ✅ | De-Esser | P1 | S–M | niedrig | |
| B4 | De-Plosive | P2 | M | mittel | baut auf der Griffgeräusch-Erkennung auf |
| B5 ✅ | Enthallung (De-Reverb) | P2 | L | hoch | Erste Stufe fertig: adaptiver spektraler Schätzer (Habets-Form) mit blinder T60-Erkennung, Opt-in. Offen: Kalibrierung an echten Aufnahmen, DRR-Schätzung, bandweise T60, WPE oder Modell als zweite Stufe |
| B6 | Auto-EQ für Stimme, je Sprecher und zeitvariabel | P2 | L | hoch | Vorstufe: einfacher Klang-EQ (S) |
| B7 | Atemgeräusche absenken | P2 | M | mittel | |
| B8 | Musik/Sprache unterscheiden, Musik anders leveln | P1 | L | mittel | schützt Jingles vor Rauschminderung und Pumpen |
| B9 | Leveler-Modi: Kompressorstufen, Broadcast-Grenzen (MaxLRA, MaxS, MaxM) | P2 | M | niedrig | |
| B10 | Mehrere Rauschprofile pro Datei | P2 | M | mittel | entfällt weitgehend, wenn B2 gut ist |
| B11 ✅ | Normalisierung nach Dialog-Lautheit und RMS (ACX/Audible), Dual-Mono, Peak „Auto“ | P2 | S–M | niedrig | |
| B12 | Sprache isolieren (alles außer Stimme entfernen) | P3 | M | mittel | nach B2 |
| B14 ✅ | Anwendungs-Presets (`raum-enthallt`, `video-outdoor`, `konzert-musik`) und Preset-Assistent (App und `preset wizard`) | P2 | M | niedrig | Szenarientest 2026-12-11 (`tests/preset_scenarios.rs`, `tests/controls.rs`). Offen: Hörtest mit echten Aufnahmen, besonders KI-Rauschminderung bei Wind und Video; Musik/Sprache-Erkennung (B8) würde den Assistenten für gemischtes Material ersetzen. |
| B13 | Bandbreitenerweiterung, „Studio Voice“ (Stimme rekonstruieren) | – | XL | hoch | generative Modelle, verfälscht möglicherweise das Original |

### C. Mehrspur

| ID | Feature | Prio | Aufwand | Risiko | Hinweise |
|---|---|---|---|---|---|
| C1 | Mehrspur-Grundgerüst: Spuren laden, je Spur bearbeiten, Mixdown, Master-Normalisierung, GUI | P1 | XL | mittel | Voraussetzung für C2–C7. Größter Funktionsunterschied bei Interviews. |
| C2 | Adaptives Noise Gate je Sprecher | P1 | M | mittel | |
| C3 | Übersprechen entfernen (Mic Bleed) | P2 | L | hoch | |
| C4 | Musik-Ducking, Vordergrund/Hintergrund je Spur, Loop/Trim | P2 | M | niedrig | Logik aus TIU Audio Ducker wiederverwenden |
| C5 | Spuren synchronisieren inkl. Drift-Korrektur | P3 | L | hoch | |
| C6 | Panorama je Spur, Einzelspuren exportieren | P3 | S | niedrig | |
| C7 | Intro/Outro mit Überlappung und Ducking | P2 | M | niedrig | auch ohne C1 machbar |

### D. Automatisches Schneiden

| ID | Feature | Prio | Aufwand | Risiko | Hinweise |
|---|---|---|---|---|---|
| D1 | Schnitt-Grundgerüst: Schnittliste, Modi „schneiden / stumm / nur Liste“, Anzeige und Korrektur in der Wellenform | P2 | L | mittel | bricht die Zusage „Ausgabelänge = Eingabelänge“, daher nur optional |
| D2 | Lange Pausen kürzen | P2 | S | niedrig | nach D1, VAD ist vorhanden |
| D3 | Export der Schnittliste (Audacity, Reaper, Audition, EDL, FCPXML) | P2 | S–M | niedrig | nach D1 |
| D4 | Füllwörter entfernen (äh, ähm) | P2 | L | hoch | eigenes Modell oder aus E1 abgeleitet |
| D5 | Husten, Räuspern, Niesen entfernen | P3 | M–L | hoch | |
| D6 | Musikabschnitte herausschneiden | P3 | S | niedrig | nach D1 und B8 |

### E. Transkript, Kapitel, Veröffentlichung

| ID | Feature | Prio | Aufwand | Risiko | Hinweise |
|---|---|---|---|---|---|
| E1 | Lokale Transkription (Whisper), Export TXT, SRT, VTT, JSON | P2 | L | mittel | `whisper.cpp` oder `candle`; Modell nur auf ausdrücklichen Wunsch nachladen |
| E2 | Sprecher erkennen (Diarisierung) | P3 | L | hoch | bei Mehrspur ergibt sich der Sprecher aus der Spur |
| E3 | Kapitelmarken: importieren, bearbeiten, in MP3/M4A schreiben, als Text/JSON exportieren | P2 | M | niedrig | nach A3/A5 |
| E4 | Zusammenfassung, Shownotes, Kapitelvorschläge (lokales LLM oder eigener API-Schlüssel) | P3 | L | mittel | nach E1; Offline-Versprechen beachten |
| E5 | Transkript-Editor | P3 | L | mittel | |
| E6 | Untertitel ins Video einbrennen, Audiogramm | P3 | M–L | niedrig | nach E1 und A7 |
| E7 | Upload zu YouTube, SFTP, S3, Podcast-Hostern | P3 | L | mittel | laufende Pflege je Dienst; Alternative: Skript-Hook nach dem Export (S) |

### F. Analyse und Automatisierung

| ID | Feature | Prio | Aufwand | Risiko | Hinweise |
|---|---|---|---|---|---|
| F1 | Audio-Inspector: Verlauf von Lautheit, Leveler-Gain und Rauschen über der Wellenform | P2 | M | niedrig | macht die Bearbeitung nachvollziehbar |
| F2 | Abschnitte manuell korrigieren (Musik markieren, Bereiche ausnehmen, Filter je Abschnitt) | P2 | L | mittel | |
| F3 | Statistik-Export als Text/HTML | P3 | S | niedrig | JSON gibt es schon |
| F4 | Lokale HTTP-API | P3 | M | niedrig | CLI deckt das meiste ab |
| F5 | Notarisierung und Installer | P2 | S–M | niedrig | kein Auphonic-Feature, senkt die Einstiegshürde; Apple-Konto kostet Geld |
| – | Cloud-Dienst, Konten, Teams, Guthaben, Zapier | – | – | – | widerspricht „lokal und offline“ |

## Empfohlene Reihenfolge

| Version | Thema | Inhalt | Summe grob |
|---|---|---|---|
| 0.4 | Formate | A1, A2, A3, A5, B1 | 4–6 Wochen |
| 0.5 | Klang | B3, B2, B11, A6 | 5–7 Wochen |
| 0.6 | Musik und Video | B8, A7, C7, B9, F1 | 7–10 Wochen |
| 1.0 | Mehrspur | C1, C2, C4 | 8–12 Wochen |
| 1.1 | Schneiden | D1, D2, D3 | 4–7 Wochen |
| 1.2 | Sprache zu Text | E1, E3, D4 | 7–11 Wochen |
| danach | nach Bedarf | B4–B7, C3, C5, E2, E4–E7, übrige P3 | offen |

C1 ist P1, kommt aber erst nach den kleineren P1-Punkten, weil Formate und Klang jedem Nutzer sofort helfen. Wer vor allem Interviews mit getrennten Spuren bearbeitet, zieht 1.0 vor.

## Vor der Umsetzung zu klären

1. **Zielgruppe** (vor 0.6): eher eine gemischte Datei (dann B vor C) oder getrennte Sprecherspuren (dann C früh)?
2. **KI-Modelle:** größeres Programm und eventuell nicht bitgenau gleiche Ergebnisse (B2, E1) in Ordnung?
3. **Architektur:** Mehrspur und Schneiden ändern Grundannahmen der Pipeline. Vor C1 und D1 je eine kurze Entwurfsphase.

Vor B2, B5, B6 und D4 lohnt sich ein Prototyp von wenigen Tagen mit Hörtest an echten Aufnahmen.

## Quellen zum Auphonic-Umfang

- <https://auphonic.com/features>
- <https://auphonic.com/help/algorithms/singletrack.html>
- <https://auphonic.com/help/algorithms/multitrack.html>
- <https://auphonic.com/help/web/production.html>
- <https://auphonic.com/help/algorithms/speech_recognition.html>
