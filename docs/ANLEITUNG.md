# TIU Audio Leveler / tiu-audio-leveler – Bedienungsanleitung

[English](GUIDE.md) · **Deutsch**

TIU Audio Leveler (Oberfläche) bzw. `tiu-audio-leveler` (Kommandozeile) bearbeitet Sprachaufnahmen im Stapel, offline und ohne weitere Installation:

```
Brummfilter → Hochpass → Rauschreduktion + Knackser-Absenkung → Enthallung → Leveler (+ Pausen-Absenkung)
         → Kompressor → De-Esser → Loudness-Normalisierung → True-Peak-Limiter → Ausgabe
```

- **Brummfilter:** Erkennt Netzbrummen (50 oder 60 Hz samt Harmonischen) und entfernt es mit schmalen Kerbfiltern. Ohne erkanntes Brummen bleibt das Signal unverändert.
- **Hochpass:** Entfernt Rumpeln und Trittschall unter etwa 70 Hz.
- **Rauschreduktion:** Das Rauschprofil wird automatisch aus den ruhigsten Sprechpausen jeder Datei bestimmt und spektral abgezogen.
- **KI-Rauschminderung (Standard, `--spectral` schaltet auf die spektrale um):** DeepFilterNet3 arbeitet statt der spektralen Rauschreduktion und entfernt auch kurze Störgeräusche (Tastatur, Klicks) und wechselndes Rauschen. Etwa 10-fache Echtzeit je Kern, nur für Sprache, das Ergebnis kann sich zwischen Prozessoren in den letzten Bits unterscheiden. Siehe „KI-Rauschminderung“ unten.
- **Knackser-Absenkung:** Erkennt Griffgeräusche und Knackser (tieffrequente Störungen ohne Sprachanteil) und senkt dort die Tiefen ab. Der Leveler hebt sie nicht an.
- **Enthallung** (optional, Default aus): Unterdrückt den späten Nachhall des Raumes (Hallfahnen nach Wörtern). Im Modus `auto` erkennt die Analyse die Nachhallzeit aus den Sprachausklängen und regelt die Stärke über die Zeit: trockene Stellen bleiben unberührt, hallige werden bearbeitet, Raumwechsel werden nachgeführt. Die Stärke lässt sich über 100 % hinaus überschießen (bis 130 %). Am wirksamsten bei Hallfahnen in Pausen und Wortenden; Hall während der Sprache lässt sich mit einem Mikrofon kaum trennen. Mit der Stärke sinkt der Sprachpegel um einige dB (der Leveler gleicht das aus), und die Sprache klingt trockener.
- **Leveler:** Gleicht unterschiedlich laute Sprecher und Phrasen an. Die Gain-Wechsel liegen in den Pausen, Pausen werden nicht angehoben.
- **Pausen-Absenkung** (optional, Default aus): Senkt Sprechpausen auf einen Zielpegel ab.
- **Kompressor:** Fängt kurze laute Stellen (Lachen, Ausrufe) sanft ab, bevor der Limiter hart begrenzen muss.
- **De-Esser** (optional, standardmäßig aus): Dämpft scharfe Zischlaute (S, Sch, Z) in einem schmalen Band. Er greift nur ein, wenn das Band deutlich lauter ist als der Rest des Signals; Stimme und Vokale bleiben unberührt.
- **Normalisierung:** Bringt die integrierte Lautheit (ITU-R BS.1770-4 / EBU R128) auf das Ziel, pro Datei oder als Album. Wahlweise zählt nur die Lautheit der Sprache (Dialog) oder der RMS-Pegel (ACX/Audible); Mono-Dateien lassen sich als Dual-Mono messen (Abschnitt 6).
- **True-Peak-Limiter:** Hält die Obergrenze mit 8-fachem Oversampling ein (Default −1 dBTP).

Eingabedateien werden nie verändert.

---

## 1. Installation

Lade das Archiv für dein System von der Release-Seite und entpacke es:

| Dein Computer | Archiv |
|---|---|
| Mac (jedes Modell, Apple Silicon oder Intel) | `tiu-audio-leveler-<version>-macos.tar.gz` |
| Windows 10/11 (64 bit) | `tiu-audio-leveler-<version>-windows-x64.zip` |
| Linux-Desktop (Ubuntu, Fedora, Debian …) | `tiu-audio-leveler-<version>-linux-x64.tar.gz` |
| Linux-Server / Docker, nur Kommandozeile | `tiu-audio-leveler-<version>-linux-x64-cli-only.tar.gz` |

Bis Version 0.2.0 hieß das Programm Leveled Audio; die Downloads dieser Versionen heißen `leveled-audio-…`.

Die Programme brauchen keine Zusatzinstallation: Windows braucht kein VC++-Redistributable, und das Linux-Archiv „cli-only“ ist statisch gelinkt und läuft auf jeder Distribution. Die Prüfsummen stehen in `SHA256SUMS.txt`:

```bash
shasum -a 256 -c SHA256SUMS.txt --ignore-missing      # macOS
sha256sum -c SHA256SUMS.txt --ignore-missing          # Linux
```

Lege `tiu-audio-leveler` (bzw. `tiu-audio-leveler.exe`) in einen Ordner im `PATH`, z. B. `/usr/local/bin` oder `~/bin`.

**Grafische Oberfläche:** Neben der Kommandozeile liegt `tiu-audio-leveler-gui` (Windows: `tiu-audio-leveler-gui.exe`) im Archiv. Unter Linux liegt sie in `…-linux-x64` und braucht die Grafik- und GTK-Bibliotheken eines üblichen Desktops (X11 oder Wayland, GTK 3), die jede Desktop-Distribution mitbringt. Siehe Abschnitt 3a.

---

### macOS: App beim ersten Start freigeben

TIU Audio Leveler ist kostenlos und wird auf GitHub automatisch aus dem öffentlichen Quellcode gebaut. Die Programme haben keine kostenpflichtige Apple-Entwicklersignatur (Developer ID) und sind nicht von Apple notarisiert. Deshalb blockiert macOS sie beim ersten Start mit einer Meldung wie *„Apple konnte nicht überprüfen, ob „TIU Audio Leveler“ frei von Schadsoftware ist“* und markiert alles, was aus dem Internet geladen wurde, mit einer Quarantäne-Markierung. Freigeben musst du die App nur einmal, danach startet sie normal. Den Download kannst du vorher mit `SHA256SUMS.txt` prüfen.

**Weg 1 – Systemeinstellungen (ohne Terminal):**

1. `TIU Audio Leveler.app` in den Ordner Programme ziehen und per Doppelklick starten. Die Warnung mit **Fertig** schließen (nicht *In den Papierkorb legen*).
2. **Systemeinstellungen → Datenschutz & Sicherheit** öffnen und nach unten zu **Sicherheit** scrollen.
3. Neben *„TIU Audio Leveler“ wurde blockiert …* auf **Dennoch öffnen** klicken und mit Passwort oder Touch ID bestätigen.
4. Im nächsten Dialog noch einmal **Dennoch öffnen** wählen. Ab jetzt startet die App per Doppelklick.

Bis macOS 14 Sonoma geht es schneller: Die App mit gedrückter ctrl-Taste anklicken (Rechtsklick) → **Öffnen** → **Öffnen**.

**Weg 2 – Terminal:** Quarantäne-Markierung entfernen.

```bash
# App im Ordner Programme
xattr -dr com.apple.quarantine "/Applications/TIU Audio Leveler.app"
# Kommandozeilenprogramm, im entpackten Ordner
xattr -d com.apple.quarantine ./tiu-audio-leveler
```

Tipp: `xattr -dr com.apple.quarantine ` (mit Leerzeichen am Ende) eintippen und die App aus dem Finder ins Terminalfenster ziehen – der Pfad wird eingesetzt. `xattr -l "/Applications/TIU Audio Leveler.app"` zeigt, ob die Markierung weg ist.

## 2. Schnellstart

```bash
# Ordner rekursiv bearbeiten: −16 LUFS, −1 dBTP, Rauschreduktion und Leveler an
tiu-audio-leveler process aufnahmen/ -r -o fertig/

# Nur messen, nichts schreiben
tiu-audio-leveler analyze aufnahmen/ -r
```

Nach der Verarbeitung erscheint eine Tabelle mit allen Dateien (Beispiel):

```
Datei     LUFS  dBTP │   dBFS Konf    NR  Kn │ Leveler │   LUFS  dBTP  LRA │  Gain  Kmp  Lim  Status
          ─ Eingang ── │ ───── Rauschen ────── │         │ ──── Ausgang ──── │
004.wav  -25.4  -0.7 │  -54.2 0.83 -11.3  21 │   -3…+7 │  -16.3  -1.1  3.3 │ +10.6  0.4  3.6  ok
```

| Spalte | Bedeutung |
|---|---|
| Eingang LUFS / dBTP | integrierte Lautheit und True Peak der Eingabe |
| Rauschen dBFS | Pegel des Rauschprofils |
| Konf | Konfidenz des Profils, 0–1. **MS** heißt, dass keine ruhigen Pausen gefunden wurden und Minimum Statistics als Ersatz dient. **imp** heißt, das Profil wurde importiert. |
| NR | mittlere Absenkung in den Pausen (dB) |
| Kn | Anzahl erkannter Knackser bzw. Griffgeräusche |
| Leveler | Gain-Bereich des Levelers in Sprache (dB) |
| Ausgang | Lautheit, True Peak und Loudness Range der Ausgabe |
| Gain | Normalisierungs-Gain (dB) |
| Kmp / Lim | größte Absenkung durch Kompressor bzw. Limiter (dB) |

Darunter stehen Hinweise, z. B. zu übersteuerten Eingaben, zur Pausen-Absenkung oder zu einer Lautheitskorrektur.

---

## 3. Befehle

| Befehl | Zweck |
|---|---|
| `tiu-audio-leveler process <EINGABEN>… -o <ORDNER>` | Dateien verarbeiten |
| `tiu-audio-leveler analyze <EINGABEN>…` | nur messen: Lautheit, True Peak, LRA, Rauschpegel, Profil-Konfidenz, Leveler-Vorschau |
| `tiu-audio-leveler profile learn <WAV> -o <profil.json>` | Rauschprofil aus einer Aufnahme lernen, z. B. aus Raumton |
| `tiu-audio-leveler preset list` | eingebaute Presets auflisten |
| `tiu-audio-leveler preset show <name or datei.toml>` | Preset vollständig als TOML ausgeben |

Eingaben können einzelne Audiodateien und Ordner sein (Formate: Abschnitt 9). Mit `-r` werden Unterordner einbezogen, und die Ordnerstruktur bleibt in der Ausgabe erhalten. Alle Befehle kennen `-q` (keine Ausgabe außer Fehlern) und `--help`.

### Wichtige Optionen für `process`

| Option | Wirkung |
|---|---|
| `--preset <name or datei.toml>` | `podcast-natural` (Default, natürlich, −16 LUFS), `podcast-punchy` (Pausen fast still, dichter, Leveler 130 %), `podcast-mono` (−19), `broadcast-r128` (−23), `ai-denoise-only` (nur KI-Rauschminderung, kein Leveling), `room-dereverb` (wie Default plus Enthallung), `video-outdoor` (Handy/draußen: Hochpass 90 Hz, Leveler 130 %, De-Esser), `music-live` (Musik: keine Rauschreduktion, kein Leveler/Kompressor, nur −16 LUFS und Limiter) oder eigene Datei. Die früheren deutschen Namen (`podcast-stereo`, `podcast-kraeftig`, `ebu-r128`, `ki-rauschminderung`, `raum-enthallt`, `konzert-musik`) gelten weiter |
| `--target-lufs <LUFS>` | Ziel-Lautheit, z. B. `--target-lufs -18` |
| `--ceiling-dbtp <dBTP>` | Obergrenze des True Peak, z. B. `--ceiling-dbtp -2` |
| `--ceiling-auto` | Obergrenze nach Ausgabeformat wählen (verlustfrei −1, MP3/AAC/Opus ab 128 kbit/s −1,5, darunter −2 dBTP) |
| `--measure integrated\|dialog\|rms` | was auf das Ziel gebracht wird, siehe Abschnitt 6 |
| `--target-rms <dBFS>` | Ziel für `--measure rms` (Default −20) |
| `--dual-mono` | Mono-Dateien messen, als kämen sie aus zwei Lautsprechern (−3 LU), siehe Abschnitt 6 |
| `--loudness-mode per-file\|album` | Lautheit pro Datei (Default) oder gemeinsamer Gain, siehe Abschnitt 6 |
| `--bit-depth same\|16\|24\|32f` | Bittiefe der Ausgabe (Default `same`; 32-bit-int-Eingaben werden zu 24 bit) |
| `--format wav\|flac\|mp3\|m4a\|opus` | Ausgabeformat (Default `wav`; nur `m4a` braucht `ffmpeg`) |
| `--bitrate <kbit/s>` | Bitrate für MP3, AAC und Opus: 64, 96, 128, 160, 192 (Default), 256, 320 |
| `--mono` | Stereo vor der Bearbeitung auf Mono mischen |
| `--meta FELD=WERT` | Metadaten setzen, mehrfach möglich: `title`, `artist`, `album`, `album-artist`, `genre`, `date`, `comment`, `track`, `track-total`, `disc`, `composer`, `copyright`, `publisher`, `language` |
| `--cover <bild>` | Cover (JPEG oder PNG) einbetten |
| `--no-metadata` | Metadaten der Eingabe nicht übernehmen |
| `--hum auto\|50\|60`, `--no-hum` | Brummfilter: nur bei erkanntem Brummen (Default), immer auf 50/60 Hz oder aus |
| `--reduction-db <dB>` | maximale Rauschabsenkung (Default 12) |
| `--ai` | KI-Rauschminderung (DeepFilterNet3); ist der Standard |
| `--spectral` | spektrale Rauschreduktion statt der KI (schneller) |
| `--ai-reduction-db <dB>` | stärkste Absenkung der KI, 6–100 (Default 60; 100 = unbegrenzt); kleiner klingt natürlicher |
| `--ai-mode <modus>` | Umschaltverhalten der KI: `smooth` (Default, nie „nichts tun“), `auto` (Modell entscheidet), `full` (immer volle Verarbeitung, auch in Pausen), `gain-only` (immer nur Gain-Stufe); hilft gegen Abgehacktes |
| `--dereverb auto\|always\|off` | Enthallung (Default aus): `auto` erkennt den Hall und regelt die Stärke über die Zeit, `always` wirkt durchgehend |
| `--dereverb-preset mild\|medium\|strong` | Wirkung der Enthallung (Default `medium`) |
| `--dereverb-strength <0–130>` | Stärke der Enthallung in Prozent (Default 100, über 100 überschossen); schaltet die Enthallung im Modus `auto` ein |
| `--leveler-strength <0–130>` | Stärke des Levelers in Prozent (Default 100, Preset `podcast-punchy` 130, über 100 überkorrigiert) |
| `--highpass <Hz>` | Hochpass-Frequenz (Default 70) |
| `--knock-reduction <dB>` | Absenkung der Tiefen in Knacksern (Default 15; 0 = nur erkennen) |
| `--compression <0–100>` | Kompressor in Prozent (Default 40) |
| `--pause-floor <dBFS>` | Pausen-Absenkung einschalten, Zielpegel der Pausen, z. B. `-60` |
| `--deesser <dB>`, `--no-deesser` | De-Esser an mit dieser größten Absenkung (0–12 dB, z. B. 6) oder aus (Default) |
| `--no-denoise`, `--no-leveler`, `--no-normalize`, `--no-limiter`, `--no-highpass`, `--no-knock`, `--no-compression`, `--no-pause-floor`, `--no-deesser` | einzelne Stufen abschalten |
| `--set <SCHLÜSSEL=WERT>` | beliebige Einstellung überschreiben, mehrfach möglich, siehe Abschnitt 5 |
| `--naming "<muster>"` | Dateiname der Ausgabe; Platzhalter `{stem}`, `{ext}`, `{preset}`, `{lufs}` |
| `--overwrite` / `--skip-existing` | vorhandene Zieldateien ersetzen bzw. überspringen (ohne beides: Abbruch) |
| `-j <N>` | Anzahl paralleler Dateien (Default: Anzahl Kerne, höchstens 4) |
| `--report-json <datei>` | Report als JSON, siehe Abschnitt 7 |
| `--noise-profile <profil.json>` | dieses Rauschprofil für alle Dateien verwenden |
| `--save-profiles <ordner>` | automatisch bestimmte Profile als `<name>.noise.json` speichern |
| `--export-delta` | entfernte Anteile zusätzlich als `<name>.delta.wav` schreiben (zum Abhören) |

Beispiele:

```bash
# EBU R128, 24 bit, mit JSON-Report
tiu-audio-leveler process interview.wav -o fertig/ --preset broadcast-r128 --bit-depth 24 --report-json report.json

# Stärker entrauschen und kontrollieren, was entfernt wurde
tiu-audio-leveler process interview.wav -o fertig/ --reduction-db 18 --export-delta

# Ein Profil aus Raumton für alle Dateien
tiu-audio-leveler profile learn raumton.wav -o studio.json
tiu-audio-leveler process aufnahmen/ -o fertig/ --noise-profile studio.json

# Dateinamen mit Ziel-Lautheit: interview_-16.wav
tiu-audio-leveler process interview.wav -o fertig/ --naming "{stem}_{lufs}"
```

---

## 3a. Grafische Oberfläche „TIU Audio Leveler“ (`tiu-audio-leveler-gui`)

**Starten ohne Terminal:**
- **macOS:** Im Archiv liegt `TIU Audio Leveler.app`. Ziehe es in den Ordner „Programme“ und starte es per Doppelklick, aus dem Launchpad oder dem Dock. Beim ersten Start blockiert macOS die App, weil sie nicht bei Apple notarisiert ist – einmal freigeben, siehe [macOS: App beim ersten Start freigeben](#macos-app-beim-ersten-start-freigeben). Selbst gebaut: `cargo build --release -p tiu-audio-leveler-gui` und danach `scripts/macos-app.sh`; das Bundle liegt dann in `target/release/TIU Audio Leveler.app`.
- **Windows:** `tiu-audio-leveler-gui.exe` per Doppelklick; es öffnet sich kein Konsolenfenster.
- **Linux:** `tiu-audio-leveler-gui` aus dem Dateimanager starten oder einen Starter (`.desktop`-Datei) anlegen.

Eine schlichte Oberfläche zum Testen: Dateien importieren, alle Einstellungen vornehmen, Ergebnisse exportieren. Sie nutzt dieselbe Verarbeitung wie die Kommandozeile. Bei gleichen Einstellungen entstehen dieselben Dateien.

**Sprache:** Die Oberfläche startet auf Englisch. Oben rechts schaltet `EN` / `DE` jederzeit zwischen Englisch und Deutsch um. Warnungen und Fehlermeldungen aus der Verarbeitung erscheinen derzeit immer auf Deutsch.

<p align="center">
  <img src="images/gui-settings-de.png" width="420" alt="Eingabe und Einstellungen">
  <img src="images/gui-result-de.png" width="420" alt="Ergebnis nach dem Export">
</p>
<p align="center">
  <img src="images/gui-preview-de.png" width="420" alt="Vorschau: Wellenform von Original (A) und bearbeiteter Fassung (B), Abspielen-Knopf, A/B-Umschalter und Mix-Regler">
</p>

Das Fenster ist von oben nach unten aufgebaut:

1. **Eingabe:** „Dateien hinzufügen…“ und „Ordner hinzufügen…“, oder Dateien und Ordner ins Fenster ziehen. „Unterordner einbeziehen“ entspricht `-r`. Die Liste zeigt die Namen, der volle Pfad erscheint beim Überfahren mit der Maus. Darunter steht, wie viele Audiodateien gefunden wurden. Unter **„Metadaten“** lassen sich Titel, Autor, Album, Genre, Datum, Kommentar und ein Cover setzen; leere Felder kommen aus der jeweiligen Eingabe, ausgefüllte gelten für alle Dateien. Bereits exportierte Dateien (`-leveled-` im Namen) werden beim Ordner-Import übergangen; einzeln hinzugefügt werden sie verarbeitet.
2. **Einstellungen:**
   - Preset wählen, ein eigenes Preset laden oder die aktuellen Werte als Preset speichern. Die gespeicherte Datei funktioniert auch mit `tiu-audio-leveler --preset`.
   - „Zurücksetzen“ stellt das gewählte bzw. geladene Preset wieder her.
   - Darunter das Einklappmenü **„Verarbeitungsstufen“** (anfangs zu) mit allen Einstellungen nach Stufe gruppiert. Es ist immer nur eine Gruppe offen; öffnest du eine andere, klappt die vorige zu. Jede Gruppe zeigt oben die wichtigen Regler, „Feineinstellungen“ den Rest. Fährst du mit der Maus über einen Regler, erscheint die Kurzbeschreibung aus Abschnitt 4.
3. **Vorschau:** Eine Datei vor dem Export anhören.
   - Datei wählen und **„Vorschau berechnen“** klicken. Die Datei wird mit den aktuellen Einstellungen genau wie beim Export verarbeitet, aber in eine temporäre Datei; neben das Original wird nichts geschrieben. Währenddessen erscheinen ein Fortschrittsbalken und „Abbrechen“.
   - Die Wellenform zeigt das Original (**A**, oben) und die bearbeitete Fassung (**B**, unten). Zoomen mit ⌘/Strg + Mausrad oder Pinch-Geste, verschieben durch seitliches Wischen oder Ziehen der Leiste darunter, „Ganze Datei“ zoomt wieder heraus. Unter der Maus stehen Zeit und Spitzenpegel beider Fassungen.
   - **„▶ Abspielen“** (oder die Leertaste) startet und stoppt. Ein Klick in die Wellenform springt an diese Stelle. **A / B** (oder die Tasten A und B) schalten an derselben Stelle zwischen Original und Bearbeitung um, mit kurzer Überblendung.
   - **„Original auf gleiche Lautheit bringen“** (standardmäßig an) hebt oder senkt das Original beim Abhören auf die Lautheit des Ergebnisses. So klingt B nicht nur deshalb besser, weil es lauter ist. Daneben stehen die Lautheit beider Fassungen und der True Peak des Ergebnisses.
   - **Mix-Regler** (0–100 %) mischt stufenlos zwischen Original (links) und Bearbeitet (rechts), wie ein Dry/Wet-Regler. Mit „Original auf gleiche Lautheit bringen“ ist das Original pegelkompensiert, so hörst du, wie viel von der Bearbeitung nötig ist. Der Export enthält genau diese Mischung (Original mit demselben Pegelausgleich, gemischt mit dem fertigen Ergebnis und, wenn an, noch einmal durch den True-Peak-Limiter geschickt). Eine Zeile „Mix (wie Export)“ zeigt Lautheit und True Peak genau dieser Mischung (gemessen, sobald du den Regler loslässt). Beim Abhören wird die Mischung nur bei Vollaussteuerung hart begrenzt, Spitzen über der Limiter-Obergrenze werden also erst im Export gezähmt; die A/B-Knöpfe und die Tasten A/B schalten wieder auf die reinen Fassungen um, der Export ist dann das normale Ergebnis.
   - Ändert man eine Einstellung oder wählt eine andere Datei, weist ein Hinweis darauf hin, dass die Vorschau veraltet ist. Neu gerechnet wird erst beim nächsten Klick auf den Knopf.
   - Im Album-Modus normalisiert die Vorschau die eine Datei für sich; der Export normalisiert alle gemeinsam.
4. **Exportieren / Abbrechen** am unteren Fensterrand, daneben die Anzahl paralleler Dateien und der Status (bereit, in Arbeit, fertig, abgebrochen) mit Fortschritt gesamt und je Datei. Abbrechen löscht Teildateien.
   - Jede Datei wird **neben dem Original** abgelegt: `aufnahme.wav` → `aufnahme-leveled-podcast-natural.wav` (bei einem geladenen Preset dessen Dateiname; die Endung folgt dem neben „Exportieren“ gewählten Ausgabeformat).
   - Gibt es Zieldateien schon, fragt ein Dialog: „Überschreiben“, „Vorhandene überspringen“ oder „Abbrechen“. Originale werden nie verändert.
5. **Ergebnis:** Tabelle wie in der Konsole, Hinweise, „JSON-Report speichern…“ und „Ordner öffnen“.

---

### Preset-Assistent

<p align="center">
  <img src="images/gui-wizard-de.png" width="420" alt="Preset-Assistent: Fragen zu Material, Ort, Pegel, bekannten Problemen und Klang">
</p>

Der Assistent stellt sieben Fragen (Material, Ort, Pegel, bekannte Probleme, Klang, Ziel, Ausgabe) und wählt daraus ein Basis-Preset plus einzelne Änderungen. Jede Änderung steht mit Begründung im Vorschlag; nichts passiert ohne „Übernehmen“.

- **App:** Schaltfläche „Assistent…“ neben dem Preset. Der Vorschlag aktualisiert sich bei jeder Antwort.
- **Kommandozeile:** `tiu-audio-leveler preset wizard` fragt am Terminal (Enter = Standard). Ohne Terminal oder mit `--no-ask` zählen nur die Argumente, z. B.

```bash
tiu-audio-leveler preset wizard --no-ask --material dialogue --place hall \
    --problems reverb,sibilance --target broadcast --save meins.toml
tiu-audio-leveler process aufnahmen/ -o fertig/ --preset meins.toml
```

Regeln: Musik bekommt nie Rauschreduktion, Leveler oder Kompressor; Hall und Zischlaute schalten Enthallung bzw. De-Esser ein; Hörbuch (ACX) misst RMS (−20 dBFS), begrenzt auf −3 dBTP und senkt Pausen auf −65 dBFS.

## 4. Regler: Empfehlungen und Wirkung

**Fix oder per Analyse?** Die Werte der Regler sind fest. Sie stehen im Preset, gelten für alle Dateien gleich und machen das Ergebnis reproduzierbar. Fast alle Regler beschreiben aber eine Absicht relativ zur jeweiligen Datei:
- Die Rauschreduktion arbeitet mit dem automatisch gefundenen Rauschprofil.
- Der Leveler gleicht auf den Sprachpegel der Datei an.
- Die Kompressor-Schwelle liegt 8 dB über diesem Sprachpegel.
- Die Pausen-Absenkung rechnet ihre Tiefe aus, damit die Pausen ihr Ziel erreichen.
- Die Knackser-Erkennung bewertet jeden Abschnitt einzeln.

Was tatsächlich angewendet wurde, steht im Report. Absolut gemeint sind nur Ziel-Lautheit, Spitzen-Grenze und Hochpass-Frequenz.

| Regler | Natürlich (`podcast-natural`, Default) | Kräftig (`podcast-punchy`) | Was sich ändert |
|---|---|---|---|
| `--target-lufs` | −16 | −16 | Gesamtlautheit. Plattformen normalisieren meist auf −14 bis −16. |
| `--ceiling-dbtp` | −1 | −1 | Obergrenze für Spitzen. Höher entlastet den Limiter, riskiert aber Verzerrungen nach MP3/AAC. |
| `--highpass` | 70 Hz | 80 Hz | Entfernt Rumpeln. Ab etwa 100 Hz verlieren tiefe Stimmen Wärme. |
| `--knock-reduction` | 15 dB | 20 dB | Knackser leiser. Gleichzeitige Sprache klingt dort kurz dünner. |
| `--reduction-db` | 12 dB | 15 dB | Weniger Rauschen. Ab etwa 15–18 dB drohen „blubbernde“ Artefakte. |
| `--leveler-strength` | 100 % | 130 % | Über 100 % gleicht er auch starke Abstandswechsel (1 m ↔ 5 cm) aus; leise Stellen landen etwas über den lauten. 100 % = gleich laut, 60 % natürlicher und lebendiger, aber Pegelunterschiede bleiben hörbar. |
| `--compression` | 40 % (1,5:1) | 60 % (2:1) | Laute Stellen dichter. Zu hoch klingt gepresst. |
| `--deesser` | aus | aus | Zischlaute dämpfen; 4–8 dB klingen natürlich, mehr lispelt schnell. Frequenz: `--set deesser.frequency_hz=7500` für höhere Stimmen. |
| `--pause-floor` | aus | −60 dBFS | Pausen fast still. Kann an Pausengrenzen „atmen“. |
| `--loudness-mode` | per-file | per-file | `album` nur für Folgen einer Produktion. |

`tiu-audio-leveler preset show <name>` gibt ein Preset mit diesen Kurzbeschreibungen als Kommentaren aus. `tiu-audio-leveler process --help` beschreibt jeden Regler.

---

## 5. Presets und Einstellungen

### Reihenfolge der Schichten

Spätere Schichten überschreiben frühere:

```
eingebautes Basis-Preset  ←  Preset-Datei  ←  --set  ←  eigene Flags (--target-lufs, --no-leveler …)
```

### Eigenes Preset

```bash
tiu-audio-leveler preset show podcast-natural > mein.toml
```

Die Datei enthält alle Einstellungen. Du kannst alles löschen, was du nicht ändern willst. Fehlende Werte kommen vom Basis-Preset (`base`, Default `podcast-natural`):

```toml
schema_version = 1
name = "funk"
base = "broadcast-r128"        # −23 LUFS als Grundlage

[denoise]
reduction_db = 15.0

[leveler]
strength = 0.4
```

```bash
tiu-audio-leveler process aufnahmen/ -o fertig/ --preset mein.toml
```

Unbekannte Schlüssel sind ein Fehler. Ein Tippfehler wie `strenght` bricht also mit einer Meldung ab, statt still ignoriert zu werden.

### `--set`

Mit `--set` lässt sich jede Einstellung einzeln überschreiben, ohne eine Datei anzulegen:

```bash
tiu-audio-leveler process a.wav -o fertig/ --set denoise.reduction_db=15 --set loudness.mode=album
```

### Alle Einstellungen

| Schlüssel | Default | Bereich | Bedeutung |
|---|---|---|---|
| `hum.enabled` | `true` | | Brummfilter an/aus |
| `hum.frequency` | `auto` | `auto`, `50`, `60` | `auto` filtert nur bei erkanntem Brummen |
| `hum.harmonics` | `detected` | `detected`, `all` | `detected` filtert die im Material gemessenen Harmonischen; `all` filtert bei erkanntem Brummen alle Vielfachen bis 1 kHz |
| `hum.bandwidth_hz` | 2 | 0,5–10 | Breite jeder Kerbe (Hz) |
| `highpass.enabled` | `true` | | Hochpass an/aus |
| `highpass.frequency_hz` | 70 | 20–200 | Grenzfrequenz (Hz) |
| `denoise.enabled` | `true` | | Rauschreduktion an/aus (ohne sie auch keine Knackser-Absenkung) |
| `denoise.engine` | `ai` | `spectral`, `ai` | Verfahren: spektral (schnell, mit Rauschprofil) oder KI (DeepFilterNet3) |
| `denoise.ai_reduction_db` | 60 | 6–100 | nur KI: stärkste Absenkung (100 = unbegrenzt) |
| `denoise.ai_mode` | smooth | auto, smooth, full, gain-only | nur KI: wie das Modell zwischen Verarbeitungsarten umschaltet |
| `denoise.gain_rule` | `wiener-dd` | `wiener-dd`, `subtract` | Gain-Regel; `wiener-dd` erzeugt weniger „Musical Noise“ |
| `denoise.reduction_db` | 12 | 0–40 | maximale Absenkung (dB) |
| `denoise.oversubtraction` | 1,3 | 0,5–4 | Überschätzung des Rauschens |
| `denoise.floor` | 0,05 | 0–1 | Spectral Floor (nur `subtract`) |
| `denoise.release_ms` | 40 | 0–1000 | Rückstellzeit des Gains |
| `denoise.freq_smooth_oct` | 0 | 0–1 | Glättung über die Frequenz (Oktaven) |
| `denoise.fft_size` | `auto` | `auto`, 512–8192 | FFT-Größe (`auto` ≈ 43 ms) |
| `denoise.stereo_link` | `false` | | gleicher Gain für beide Kanäle |
| `denoise.profile.min_duration_s` | 0,3 | 0,1–60 | Mindestmenge Pausenmaterial |
| `denoise.profile.target_duration_s` | 2 | ≥ min | Menge, ab der das Profil voll vertrauenswürdig ist |
| `denoise.profile.statistic` | `trimmed` | `mean`, `trimmed`, `median` | Mittelung über die Pausen |
| `denoise.profile.min_confidence` | 0,4 | 0–1 | darunter Minimum Statistics als Ersatz |
| `knock.enabled` | `true` | | Knackser/Griffgeräusche erkennen |
| `knock.max_speech_to_low_db` | −15 | −30 … −5 | Sprachband (300–3400 Hz) so weit unter den Tiefen (20–300 Hz) ⇒ Störgeräusch |
| `knock.reduction_db` | 15 | 0–40 | Absenkung der Tiefen in Knacksern; 0 = nur erkennen |
| `dereverb.enabled` | `false` | | Enthallung an/aus |
| `dereverb.mode` | `auto` | `auto`, `always` | `auto`: Hall wird erkannt, Stärke folgt dem Raum; `always`: durchgehend |
| `dereverb.preset` | `medium` | `mild`, `medium`, `strong` | Wirkung: schonend, mittel, stark (Hallfahnen fast weg, aber hörbarer Eingriff und niedrigerer Sprachpegel) |
| `dereverb.amount` | 1 | 0–1,3 | Stärke (1 = 100 %); über 1 wird überschossen: tiefere Absenkung, trockenerer Klang |
| `dereverb.t60_s` | 0 | 0 oder 0,1–3 | feste Nachhallzeit in Sekunden; 0 = aus der Aufnahme erkennen |
| `leveler.enabled` | `true` | | Leveler an/aus |
| `leveler.strength` | 1,0 (kräftig: 1,3) | 0–1,3 | 0 = keine Wirkung, 1 = volle Angleichung, darüber Überkorrektur |
| `leveler.max_boost_db` | 20 | 0–20 | größte Anhebung |
| `leveler.max_cut_db` | 10 | 0–20 | größte Absenkung |
| `leveler.pause_max_boost_db` | 0 | −10–10 | Obergrenze des Gains in langen Pausen |
| `leveler.slew_db_per_s` | 2 | 0,5–10 | größte Gain-Änderung innerhalb einer Phrase |
| `gate.enabled` | `false` | | Pausen-Absenkung an/aus |
| `gate.floor_dbfs` | −60 | −90 … −30 | Zielpegel der Pausen in der fertigen Datei |
| `gate.max_attenuation_db` | 30 | 0–60 | höchstens so viel zusätzliche Absenkung |
| `gate.min_pause_ms` | 400 | 100–2000 | kürzere Pausen bleiben unverändert |
| `gate.hold_ms` | 50 | 0–500 | Halten nach dem letzten Laut, bevor ausgeblendet wird |
| `gate.fade_out_ms` | 150 | 10–1000 | Ausblenden in die Pause; länger = sanfter, aber später leise |
| `gate.fade_in_ms` | 50 | 10–500 | Aufblenden vor dem nächsten Wort |
| `gate.pre_open_ms` | 50 | 0–200 | so viel früher vor Sprachbeginn wieder ganz offen |
| `compressor.enabled` | `true` | | Kompressor an/aus |
| `compressor.amount` | 0,4 | 0–1 | 0,4 = 1,5:1, 0,6 = 2:1, 1 = 6:1 |
| `compressor.threshold_above_ref_db` | 8 | 0–20 | Schwelle über dem Sprachpegel der Datei |
| `compressor.attack_ms` | 5 | 0,5–50 | Ansprechzeit |
| `compressor.release_ms` | 150 | 20–1000 | Rückstellzeit |
| `deesser.enabled` | `false` | | De-Esser an/aus |
| `deesser.frequency_hz` | 6500 | 4000–10000 | Mitte des Zischlaut-Bands (tiefer für Männer-, höher für Frauenstimmen) |
| `deesser.threshold_db` | −8 | −20–0 | Pegel des Bands relativ zum Gesamtpegel, ab dem abgesenkt wird |
| `deesser.max_reduction_db` | 6 | 0–12 | größte Absenkung im Band (dB) |
| `loudness.enabled` | `true` | | Normalisierung an/aus |
| `loudness.target_lufs` | −16 | −70 bis −5 | Ziel-Lautheit |
| `loudness.mode` | `per-file` | `per-file`, `album` | siehe Abschnitt 6 |
| `loudness.measure` | `integrated` | `integrated`, `dialog`, `rms` | was auf das Ziel gebracht wird, siehe Abschnitt 6 |
| `loudness.target_rms_dbfs` | −20 | −40 bis −5 | Ziel bei `rms` (dBFS) |
| `loudness.dual_mono` | `false` | | Mono-Dateien als Dual-Mono messen (−3 LU) |
| `limiter.enabled` | `true` | | Limiter an/aus |
| `limiter.ceiling_dbtp` | −1 | −20–0 | Obergrenze True Peak |
| `limiter.ceiling_auto` | `false` | | Obergrenze stattdessen nach Ausgabeformat wählen (−1, −1,5 oder −2 dBTP) |
| `limiter.lookahead_ms` | 5 | 0,5–50 | Vorausschau |
| `limiter.release_ms` | 100 | 1–2000 | Rückstellzeit |
| `limiter.oversampling` | 8 | 4, 8, 16 | Oversampling der Peak-Erkennung |
| `output.format` | `wav` | `wav`, `flac`, `mp3`, `m4a`, `opus` | Ausgabeformat |
| `output.bitrate_kbps` | 192 | 64–320 (feste Stufen) | nur MP3, AAC, Opus |
| `output.mono` | `false` | | auf Mono mischen |
| `output.bit_depth` | `same` | `same`, `16`, `24`, `32f` | Bittiefe |
| `output.dither` | `auto` | `auto`, `on`, `off` | TPDF-Dither (`auto`: nur bei 16 bit) |

---

## 5a. KI-Rauschminderung

`--ai` (der Standard; oder `denoise.engine = "ai"`) ersetzt die spektrale Rauschreduktion durch das neuronale Netz DeepFilterNet3 (MIT/Apache-2.0, fest eingebaut, arbeitet offline).

- **Gut bei:** kurzen Störgeräuschen wie Tastatur, Klicks oder Maus und bei Rauschen, das sich ändert. In den Versuchen zu 0.5 mit künstlichem Störschall brachte es bei Tastaturklicks bis zu etwa 11 dB (SI-SDR) mehr als das spektrale Verfahren, bei gleichmäßigem Rauschen nur etwa 1 dB.
- **Nicht gut bei:** fremden Stimmen (das Netz hält Sprache für Nutzsignal), Musik und sehr starkem Rauschen (Stimmen können „unter Wasser“ klingen).
- **Tempo:** etwa 10-fache Echtzeit je Kern. Eine Stunde Material braucht etwa sechs Minuten. Der Fortschritt heißt „KI-Entrauschen“.
- **Ablauf:** Das Audio wird auf 48 kHz gewandelt (nur das kann das Netz), gereinigt, zurückgewandelt und mit der ursprünglichen Rate und exakt gleicher Länge an die übrigen Stufen gegeben. Dafür wird temporärer Plattenplatz von etwa 4 Byte je Sample gebraucht (eine Stunde Stereo bei 48 kHz: etwa 1,4 GB). Mit `--ai` entfallen die spektrale Rauschreduktion und ihr Rauschprofil; Brummfilter und Hochpass laufen danach. Das Brummen wird im Original gesucht, vor der KI, weil die KI es nur teilweise senkt (etwa 15 dB) und es danach nicht mehr sicher gefunden würde.
- **Stärke:** `--ai-reduction-db 15` (Standard 60) begrenzt die Absenkung und lässt etwas Raumklang stehen.
- **Abgehackt:** Das Modell schaltet je Frame zwischen Nullmaske (nur Rauschen), voller Verarbeitung, Gain-Stufe allein und „sauber, nichts tun“. Standard ist `smooth` (verhindert das Durchlassen); `auto` ist das Verhalten des Modells, `full` schaltet gar nicht um (mehr Restrauschen in Pausen), `gain-only` ist am sanftesten. In der App: „Rauschreduktion“ → „KI“ → „KI: Umschaltverhalten“.
- **Reproduzierbarkeit:** Auf einem Rechner ist das Ergebnis jedes Mal gleich; zwischen verschiedenen Prozessoren oder Betriebssystemen können die letzten Bits abweichen.
- Der JSON-Report enthält einen Block `ai_denoise` (Modell, Stärke, Umrechnung, Zeit).

## 6. Lautheit: pro Datei oder als Album

**Pro Datei** (Default): Jede Datei trifft das Ziel für sich.

**Album** (`--loudness-mode album`): Alle Dateien eines Aufrufs bekommen **denselben** Gain. Ihre gemeinsame Lautheit trifft das Ziel. Unterschiede zwischen den Dateien bleiben erhalten, etwa ein leiseres Intro gegenüber dem Hauptteil. Dafür werden zuerst alle Dateien analysiert und erst danach gerendert. Vor der Tabelle steht eine Album-Zeile mit Gain und Album-Lautheit.

Dateien mit Fehlern und übersprungene Dateien (`--skip-existing`) zählen nicht zur Album-Lautheit.

### Was gemessen wird (`--measure`)

- **`integrated`** (Default): die Gesamtlautheit der Datei (EBU R128). Unverändert gegenüber früheren Versionen.
- **`dialog`**: die Lautheit **nur der Sprachabschnitte**. Musik, Geräusche und Pausen zählen nicht; die Sprache trifft das Ziel auch dann, wenn ein lautes Jingle in der Datei liegt. Die Sprachabschnitte stammen aus der Spracherkennung des Programms und werden hintereinander gemessen. Wird keine Sprache gefunden, gilt die Gesamtlautheit, und ein Hinweis sagt das.
- **`rms`**: der ungewichtete Effektivwert der ganzen Datei in dBFS, wie ihn ACX/Audible verlangt (−23 bis −18 dBFS, Spitzen unter −3 dB). Ziel: `--target-rms` (Default −20). Für ACX zusätzlich `--ceiling-dbtp -3` setzen.

Bei `dialog` und `rms` zeigt der Report-Block `normalization` den Messwert vor und nach der Bearbeitung und das Ziel (LUFS bzw. dBFS). Die Messwerte `loudness_in` / `loudness_out` bleiben die Gesamtlautheit.

### Dual-Mono

Eine Mono-Datei zählt bei der Messung nach EBU R128 wie ein einzelner Lautsprecher; über zwei Lautsprecher abgespielt ist sie 3 LU lauter als gemessen. Mit `--dual-mono` gilt das Ziel für diese Stereo-Wiedergabe: Mono-Dateien werden um 3,01 LU niedriger gemessen. Stereo-Dateien bleiben unberührt. (Das Preset `podcast-mono` mit −19 LUFS erreicht dasselbe über einen festen Wert.)

### Automatische Obergrenze

`--ceiling-auto` wählt die True-Peak-Obergrenze nach Ausgabeformat: WAV und FLAC −1 dBTP; MP3, AAC und Opus −1,5 dBTP ab 128 kbit/s, darunter −2 dBTP, weil Encoder bei niedrigen Bitraten stärker überschwingen. Ein fest gesetztes `--ceiling-dbtp` ersetzt sie.

**Korrektur bei starkem Limiting:** Greift der Limiter ein, liegt die Lautheit etwas unter dem Ziel. TIU Audio Leveler schätzt diesen Verlust schon beim Messen und gleicht ihn im Gain aus. Weicht die fertige Datei trotzdem um mehr als 0,3 LU ab, rendert tiu-audio-leveler sie mit angepasstem Gain neu, im Album-Modus alle Dateien. Das passiert höchstens zweimal. Größere Korrekturen (ab 0,5 dB) nennt die Tabelle unter „Hinweise“.

---

## 7. JSON-Report

`--report-json report.json` bei `process` bzw. `--json report.json` bei `analyze` schreibt alle Messwerte maschinenlesbar. Das Format ist in `report.schema.json` beschrieben (JSON Schema 2020-12).

- Die Dateien stehen in Eingabereihenfolge, unabhängig davon, welche zuerst fertig wurde.
- `settings` enthält die vollständigen effektiven Einstellungen. `settings_hash` ist eine Prüfsumme darüber: Zwei Reports mit gleicher Prüfsumme wurden gleich verarbeitet.
- `summary` zählt die Ergebnisse (ok, übersprungen, Fehler, abgebrochen).
- `album` erscheint nur im Album-Modus.
- Jede Datei hat einen `status`: `ok` mit `report`, `skipped`, `error` mit `message` oder `cancelled`. Werte, die nicht ermittelt wurden, sind `null`.

---

## 8. Sicherheit, Abbruch, Exit-Codes

- Eingabedateien werden nie überschrieben, auch nicht mit `--overwrite`.
- Ausgaben entstehen zuerst als `<name>.partial` und werden erst nach Erfolg umbenannt. Es bleiben also keine halben Dateien zurück.
- **Ctrl+C** beendet die laufenden Dateien sauber und löscht Teildateien. Ein zweites Ctrl+C beendet sofort.
- Eine defekte Eingabedatei bricht den Stapel nicht ab. Sie erscheint als FEHLER in der Tabelle und im Report.

| Exit-Code | Bedeutung |
|---|---|
| 0 | alles in Ordnung |
| 1 | mindestens eine Datei fehlgeschlagen (die anderen sind fertig) |
| 2 | Bedienfehler (falsche Option, unbekanntes Preset, Ziel existiert …) |
| 130 | mit Ctrl+C abgebrochen |

Gleiche Eingabe, gleiche Einstellungen und gleiches Binary ergeben byte-identische Ausgaben. Zwischen verschiedenen CPU-Architekturen, etwa Apple Silicon und Intel, weichen einzelne Samples um wenige LSB ab (Differenz unter −120 dBFS).

---

## 9. Formate und Grenzen

- **Eingabe:** WAV und RF64 (PCM 16/24/32 bit int, 32 bit float), MP3, M4A/M4B (AAC, ALAC), AAC, FLAC, OGG Vorbis, AIFF und Opus; Mono und Stereo, übliche Abtastraten. Videodateien werden noch nicht unterstützt.
- **Ausgabe:** WAV (16/24 bit oder 32 bit float, ab 4 GiB RF64), FLAC (16/24 bit), MP3 und Opus sind eingebaut. AAC (M4A) braucht ein installiertes `ffmpeg`: Es wird neben dem Programm, im Suchpfad und an den üblichen Orten gesucht (macOS: Homebrew, MacPorts). Unter Windows legst du `ffmpeg.exe` neben die Programmdatei oder in den `PATH`. Fehlt es, ist AAC in der App ausgegraut. Opus rechnet andere Abtastraten auf 48 kHz um.
- **Dekodieren:** Andere Eingaben als WAV werden zuerst in eine temporäre WAV-Datei dekodiert. Dafür braucht der Temp-Ordner des Systems Platz (bis etwa 1,4 GB je Stunde Stereo). Danach wird sie gelöscht.
- **Verlustbehaftete Ausgabe:** MP3, AAC und Opus können den True Peak leicht anheben. Die berichteten Werte gelten für das Signal vor dem Kodieren. Mehr Reserve gibt `--ceiling-dbtp -1.5` oder `-2`.
- **Metadaten:** Titel, Autor, Album, Genre, Datum, Kommentar, Titelnummern und Cover werden übernommen. In WAV-Dateien über 4 GiB nicht möglich. Bei **WAV rein, WAV raus** bleiben auch die Broadcast-Chunks erhalten (nächster Absatz). Andere Ausgabeformate tragen sie nicht.
- **Broadcast-WAV (BWF), iXML und Marker:** `bext` (Beschreibung, Urheber, Zeitreferenz, Coding History), `iXML` und Cue-Marker mit ihren Namen (`cue ` und `LIST/adtl`) werden unverändert in eine WAV-Ausgabe übernommen. Länge und Zeitlage ändern sich nicht, Zeitreferenz und Marker-Positionen bleiben deshalb gültig. Die Lautheitsfelder von `bext` (ab Version 2) beschreiben das Signal und werden mit den gemessenen Werten der Ausgabe überschrieben; ein `bext`-Chunk der Version 0 oder 1 bleibt, wie er ist. Ändert sich die Kanalzahl (`--mono` bei einer Stereodatei), passt die Spurliste in `iXML` nicht mehr und wird mit einem Hinweis weggelassen. `--no-metadata` lässt diese Chunks ebenfalls weg. Der Report-Block `broadcast` listet, was erhalten blieb.
- **Lange Dateien:** Der Speicherbedarf ist nahezu konstant, eine 3-Stunden-Stereodatei braucht etwa 100 MB. Im Album-Modus bleiben bis zum Rendern je Datei rund 10 MB pro Stunde Audio im Speicher.
- **Geschwindigkeit:** Auf einem aktuellen Rechner etwa 55× Echtzeit pro Datei mit allen Stufen (gemessen an einer 1-Stunden-Stereodatei). Sehr kurze Dateien mit nachträglicher Lautheitskorrektur sind langsamer. Mehrere Dateien laufen parallel.
- **Nicht reparierbar:** Bereits übersteuerte (geclippte) Eingaben. Sie werden erkannt und gemeldet.
- **Bekannte Eigenheiten:**
  - Musik und Jingles werden mitgelevelt.
  - Ein schwankender Mikrofonabstand innerhalb einer Phrase wird nur langsam ausgeglichen. Das ist ein bewusster Kompromiss gegen „Pumpen“.

### Bild-Ton-Synchronität

Die Ausgabe ist so lang wie die Eingabe und zeitlich nicht verschoben; die
Verarbeitung fügt keine Latenz hinzu. MP3, M4A und Opus enthalten die Angaben,
mit denen Player den Vorlauf des Encoders entfernen. Programme, die diese
Angaben ignorieren, spielen solche Dateien einige Millisekunden versetzt: Für
den Videoschnitt ist **WAV** das sichere Format.

Auch beim Einlesen werden Vorlauf-Angaben ausgewertet (MP3 mit LAME-Kopf,
M4A mit Schnittliste oder `iTunSMPB`). Setzt die Tonspur in einer MP4/M4A-Datei
laut Schnittliste später ein, beginnt die Ausgabe mit entsprechend viel Stille.

Zwei Quellen nennen ihren Vorlauf nicht: AAC ohne Container (`.aac`) und MP3
ohne LAME-Kopf. Sie können um etwa 20–45 ms verspätet sein; das Programm gibt
dann einen Hinweis aus. Zeitcodes aus Broadcast-WAV-Dateien (`bext`) bleiben bei WAV-Ausgabe gültig (siehe oben); andere Ausgabeformate tragen sie nicht.

Nach jedem Export in MP3, M4A, Opus oder FLAC dekodiert das Programm die fertige
Datei und vergleicht sie an drei lauten Stellen mit dem Render. Weicht sie um
1 Sample oder mehr ab (bei geänderter Samplerate ab 0,5 ms) oder ist die Länge
um mehr als 2 Samples falsch, erscheint ein Hinweis mit dem gemessenen Versatz
(positiv = Ton später). Das Ergebnis steht immer im Ergebnis-Block („Hinweise“ in der Kommandozeile, eigene Zeile in der App) und im JSON-Report (`sync_check`), auch wenn alles stimmt; bei einer Abweichung kommt zusätzlich die Warnung.

---

## 10. Häufige Fragen

**Die Konfidenz ist niedrig oder „MS“ steht in der Tabelle.**
In der Aufnahme gibt es kaum ruhige Pausen. Hilfreich ist eine kurze Raumton-Aufnahme: Lerne daraus ein Profil mit `profile learn` und verwende es mit `--noise-profile`.

**Knackser oder Griffgeräusche sind noch zu hören.**
Erhöhe `--knock-reduction` (z. B. 25). Wird ein Knackser nicht erkannt, weil er auch viel Energie im Sprachband hat, hilft ein höherer Wert für `--set knock.max_speech_to_low_db=-12`. Dann steigt aber das Risiko, dass sehr tiefe Sprachlaute mit abgesenkt werden.

**Die Pausen sollen leiser sein.**
Nutze `--pause-floor -60` oder das Preset `podcast-punchy`. Hört man das Rauschen an den Pausengrenzen kommen und gehen, wähle ein höheres Ziel (z. B. −55) oder senke die Rauschreduktion zusätzlich mit `--reduction-db 15`.

**Die Rauschreduktion klingt blubbernd oder metallisch.**
Senke `--reduction-db` (z. B. auf 8). Höre mit `--export-delta`, was entfernt wird. In der Delta-Datei sollte keine Sprache zu hören sein.

**Der Leveler hebt zu viel bzw. zu wenig an.**
Ändere `--leveler-strength` (0–130) oder begrenze mit `--set leveler.max_boost_db=6`. Die Anhebung ist bei `leveler.max_boost_db` (Default 20 dB) gedeckelt.

Kurze, rauschartige Geräusche zwischen Phrasen (Atmen, Rascheln, Umgreifen des Mikrofons) hebt der Leveler nicht an, auch wenn die Spracherkennung sie als Sprache einstuft.

**Die Ausgabe ist leiser als das Ziel.**
Steht unter „Hinweise“, dass das Ziel verfehlt wurde, greift der Limiter sehr stark ein. Das betrifft vor allem schon stark komprimiertes Material oder große Anhebungen. Hilfreich ist ein leiseres Ziel oder ein höheres Ceiling, z. B. `--ceiling-dbtp -0.5`.
