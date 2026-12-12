# TIU Audio Leveler / tiu-audio-leveler – User guide

**English** · [Deutsch](ANLEITUNG.md)

TIU Audio Leveler (desktop app) and `tiu-audio-leveler` (command line) process speech recordings in batches, offline and without any further installation:

```
Hum removal → high-pass → noise reduction + handling-noise reduction → dereverb → leveler (+ pause gate)
          → compressor → de-esser → loudness normalization → true-peak limiter → output
```

- **Hum removal:** Detects mains hum (50 or 60 Hz and harmonics) and removes it with narrow notch filters. Without detected hum nothing is changed.
- **High-pass:** Removes rumble and footstep noise below about 70 Hz.
- **Noise reduction:** The noise profile is taken automatically from the quietest pauses of each file and subtracted spectrally.
- **AI noise reduction (default, `--spectral` switches to the spectral one):** DeepFilterNet3 runs in place of the spectral reduction and also removes short noises (keyboard, clicks) and changing noise. About 10× real time per core, speech only, and the result can differ in the last bits between processors. See "AI noise reduction" below.
- **Handling-noise reduction:** Detects handling noise and knocks (low-frequency disturbances without speech content) and reduces the lows there. The leveler does not boost them.
- **Dereverb** (optional, off by default): Suppresses the late reverberation of the room (reverb tails after words). In `auto` mode the analysis detects the reverb time from the speech decays and adapts the strength over time: dry passages stay untouched, reverberant ones are processed, room changes are followed. The strength can overshoot 100 % (up to 130 %). It works best on reverb tails in pauses and at word ends; reverb during speech can hardly be separated with a single microphone. With higher strength the speech level drops by a few dB (the leveler evens that out) and speech sounds drier.
- **Leveler:** Evens out speakers and phrases of different loudness. Gain changes happen in the pauses, and pauses are not raised.
- **Pause gate** (optional, off by default): Lowers speech pauses to a target level.
- **Compressor:** Gently catches short loud passages (laughter, exclamations) before the limiter has to clamp hard.
- **De-esser** (optional, off by default): Tames harsh sibilants (S, Sh, Z) in a narrow band. It acts only when the band is much louder than the rest of the signal, so voices and vowels stay untouched.
- **Normalization:** Brings the integrated loudness (ITU-R BS.1770-4 / EBU R128) to the target, per file or as an album. Optionally the loudness of the speech only (dialog) or the RMS level (ACX/Audible) is used, and mono files can be measured as dual mono (section 6).
- **True-peak limiter:** Keeps to the ceiling with 8× oversampling (default −1 dBTP).

Input files are never modified.

> **Language:** The desktop app can be switched between English and German. The command-line tool's messages, tables and preset comments are in German. This guide explains the German column names where needed.

---

## 1. Installation

Download the archive for your system from the releases page and unpack it:

| Your computer | Archive |
|---|---|
| Mac (any model, Apple Silicon or Intel) | `tiu-audio-leveler-<version>-macos.tar.gz` |
| Windows 10/11 (64 bit) | `tiu-audio-leveler-<version>-windows-x64.zip` |
| Linux desktop (Ubuntu, Fedora, Debian …) | `tiu-audio-leveler-<version>-linux-x64.tar.gz` |
| Linux server / Docker, command line only | `tiu-audio-leveler-<version>-linux-x64-cli-only.tar.gz` |

Up to version 0.2.0 the program was called Leveled Audio; the downloads of those versions are named `leveled-audio-…`.

The programs need no extra installation. Windows does not need the VC++ redistributable, and the command-line-only Linux archive is statically linked and runs on any distribution. Checksums are in `SHA256SUMS.txt`:

```bash
shasum -a 256 -c SHA256SUMS.txt --ignore-missing      # macOS
sha256sum -c SHA256SUMS.txt --ignore-missing          # Linux
```

Put `tiu-audio-leveler` (or `tiu-audio-leveler.exe`) in a folder on your `PATH`, e.g. `/usr/local/bin` or `~/bin`.

**Desktop app:** The archive also contains `tiu-audio-leveler-gui` (Windows: `tiu-audio-leveler-gui.exe`), and on macOS `TIU Audio Leveler.app`. On Linux it is in `…-linux-x64` and needs the graphics and GTK libraries of a normal desktop (X11 or Wayland, GTK 3), which every desktop distribution ships. See section 3a.

---

### macOS: allow the app on first start

TIU Audio Leveler is free and built automatically on GitHub from the public source code. The programs carry no paid Apple Developer ID signature and are not notarized by Apple. That is why macOS blocks them the first time with a message like *“Apple could not verify ‘TIU Audio Leveler’ is free of malware”* and puts a quarantine flag on everything downloaded from the internet. You only need to allow it once; after that the app starts normally. You can check the download against `SHA256SUMS.txt` first.

**Way 1 – System Settings (no Terminal):**

1. Move `TIU Audio Leveler.app` to Applications and double-click it. Close the warning with **Done** (not *Move to Trash*).
2. Open **System Settings → Privacy & Security** and scroll down to **Security**.
3. Next to *“TIU Audio Leveler” was blocked …* click **Open Anyway**, and confirm with your password or Touch ID.
4. In the next dialog click **Open Anyway** again. From now on the app starts with a double-click.

On macOS 14 Sonoma and earlier it is quicker: Control-click (right-click) the app → **Open** → **Open**.

**Way 2 – Terminal:** remove the quarantine flag.

```bash
# App in the Applications folder
xattr -dr com.apple.quarantine "/Applications/TIU Audio Leveler.app"
# Command-line tool, in the unpacked folder
xattr -d com.apple.quarantine ./tiu-audio-leveler
```

Tip: type `xattr -dr com.apple.quarantine ` (with a space at the end) and drag the app from the Finder into the Terminal window – the path is inserted for you. `xattr -l "/Applications/TIU Audio Leveler.app"` shows whether the flag is gone.

## 2. Quick start

```bash
# Process a folder recursively: −16 LUFS, −1 dBTP, noise reduction and leveler on
tiu-audio-leveler process recordings/ -r -o done/

# Measure only, write nothing
tiu-audio-leveler analyze recordings/ -r
```

After processing, a table lists all files. Example (column names are German):

```
Datei     LUFS  dBTP │   dBFS Konf    NR  Kn │ Leveler │   LUFS  dBTP  LRA │  Gain  Kmp  Lim  Status
          ─ Eingang ── │ ───── Rauschen ────── │         │ ──── Ausgang ──── │
004.wav  -25.4  -0.7 │  -54.2 0.83 -11.3  21 │   -3…+7 │  -16.3  -1.1  3.3 │ +10.6  0.4  3.6  ok
```

| Column | Meaning |
|---|---|
| Datei | file |
| Eingang LUFS / dBTP | integrated loudness and true peak of the input |
| Rauschen dBFS | level of the noise profile |
| Konf | confidence of the profile, 0–1. **MS** means no quiet pauses were found and minimum statistics is used instead. **imp** means the profile was imported. |
| NR | average reduction in the pauses (dB) |
| Kn | number of detected knocks or handling noises |
| Leveler | gain range of the leveler in speech (dB) |
| Ausgang | loudness, true peak and loudness range of the output |
| Gain | normalization gain (dB) |
| Kmp / Lim | largest gain reduction by the compressor or limiter (dB) |

Below the table are notes ("Hinweise"), e.g. about clipped inputs, the pause gate or a loudness correction.

---

## 3. Commands

| Command | Purpose |
|---|---|
| `tiu-audio-leveler process <INPUTS>… -o <FOLDER>` | process files |
| `tiu-audio-leveler analyze <INPUTS>…` | measure only: loudness, true peak, LRA, noise level, profile confidence, leveler preview |
| `tiu-audio-leveler profile learn <WAV> -o <profile.json>` | learn a noise profile from a recording, e.g. room tone |
| `tiu-audio-leveler preset list` | list built-in presets |
| `tiu-audio-leveler preset show <name or file.toml>` | print a preset in full as TOML |

Inputs can be individual audio files and folders (formats: section 9). With `-r`, subfolders are included and the folder structure is kept in the output. All commands accept `-q` (no output except errors) and `--help`.

### Important options for `process`

| Option | Effect |
|---|---|
| `--preset <name or file.toml>` | `podcast-natural` (default, natural, −16 LUFS), `podcast-punchy` (punchy: near-silent pauses, denser, leveler 130 %), `podcast-mono` (−19), `broadcast-r128` (−23), `ai-denoise-only` (AI noise reduction only, no leveling), `room-dereverb` (default plus dereverb), `video-outdoor` (phone/outdoors: high-pass 90 Hz, leveler 130 %, de-esser), `music-live` (music: no noise reduction, no leveler/compressor, just −16 LUFS and limiter) or your own file. The former German names (`podcast-stereo`, `podcast-kraeftig`, `ebu-r128`, `ki-rauschminderung`, `raum-enthallt`, `konzert-musik`) still work |
| `--target-lufs <LUFS>` | target loudness, e.g. `--target-lufs -18` |
| `--ceiling-dbtp <dBTP>` | true-peak ceiling, e.g. `--ceiling-dbtp -2` |
| `--ceiling-auto` | choose the ceiling by output format (lossless −1, MP3/AAC/Opus from 128 kbit/s −1.5, below −2 dBTP) |
| `--measure integrated\|dialog\|rms` | what is brought to the target, see section 6 |
| `--target-rms <dBFS>` | target for `--measure rms` (default −20) |
| `--dual-mono` | measure mono files as if played from two speakers (−3 LU), see section 6 |
| `--loudness-mode per-file\|album` | loudness per file (default) or one shared gain, see section 6 |
| `--bit-depth same\|16\|24\|32f` | output bit depth (default `same`; 32-bit int inputs become 24 bit) |
| `--format wav\|flac\|mp3\|m4a\|opus` | output format (default `wav`; only `m4a` needs `ffmpeg`) |
| `--bitrate <kbit/s>` | bitrate for MP3, AAC and Opus: 64, 96, 128, 160, 192 (default), 256, 320 |
| `--mono` | mix stereo down to mono before processing |
| `--meta FIELD=VALUE` | set metadata, can be repeated: `title`, `artist`, `album`, `album-artist`, `genre`, `date`, `comment`, `track`, `track-total`, `disc`, `composer`, `copyright`, `publisher`, `language` |
| `--cover <image>` | embed a JPEG or PNG cover |
| `--no-metadata` | don't copy metadata from the input |
| `--hum auto\|50\|60`, `--no-hum` | hum removal: only when detected (default), always at 50/60 Hz, or off |
| `--reduction-db <dB>` | maximum noise reduction (default 12) |
| `--ai` | AI noise reduction (DeepFilterNet3); this is the default |
| `--spectral` | spectral noise reduction instead of the AI (faster) |
| `--ai-reduction-db <dB>` | strongest AI reduction, 6–100 (default 60; 100 = unlimited); lower sounds more natural |
| `--ai-mode <mode>` | how the AI switches: `smooth` (default, never “do nothing”), `auto` (model decides), `full` (always full processing, also in pauses), `gain-only` (always gain stage only); helps against choppiness |
| `--dereverb auto\|always\|off` | dereverb (default off): `auto` detects the reverb and adapts the strength over time, `always` applies throughout |
| `--dereverb-preset mild\|medium\|strong` | effect of the dereverb (default `medium`) |
| `--dereverb-strength <0–130>` | dereverb strength in percent (default 100, overshoots above 100); turns dereverb on in `auto` mode |
| `--leveler-strength <0–130>` | leveler strength in percent (default 100; the `podcast-punchy` preset uses 130; above 100 overcorrects) |
| `--highpass <Hz>` | high-pass frequency (default 70) |
| `--knock-reduction <dB>` | reduction of the lows in knocks (default 15; 0 = detect only) |
| `--compression <0–100>` | compressor in percent (default 40) |
| `--pause-floor <dBFS>` | turn on the pause gate with this target pause level, e.g. `-60` |
| `--deesser <dB>`, `--no-deesser` | de-esser on with this maximum reduction (0–12 dB, e.g. 6), or off (default) |
| `--no-denoise`, `--no-leveler`, `--no-normalize`, `--no-limiter`, `--no-highpass`, `--no-knock`, `--no-compression`, `--no-pause-floor`, `--no-deesser` | turn off individual stages |
| `--set <KEY=VALUE>` | override any setting, can be repeated, see section 5 |
| `--naming "<pattern>"` | output file name; placeholders `{stem}`, `{ext}`, `{preset}`, `{lufs}` |
| `--overwrite` / `--skip-existing` | replace or skip existing output files (with neither: abort) |
| `-j <N>` | number of files processed in parallel (default: number of cores, at most 4) |
| `--report-json <file>` | report as JSON, see section 7 |
| `--noise-profile <profile.json>` | use this noise profile for all files |
| `--save-profiles <folder>` | save automatically determined profiles as `<name>.noise.json` |
| `--export-delta` | also write the removed signal as `<name>.delta.wav` (for listening) |

Examples:

```bash
# EBU R128, 24 bit, with JSON report
tiu-audio-leveler process interview.wav -o done/ --preset broadcast-r128 --bit-depth 24 --report-json report.json

# Stronger noise reduction, and check what was removed
tiu-audio-leveler process interview.wav -o done/ --reduction-db 18 --export-delta

# One profile from room tone for all files
tiu-audio-leveler profile learn roomtone.wav -o studio.json
tiu-audio-leveler process recordings/ -o done/ --noise-profile studio.json

# File names with target loudness: interview_-16.wav
tiu-audio-leveler process interview.wav -o done/ --naming "{stem}_{lufs}"
```

---

## 3a. Desktop app „TIU Audio Leveler“ (`tiu-audio-leveler-gui`)

**Starting without a terminal:**
- **macOS:** The archive contains `TIU Audio Leveler.app`. Drag it into the Applications folder and start it by double-clicking, from Launchpad or from the Dock. The first time, macOS blocks the app because it is not notarized by Apple – allow it once, see [macOS: allow the app on first start](#macos-allow-the-app-on-first-start). To build it yourself, run `cargo build --release -p tiu-audio-leveler-gui` and then `scripts/macos-app.sh`. The bundle is then at `target/release/TIU Audio Leveler.app`.
- **Windows:** Double-click `tiu-audio-leveler-gui.exe`; no console window opens.
- **Linux:** Start `tiu-audio-leveler-gui` from the file manager or create a launcher (`.desktop` file).

A simple interface for testing: import files, adjust all settings, export results. It uses the same processing as the command line, so the same settings produce the same files.

**Language:** The app starts in English. Use `EN` / `DE` at the top right to switch between English and German at any time. Warnings and error messages from processing are currently always in German.

<p align="center">
  <img src="images/gui-settings-en.png" width="420" alt="Input and settings">
  <img src="images/gui-result-en.png" width="420" alt="Result after export">
</p>
<p align="center">
  <img src="images/gui-preview-en.png" width="420" alt="Preview: waveform of the original (A) and the processed version (B), Play button, A/B switch and mix slider">
</p>

The window is laid out from top to bottom:

1. **Input:** "Add files…" and "Add folder…", or drag files and folders into the window. "Include subfolders" is the same as `-r`.
   - The list shows the file names; hover over one to see the full path.
   - Below it you see how many audio files were found.
   - Under **"Metadata"** you can set title, artist, album, genre, date, comment and a cover. Empty fields are taken from each input file; filled ones apply to all files.
   - Already exported files (`-leveled-` in the name) are skipped when importing a folder. If you add one individually, it is processed.
2. **Settings:**
   - Choose a preset, load your own preset, or save the current values as a preset. The saved file also works with `tiu-audio-leveler --preset`.
   - "Reset" restores the selected or loaded preset.
   - Below that is the collapsible menu **"Processing stages"** (closed at start) with all settings, grouped by stage. Only one group is open at a time; opening another closes the previous one. Each group shows the important controls at the top and the rest under "Fine tuning". Hover over a control to see the short description from section 4.
3. **Preview:** Listen to one file before exporting.
   - Choose a file and click **"Calculate preview"**. The file is processed with the current settings, exactly like the export, but into a temporary file; nothing is written next to the original. A progress bar and "Cancel" appear while it runs.
   - The waveform shows the original (**A**, top) and the processed version (**B**, bottom). Zoom with ⌘/Ctrl + mouse wheel or a pinch gesture, move sideways by swiping or dragging the bar below, "Whole file" zooms out again. Hover over the waveform to see the time and the peak level of both versions.
   - **"▶ Play"** (or the space bar) starts and stops playback. Click into the waveform to jump. **A / B** (or the keys A and B) switch between original and processed version at the same position, with a short crossfade.
   - **"Match the original's loudness"** (on by default) raises or lowers the original while listening, so the processed version does not sound better just because it is louder. Next to it: loudness of both versions and the true peak of the result.
   - **Mix slider** (0–100 %) blends smoothly between the original (left) and the processed version (right), like a dry/wet control. With "Match the original's loudness" the original is level-compensated, so you hear how much of the processing you need. The export contains exactly this mix (the original with the same level compensation, blended with the finished result and sent through the true-peak limiter again if it is on). A line "Mix (as exported)" shows the loudness and true peak of exactly that mix (measured after you let go of the slider). While listening, the mix is only hard-limited at full scale, so peaks above the limiter ceiling are tamed only in the export; the A/B buttons and keys A/B switch back to the pure versions, and the export is then the normal result.
   - If you change a setting or choose another file, a note says that the preview is out of date. It is recalculated only when you click the button again.
   - In album mode the preview normalizes the one file on its own; the export normalizes all files together.
4. **Export / Cancel** at the bottom of the window, next to the number of parallel files and the status (ready, working, done, cancelled), with overall and per-file progress. Cancelling deletes partial files.
   - Each file is saved **next to its original**: `recording.wav` → `recording-leveled-podcast-natural.wav` (with a loaded preset, its file name is used; the extension follows the output format chosen next to Export).
   - If output files already exist, a dialog asks: "Overwrite", "Skip existing" or "Cancel". Originals are never modified.
5. **Result:** A table like the one on the console (section 2, column names translated), notes, "Save JSON report…" and "Open folder".

---

### Preset wizard

<p align="center">
  <img src="images/gui-wizard-en.png" width="420" alt="Preset wizard: questions about material, place, level, known problems and sound">
</p>

The wizard asks seven questions (material, place, level, known problems, sound, target, output) and picks a base preset plus a few changes. Every change is listed with its reason; nothing happens until you press “Apply”.

- **App:** “Wizard…” button next to the preset. The suggestion updates with every answer.
- **Command line:** `tiu-audio-leveler preset wizard` asks at a terminal (Enter = default). Without a terminal, or with `--no-ask`, only the arguments count, e.g.

```bash
tiu-audio-leveler preset wizard --no-ask --material dialogue --place hall \
    --problems reverb,sibilance --target broadcast --save mine.toml
tiu-audio-leveler process recordings/ -o done/ --preset mine.toml
```

Rules: music never gets noise reduction, leveler or compressor; reverb and sibilance switch dereverb and de-esser on; audiobook (ACX) measures RMS (−20 dBFS), limits to −3 dBTP and lowers pauses to −65 dBFS.

## 4. Controls: recommendations and effect

**Fixed or based on analysis?** The control values are fixed. They are stored in the preset, apply to all files equally, and make the result reproducible. However, almost all controls describe an intention relative to each file:
- Noise reduction works with the automatically found noise profile.
- The leveler aligns to the file's speech level.
- The compressor threshold sits 8 dB above that speech level.
- The pause gate calculates its depth so that the pauses reach their target.
- Handling-noise detection judges each section individually.

What was actually applied is in the report. Only target loudness, peak ceiling and high-pass frequency are absolute.

| Control | Natural (`podcast-natural`, default) | Punchy (`podcast-punchy`) | What changes |
|---|---|---|---|
| `--target-lufs` | −16 | −16 | Overall loudness. Platforms usually normalize to −14 to −16. |
| `--ceiling-dbtp` | −1 | −1 | Upper limit for peaks. Higher relieves the limiter, but risks distortion after MP3/AAC. |
| `--highpass` | 70 Hz | 80 Hz | Removes rumble. Above about 100 Hz, deep voices lose warmth. |
| `--knock-reduction` | 15 dB | 20 dB | Quieter knocks. Simultaneous speech briefly sounds thinner there. |
| `--reduction-db` | 12 dB | 15 dB | Less noise. Above about 15–18 dB, "bubbly" artifacts become likely. |
| `--leveler-strength` | 100 % | 130 % | Above 100 % it also evens out large distance changes (1 m ↔ 5 cm); quiet passages end up slightly above loud ones. 100 % = equally loud; 60 % is more natural and lively, but level differences stay audible. |
| `--compression` | 40 % (1.5:1) | 60 % (2:1) | Loud passages denser. Too high sounds squashed. |
| `--deesser` | off | off | Tames sibilants; 4–8 dB sounds natural, more quickly lisps. Frequency: `--set deesser.frequency_hz=7500` for higher voices. |
| `--pause-floor` | off | −60 dBFS | Near-silent pauses. May "breathe" at pause edges. |
| `--loudness-mode` | per-file | per-file | `album` only for episodes of one production. |

`tiu-audio-leveler preset show <name>` prints a preset with these short descriptions as comments (in German). `tiu-audio-leveler process --help` describes every control.

---

## 5. Presets and settings

### Order of layers

Later layers override earlier ones:

```
built-in base preset  ←  preset file  ←  --set  ←  dedicated flags (--target-lufs, --no-leveler …)
```

### Your own preset

```bash
tiu-audio-leveler preset show podcast-natural > my.toml
```

The file contains all settings. You can delete everything you don't want to change. Missing values come from the base preset (`base`, default `podcast-natural`):

```toml
schema_version = 1
name = "radio"
base = "broadcast-r128"        # −23 LUFS as the basis

[denoise]
reduction_db = 15.0

[leveler]
strength = 0.4
```

```bash
tiu-audio-leveler process recordings/ -o done/ --preset my.toml
```

Unknown keys are an error. A typo such as `strenght` therefore stops with a message instead of being silently ignored.

### `--set`

With `--set` you can override any single setting without creating a file:

```bash
tiu-audio-leveler process a.wav -o done/ --set denoise.reduction_db=15 --set loudness.mode=album
```

### All settings

| Key | Default | Range | Meaning |
|---|---|---|---|
| `hum.enabled` | `true` | | hum removal on/off |
| `hum.frequency` | `auto` | `auto`, `50`, `60` | `auto` filters only when hum is detected |
| `hum.harmonics` | `detected` | `detected`, `all` | `detected` filters the harmonics measured in the material; `all` filters every multiple up to 1 kHz once hum is detected |
| `hum.bandwidth_hz` | 2 | 0.5–10 | width of each notch (Hz) |
| `highpass.enabled` | `true` | | high-pass on/off |
| `highpass.frequency_hz` | 70 | 20–200 | cutoff frequency (Hz) |
| `denoise.enabled` | `true` | | noise reduction on/off (without it, no handling-noise reduction either) |
| `denoise.engine` | `ai` | `spectral`, `ai` | method: spectral (fast, noise profile) or AI (DeepFilterNet3) |
| `denoise.ai_reduction_db` | 60 | 6–100 | AI only: strongest reduction (100 = unlimited) |
| `denoise.ai_mode` | smooth | auto, smooth, full, gain-only | AI only: how the model switches between processing types |
| `denoise.gain_rule` | `wiener-dd` | `wiener-dd`, `subtract` | gain rule; `wiener-dd` produces less "musical noise" |
| `denoise.reduction_db` | 12 | 0–40 | maximum reduction (dB) |
| `denoise.oversubtraction` | 1.3 | 0.5–4 | overestimation of the noise |
| `denoise.floor` | 0.05 | 0–1 | spectral floor (`subtract` only) |
| `denoise.release_ms` | 40 | 0–1000 | release time of the gain |
| `denoise.freq_smooth_oct` | 0 | 0–1 | smoothing across frequency (octaves) |
| `denoise.fft_size` | `auto` | `auto`, 512–8192 | FFT size (`auto` ≈ 43 ms) |
| `denoise.stereo_link` | `false` | | same gain for both channels |
| `denoise.profile.min_duration_s` | 0.3 | 0.1–60 | minimum amount of pause material |
| `denoise.profile.target_duration_s` | 2 | ≥ min | amount from which the profile is fully trusted |
| `denoise.profile.statistic` | `trimmed` | `mean`, `trimmed`, `median` | averaging across pauses |
| `denoise.profile.min_confidence` | 0.4 | 0–1 | below this, minimum statistics is used instead |
| `knock.enabled` | `true` | | detect knocks/handling noise |
| `knock.max_speech_to_low_db` | −15 | −30 … −5 | speech band (300–3400 Hz) this far below the lows (20–300 Hz) ⇒ noise |
| `knock.reduction_db` | 15 | 0–40 | reduction of the lows in knocks; 0 = detect only |
| `dereverb.enabled` | `false` | | dereverb on/off |
| `dereverb.mode` | `auto` | `auto`, `always` | `auto`: reverb is detected and the strength follows the room; `always`: throughout |
| `dereverb.preset` | `medium` | `mild`, `medium`, `strong` | effect: gentle, medium, strong (reverb tails almost gone, but audible and lower speech level) |
| `dereverb.amount` | 1 | 0–1.3 | strength (1 = 100 %); above 1 it overshoots: deeper reduction, drier sound |
| `dereverb.t60_s` | 0 | 0 or 0.1–3 | fixed reverb time in seconds; 0 = detect from the recording |
| `leveler.enabled` | `true` | | leveler on/off |
| `leveler.strength` | 1.0 (punchy: 1.3) | 0–1.3 | 0 = no effect, 1 = full alignment, above that overcorrection |
| `leveler.max_boost_db` | 20 | 0–20 | largest boost |
| `leveler.max_cut_db` | 10 | 0–20 | largest cut |
| `leveler.pause_max_boost_db` | 0 | −10–10 | upper limit of the gain in long pauses |
| `leveler.slew_db_per_s` | 2 | 0.5–10 | largest gain change within a phrase |
| `gate.enabled` | `false` | | pause gate on/off |
| `gate.floor_dbfs` | −60 | −90 … −30 | target pause level in the finished file |
| `gate.max_attenuation_db` | 30 | 0–60 | at most this much additional attenuation |
| `gate.min_pause_ms` | 400 | 100–2000 | shorter pauses stay untouched |
| `gate.hold_ms` | 50 | 0–500 | hold after the last sound before fading out |
| `gate.fade_out_ms` | 150 | 10–1000 | fade into the pause; longer = smoother, but quiet later |
| `gate.fade_in_ms` | 50 | 10–500 | fade in before the next word |
| `gate.pre_open_ms` | 50 | 0–200 | fully open again this much before speech starts |
| `compressor.enabled` | `true` | | compressor on/off |
| `compressor.amount` | 0.4 | 0–1 | 0.4 = 1.5:1, 0.6 = 2:1, 1 = 6:1 |
| `compressor.threshold_above_ref_db` | 8 | 0–20 | threshold above the file's speech level |
| `compressor.attack_ms` | 5 | 0.5–50 | attack time |
| `compressor.release_ms` | 150 | 20–1000 | release time |
| `deesser.enabled` | `false` | | de-esser on/off |
| `deesser.frequency_hz` | 6500 | 4000–10000 | centre of the sibilance band (lower for male, higher for female voices) |
| `deesser.threshold_db` | −8 | −20–0 | band level relative to the overall level above which it is reduced |
| `deesser.max_reduction_db` | 6 | 0–12 | largest reduction in the band (dB) |
| `loudness.enabled` | `true` | | normalization on/off |
| `loudness.target_lufs` | −16 | −70 to −5 | target loudness |
| `loudness.mode` | `per-file` | `per-file`, `album` | see section 6 |
| `loudness.measure` | `integrated` | `integrated`, `dialog`, `rms` | what is brought to the target, see section 6 |
| `loudness.target_rms_dbfs` | −20 | −40 to −5 | target for `rms` (dBFS) |
| `loudness.dual_mono` | `false` | | measure mono files as dual mono (−3 LU) |
| `limiter.enabled` | `true` | | limiter on/off |
| `limiter.ceiling_dbtp` | −1 | −20–0 | true-peak ceiling |
| `limiter.ceiling_auto` | `false` | | choose the ceiling by output format instead (−1, −1.5 or −2 dBTP) |
| `limiter.lookahead_ms` | 5 | 0.5–50 | lookahead |
| `limiter.release_ms` | 100 | 1–2000 | release time |
| `limiter.oversampling` | 8 | 4, 8, 16 | oversampling of peak detection |
| `output.format` | `wav` | `wav`, `flac`, `mp3`, `m4a`, `opus` | output format |
| `output.bitrate_kbps` | 192 | 64–320 (fixed steps) | MP3, AAC, Opus only |
| `output.mono` | `false` | | mix down to mono |
| `output.bit_depth` | `same` | `same`, `16`, `24`, `32f` | bit depth |
| `output.dither` | `auto` | `auto`, `on`, `off` | TPDF dither (`auto`: only at 16 bit) |

---

## 5a. AI noise reduction

`--ai` (the default; or `denoise.engine = "ai"`) replaces the spectral noise reduction with the neural network DeepFilterNet3 (MIT/Apache-2.0, built in, works offline).

- **Good at:** short noises such as keyboard, clicks or mouse, and noise that changes over time. In the 0.5 trials with synthetic test noise it gained up to about 11 dB (SI-SDR) over the spectral method for keyboard clicks and only about 1 dB for steady noise.
- **Not good at:** other voices (the network treats speech as wanted signal), music, and very strong noise (voices can sound "underwater").
- **Speed:** about 10× real time per core. A one-hour file takes about six minutes. Progress shows as "AI noise reduction".
- **How:** the audio is converted to 48 kHz (the only rate the network supports), cleaned, converted back and passed on to the other stages at its original rate with exactly the same length. This needs temporary disk space of about 4 bytes per sample (a one-hour stereo file at 48 kHz: about 1.4 GB). With `--ai` the spectral noise reduction and its noise profile are skipped; hum filter and high-pass run afterwards. Hum is searched for in the original, before the AI, because the AI lowers hum only partly (about 15 dB) and it would no longer be found reliably afterwards.
- **Strength:** `--ai-reduction-db 15` (default 60) limits the reduction and keeps some room sound.
- **Choppy:** The model switches per frame between a zero mask (noise only), full processing, gain stage only and “clean, do nothing”. Default is `smooth` (stops the pass-through); `auto` is the model’s own behavior, `full` never switches (more residual noise in pauses), `gain-only` is gentlest. In the app: “Noise reduction” → “AI” → “AI: switching behavior”.
- **Reproducibility:** on one computer the result is identical every time; between different processors or operating systems the last bits can differ.
- The JSON report has an `ai_denoise` block (model, strength, resampling, time).

## 6. Loudness: per file or as an album

**Per file** (default): Each file reaches the target on its own.

**Album** (`--loudness-mode album`): All files of one run get the **same** gain, and their combined loudness reaches the target. Differences between the files are kept, e.g. a quieter intro compared with the main part. To do this, all files are analyzed first and rendered only afterwards. An album line with gain and album loudness appears above the table.

Files with errors and skipped files (`--skip-existing`) don't count towards the album loudness.

### What is measured (`--measure`)

- **`integrated`** (default): the overall loudness of the file (EBU R128). Unchanged from earlier versions.
- **`dialog`**: the loudness of the **speech sections only**. Music, noise and pauses don't count, so speech reaches the target even if a loud jingle is in the file. The speech sections are taken from the program's speech detection and measured one after the other; if no speech is found, the overall loudness is used and a note says so.
- **`rms`**: the unweighted RMS level of the whole file in dBFS, as ACX/Audible require (−23 to −18 dBFS, peaks below −3 dB). Target: `--target-rms` (default −20). For ACX also set `--ceiling-dbtp -3`.

With `dialog` and `rms` the report block `normalization` shows the measured value before and after and the target (LUFS or dBFS). The measured values `loudness_in` / `loudness_out` stay the overall loudness.

### Dual mono

A mono file counts as a single speaker in the EBU R128 measurement, so played from two speakers it is 3 LU louder than measured. With `--dual-mono` the target applies to that stereo playback: mono files are measured 3.01 LU lower. Stereo files are not affected. (The preset `podcast-mono` with −19 LUFS achieves the same by a fixed value.)

### Automatic ceiling

`--ceiling-auto` picks the true-peak ceiling by output format: WAV and FLAC −1 dBTP; MP3, AAC and Opus −1.5 dBTP from 128 kbit/s, below that −2 dBTP, because encoders overshoot more at low bitrates. A fixed `--ceiling-dbtp` replaces it.

**Correction for heavy limiting:** When the limiter steps in, the loudness ends up slightly below the target. TIU Audio Leveler estimates this loss while measuring and compensates for it in the gain. If the finished file still misses the target by more than 0.3 LU, tiu-audio-leveler renders it again with an adjusted gain (in album mode, all files). This happens at most twice. Larger corrections (from 0.5 dB) are listed under "Hinweise" below the table.

---

## 7. JSON report

`--report-json report.json` with `process`, or `--json report.json` with `analyze`, writes all measurements in machine-readable form. The format is described in `report.schema.json` (JSON Schema 2020-12).

- Files appear in input order, regardless of which finished first.
- `settings` contains the complete effective settings. `settings_hash` is a checksum over them: two reports with the same checksum were processed identically.
- `summary` counts the results (ok, skipped, error, cancelled).
- `album` appears only in album mode.
- Each file has a `status`: `ok` with `report`, `skipped`, `error` with `message`, or `cancelled`. Values that could not be determined are `null`.

---

## 8. Safety, cancelling, exit codes

- Input files are never overwritten, not even with `--overwrite`.
- Outputs are first written as `<name>.partial` and renamed only on success, so no half-written files are left behind.
- **Ctrl+C** finishes the running files cleanly and deletes partial files. A second Ctrl+C exits immediately.
- A broken input file does not stop the batch. It appears as FEHLER (error) in the table and in the report.

| Exit code | Meaning |
|---|---|
| 0 | everything ok |
| 1 | at least one file failed (the others are done) |
| 2 | usage error (wrong option, unknown preset, output exists …) |
| 130 | cancelled with Ctrl+C |

The same input, settings and binary produce byte-identical outputs. Between different CPU architectures, e.g. Apple Silicon and Intel, individual samples differ by a few LSB (difference below −120 dBFS).

---

## 9. Formats and limits

- **Input:** WAV and RF64 (PCM 16/24/32-bit int, 32-bit float), MP3, M4A/M4B (AAC, ALAC), AAC, FLAC, OGG Vorbis, AIFF and Opus; mono and stereo, common sample rates. Video files are not supported yet.
- **Output:** WAV (16/24 bit or 32-bit float, RF64 from 4 GiB), FLAC (16/24 bit), MP3 and Opus are built in. AAC (M4A) needs an installed `ffmpeg`: it is looked for next to the program, on the search path and in the usual places (macOS: Homebrew, MacPorts). On Windows put `ffmpeg.exe` next to the program or on the `PATH`. If it is missing, AAC is greyed out in the app. Opus converts other sample rates to 48 kHz.
- **Decoding:** Inputs other than WAV are first decoded into a temporary WAV file, which needs free space in the system's temp folder (up to about 1.4 GB per hour of stereo audio). It is deleted afterwards.
- **Lossy output:** Encoding to MP3, AAC or Opus can raise the true peak slightly. The reported loudness and peak refer to the signal before encoding. For a safer margin use `--ceiling-dbtp -1.5` or `-2`.
- **Metadata:** Title, artist, album, genre, date, comment, track numbers and cover are copied from the input. Not supported in WAV files over 4 GiB. For **WAV in, WAV out** the broadcast chunks are kept too (next paragraph). Other output formats don't carry them.
- **Broadcast WAV (BWF), iXML and markers:** `bext` (description, originator, time reference, coding history), `iXML` and cue markers with their names (`cue ` and `LIST/adtl`) are copied into a WAV output unchanged. Length and timing don't change, so the time reference and marker positions stay valid. The loudness fields of `bext` (version 2) describe the signal and are overwritten with the measured values of the output; a `bext` chunk of version 0 or 1 is kept as it is. If the channel count changes (`--mono` on a stereo file) the `iXML` track list would no longer fit and is left out, with a note. `--no-metadata` drops these chunks as well. The report block `broadcast` lists what was kept.
- **Long files:** Memory use is nearly constant; a 3-hour stereo file needs about 100 MB. In album mode, about 10 MB per hour of audio per file stays in memory until rendering.
- **Speed:** On a current computer about 55× real time per file with all stages (measured on a 1-hour stereo file). Very short files with a subsequent loudness correction are slower. Several files run in parallel.
- **Cannot be repaired:** Inputs that are already clipped. They are detected and reported.
- **Known quirks:**
  - Music and jingles are leveled too.
  - A changing microphone distance within a phrase is only evened out slowly. This is a deliberate compromise against "pumping".

### Audio/video sync

The output is as long as the input and not shifted in time; processing adds no
latency. MP3, M4A and Opus carry the information players need to remove the
encoder delay. Software that ignores it plays such files a few milliseconds
late: for video editing, **WAV** is the safe format.

Delay information is honoured on input too (MP3 with a LAME header, M4A with an
edit list or `iTunSMPB`). If the edit list of an MP4/M4A file starts the audio
track later, the output begins with the corresponding amount of silence.

Two kinds of source do not state their delay: raw AAC (`.aac`) and MP3 without
a LAME header. They may be late by about 20–45 ms; the program prints a notice.
Time codes from Broadcast WAV files (`bext`) stay valid for WAV output (see above); other output formats don't carry them.

After every export to MP3, M4A, Opus or FLAC the program decodes the finished
file and compares it with the render at three loud places. If it is off by 1
sample or more (0.5 ms or more when the sample rate changes) or the length is
wrong by more than 2 samples, a notice shows the measured offset (positive =
audio late). The result is always shown (notes in the command line, its own line in the app) and stored in the JSON report (`sync_check`), even when everything is fine; a deviation adds the warning.

---

## 10. Frequently asked questions

**The confidence is low, or "MS" appears in the table.**
The recording has hardly any quiet pauses. A short room-tone recording helps: learn a profile from it with `profile learn` and use it with `--noise-profile`.

**Knocks or handling noise are still audible.**
Increase `--knock-reduction` (e.g. 25). If a knock is not detected because it also has a lot of energy in the speech band, a higher value for `--set knock.max_speech_to_low_db=-12` helps. However, this increases the risk that very low speech sounds are reduced too.

**The pauses should be quieter.**
Use `--pause-floor -60` or the `podcast-punchy` preset. If you hear the noise coming and going at the pause edges, choose a higher target (e.g. −55) or additionally reduce the noise with `--reduction-db 15`.

**The noise reduction sounds bubbly or metallic.**
Lower `--reduction-db` (e.g. to 8). Listen to what is removed with `--export-delta`. No speech should be audible in the delta file.

**The leveler boosts too much or too little.**
Change `--leveler-strength` (0–130) or limit it with `--set leveler.max_boost_db=6`. The boost is capped at `leveler.max_boost_db` (default 20 dB).

Short, noise-like sounds between phrases (breathing, rustling, handling the microphone) are not boosted by the leveler, even if the voice detection classifies them as speech.

**The output is quieter than the target.**
If the notes say the target was missed, the limiter is working very hard. This mostly affects material that is already heavily compressed, or large boosts. A quieter target or a higher ceiling helps, e.g. `--ceiling-dbtp -0.5`.
