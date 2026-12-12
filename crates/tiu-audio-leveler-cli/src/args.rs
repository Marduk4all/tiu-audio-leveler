use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;
use tiu_audio_leveler_pipeline::{
    AiMode, BitDepth, DereverbPreset, GainRuleSetting, LoudnessMeasure, LoudnessMode,
};

#[derive(Parser)]
#[command(
    name = "tiu-audio-leveler",
    version,
    about = "Batch-Verarbeitung von Sprachaufnahmen (WAV): Rauschreduktion, Lautheit, True-Peak-Limiter",
    long_about = None
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
    /// Keine Fortschrittsanzeige und keine Zusammenfassung
    #[arg(short, long, global = true)]
    pub quiet: bool,
}

#[derive(Subcommand)]
pub enum Command {
    /// Dateien verarbeiten und in einen Ausgabeordner schreiben
    Process(Box<ProcessArgs>),
    /// Dateien nur messen (Lautheit, True Peak, LRA, Rauschpegel), nichts schreiben
    Analyze(AnalyzeArgs),
    /// Rauschprofile
    Profile {
        #[command(subcommand)]
        cmd: ProfileCmd,
    },
    /// Eingebaute Presets anzeigen
    Preset {
        #[command(subcommand)]
        cmd: PresetCmd,
    },
}

#[derive(Subcommand)]
pub enum ProfileCmd {
    /// Rauschprofil aus einer Aufnahme lernen (z. B. Raumton) und als JSON speichern
    Learn {
        /// WAV-Datei
        input: PathBuf,
        /// Zieldatei (.json)
        #[arg(short = 'o', long)]
        output: PathBuf,
        /// Preset für die Analyseparameter
        #[arg(long, default_value = "podcast-natural")]
        preset: String,
    },
}

#[derive(Subcommand)]
pub enum PresetCmd {
    /// Eingebaute Presets auflisten
    List,
    /// Preset als TOML ausgeben (Vorlage für eigene Presets)
    Show { name: String },
    /// Assistent: Fragen zur Aufnahme beantworten, passende Einstellungen vorschlagen
    Wizard(WizardArgs),
}

/// Antworten für den Assistenten. Fehlende Antworten werden bei einem Terminal
/// erfragt, sonst gilt der Standard (Wohnung/Büro, gleichmäßig, natürlich, Podcast).
#[derive(Args)]
pub struct WizardArgs {
    /// Material: speech, dialogue, video, music
    #[arg(long)]
    pub material: Option<String>,
    /// Ort: studio, room, hall, outdoor
    #[arg(long)]
    pub place: Option<String>,
    /// Pegel: even, varies, varies-a-lot
    #[arg(long)]
    pub levels: Option<String>,
    /// Probleme, durch Komma getrennt: hum, hiss, reverb, sibilance, handling (oder leer)
    #[arg(long)]
    pub problems: Option<String>,
    /// Klang: natural, punchy
    #[arg(long)]
    pub style: Option<String>,
    /// Ziel: podcast, online-video, broadcast, audiobook
    #[arg(long)]
    pub target: Option<String>,
    /// Ausgabe: same, mono
    #[arg(long)]
    pub channels: Option<String>,
    /// Keine Rückfragen, auch nicht an einem Terminal
    #[arg(long)]
    pub no_ask: bool,
    /// Vorschlag als Preset-Datei (.toml) speichern; danach `--preset datei.toml`
    #[arg(short = 'o', long)]
    pub save: Option<PathBuf>,
}

#[derive(Args)]
pub struct ProcessArgs {
    /// WAV-Dateien und/oder Ordner
    #[arg(required = true)]
    pub inputs: Vec<PathBuf>,
    /// Ausgabeordner (wird bei Bedarf angelegt)
    #[arg(short = 'o', long = "output-dir")]
    pub output_dir: PathBuf,
    /// Preset: podcast-natural (natürlich, Default), podcast-punchy (Pausen fast still, dichter, Leveler 130 %),
    /// podcast-mono, broadcast-r128, ai-denoise-only (nur KI-Rauschminderung, kein Leveling) oder Pfad zu
    /// einer .toml-Datei (siehe `tiu-audio-leveler preset list`)
    #[arg(long, default_value = "podcast-natural")]
    pub preset: String,
    /// Einzelne Einstellung überschreiben, z. B. --set denoise.reduction_db=15 (mehrfach möglich)
    #[arg(long = "set", value_name = "SCHLÜSSEL=WERT")]
    pub overrides: Vec<String>,
    /// Ziel-Lautheit in LUFS (Default −16). Höher = lauter; Plattformen normalisieren meist auf −14 bis −16
    #[arg(long, allow_negative_numbers = true, value_name = "LUFS")]
    pub target_lufs: Option<f64>,
    /// Was auf das Ziel gebracht wird: integrated (Default, Gesamtlautheit), dialog (nur Sprachabschnitte,
    /// Musik und Pausen zählen nicht) oder rms (Effektivwert in dBFS, für ACX/Audible)
    #[arg(long, value_enum)]
    pub measure: Option<MeasureArg>,
    /// Ziel bei --measure rms in dBFS (Default −20; ACX/Audible verlangt −23 bis −18)
    #[arg(long, allow_negative_numbers = true, value_name = "DBFS")]
    pub target_rms: Option<f64>,
    /// Mono-Dateien so messen, als kämen sie aus zwei Lautsprechern (Ziel gilt für Stereo-Wiedergabe, −3 LU)
    #[arg(long)]
    pub dual_mono: bool,
    /// Lautheit pro Datei oder gemeinsamer Gain für alle Dateien (Album)
    #[arg(long, value_enum)]
    pub loudness_mode: Option<LoudnessModeArg>,
    /// Obergrenze für Spitzen in dBTP (Default −1). Höher entlastet den Limiter, riskiert aber Verzerrungen nach MP3/AAC
    #[arg(long, allow_negative_numbers = true, value_name = "DBTP")]
    pub ceiling_dbtp: Option<f64>,
    /// Obergrenze automatisch nach Ausgabeformat: verlustfrei −1 dBTP, MP3/AAC/Opus ab 128 kbit/s −1,5, darunter −2
    #[arg(long, conflicts_with = "ceiling_dbtp")]
    pub ceiling_auto: bool,
    /// Ausgabeformat (Default wav). m4a braucht ein installiertes ffmpeg
    #[arg(long, value_enum)]
    pub format: Option<FormatArg>,
    /// Bitrate für mp3, m4a und opus in kbit/s (Default 192)
    #[arg(long, value_name = "KBPS")]
    pub bitrate: Option<u32>,
    /// Stereo auf Mono mischen
    #[arg(long)]
    pub mono: bool,
    /// Metadaten setzen, z. B. --meta title=Folge 3 (title, artist, album, genre, date, comment, track …)
    #[arg(long = "meta", value_name = "FELD=WERT")]
    pub meta: Vec<String>,
    /// Cover-Bild (JPEG oder PNG) einbetten
    #[arg(long, value_name = "DATEI")]
    pub cover: Option<PathBuf>,
    /// Metadaten der Eingabe nicht übernehmen
    #[arg(long)]
    pub no_metadata: bool,
    /// Netzbrummen: automatisch erkennen (Default) oder 50/60 Hz fest filtern
    #[arg(long, value_enum)]
    pub hum: Option<HumArg>,
    /// Keinen Brummfilter
    #[arg(long, conflicts_with = "hum")]
    pub no_hum: bool,
    /// Hochpass in Hz (Default 70): entfernt Rumpeln und Trittschall. Ab ≈ 100 Hz verlieren tiefe Stimmen Wärme
    #[arg(long, value_name = "HZ")]
    pub highpass: Option<f64>,
    /// Keinen Hochpass
    #[arg(long, conflicts_with = "highpass")]
    pub no_highpass: bool,
    /// Absenkung der Tiefen in erkannten Griffgeräuschen/Knacksern in dB (Default 15; 0 = nur erkennen).
    /// Höher = leiser; gleichzeitige Sprache klingt dort kurz dünner
    #[arg(long, value_name = "DB")]
    pub knock_reduction: Option<f64>,
    /// Keine Störgeräusch-Erkennung (Knackser zählen dann als Sprache und werden mitgelevelt)
    #[arg(long, conflicts_with = "knock_reduction")]
    pub no_knock: bool,
    /// Kompressor in Prozent (Default 40 ≈ 1,5:1; 60 ≈ 2:1): fängt laute Stellen vor dem Limiter ab.
    /// Höher = dichter, zu hoch klingt gepresst. 0 = aus
    #[arg(long, value_name = "PROZENT")]
    pub compression: Option<f64>,
    /// Keinen Kompressor
    #[arg(long, conflicts_with = "compression")]
    pub no_compression: bool,
    /// De-Esser: dämpft Zischlaute (Default aus). Wert = größte Absenkung in dB (z. B. 6);
    /// Frequenz und Schwelle über --set deesser.frequency_hz=… und deesser.threshold_db=…
    #[arg(long, value_name = "DB")]
    pub deesser: Option<f64>,
    /// Keinen De-Esser
    #[arg(long, conflicts_with = "deesser")]
    pub no_deesser: bool,
    /// Pausen-Absenkung: Pegel der Sprechpausen in der fertigen Datei in dBFS, z. B. −60 (Default aus).
    /// Pausen werden fast still; an Pausengrenzen kann das Rauschen hörbar „atmen“
    #[arg(long, allow_negative_numbers = true, value_name = "DBFS")]
    pub pause_floor: Option<f64>,
    /// Keine Pausen-Absenkung (natürlicher Raumton bleibt)
    #[arg(long, conflicts_with = "pause_floor")]
    pub no_pause_floor: bool,
    /// Bittiefe der Ausgabe
    #[arg(long, value_enum)]
    pub bit_depth: Option<BitDepthArg>,
    /// Keine Loudness-Normalisierung
    #[arg(long)]
    pub no_normalize: bool,
    /// Keinen True-Peak-Limiter verwenden
    #[arg(long)]
    pub no_limiter: bool,
    /// Keine Rauschreduktion
    #[arg(long)]
    pub no_denoise: bool,
    /// Maximale Rauschabsenkung in dB (Default 12). Höher = weniger Rauschen; ab ≈ 15–18 dB drohen
    /// „blubbernde“ Artefakte und dumpfere Sprache
    #[arg(long, value_name = "DB")]
    pub reduction_db: Option<f64>,
    /// KI-Rauschminderung (DeepFilterNet3), Standard: entfernt auch Tastatur, Klicks und
    /// wechselndes Rauschen; ≈ 10× Echtzeit je Kern, nur für Sprache
    #[arg(long, conflicts_with_all = ["no_denoise", "spectral"])]
    pub ai: bool,
    /// Spektrale Rauschreduktion mit Rauschprofil statt der KI (schneller)
    #[arg(long, conflicts_with = "no_denoise")]
    pub spectral: bool,
    /// Stärkste Absenkung der KI in dB, 6–100 (Default 60, 100 = unbegrenzt); kleiner klingt natürlicher
    #[arg(long, value_name = "DB", conflicts_with = "spectral")]
    pub ai_reduction_db: Option<f64>,
    /// Umschaltverhalten der KI: smooth (Default, nie „nichts tun“), auto (Modell entscheidet),
    /// full (immer volle Verarbeitung, auch in Pausen), gain-only (immer nur Gain-Stufe).
    /// Hilft, wenn die KI abgehackt klingt
    #[arg(long, value_enum, value_name = "MODUS", conflicts_with = "spectral")]
    pub ai_mode: Option<AiModeArg>,
    /// Gain-Regel der Rauschreduktion
    #[arg(long, value_enum)]
    pub gain_rule: Option<GainRuleArg>,
    /// Enthallung (Default aus): auto = die Analyse erkennt den Hall und regelt die Stärke über die
    /// Zeit, trockene Stellen bleiben unberührt; always = durchgehend; off = aus
    #[arg(long, value_enum, value_name = "MODUS")]
    pub dereverb: Option<DereverbArg>,
    /// Wirkung der Enthallung (Default medium)
    #[arg(long, value_enum, value_name = "STUFE")]
    pub dereverb_preset: Option<DereverbPresetArg>,
    /// Stärke der Enthallung in Prozent, 0–130 (Default 100). Über 100 wird überschossen: tiefere
    /// Absenkung, klingt trockener und künstlicher. Schaltet die Enthallung (auto) ein
    #[arg(long, value_name = "PROZENT")]
    pub dereverb_strength: Option<f64>,
    /// Keinen Leveler (Angleichen unterschiedlich lauter Sprecher)
    #[arg(long)]
    pub no_leveler: bool,
    /// Leveler in Prozent, 0–130 (Default 100, Preset podcast-punchy 130): gleicht leise und laute Sprecher an. 100 = gleich
    /// laut, 0 = Unterschiede bleiben, über 100 = überkorrigieren. Höher klingt gleichmäßiger,
    /// aber weniger lebendig
    #[arg(long, value_name = "PROZENT")]
    pub leveler_strength: Option<f64>,
    /// Dieses Rauschprofil (JSON) für alle Dateien verwenden
    #[arg(long, value_name = "DATEI")]
    pub noise_profile: Option<PathBuf>,
    /// Automatisch bestimmte Rauschprofile in diesem Ordner speichern
    #[arg(long, value_name = "ORDNER")]
    pub save_profiles: Option<PathBuf>,
    /// Entfernte Anteile zusätzlich als <name>.delta.wav schreiben (Kontrolle)
    #[arg(long)]
    pub export_delta: bool,
    /// Benennungsschema; Platzhalter: {stem} {ext} {preset} {lufs}
    #[arg(long, default_value = "{stem}{ext}")]
    pub naming: String,
    /// Vorhandene Zieldateien überschreiben (Eingabedateien nie)
    #[arg(long, conflicts_with = "skip_existing")]
    pub overwrite: bool,
    /// Dateien überspringen, deren Ziel schon existiert
    #[arg(long)]
    pub skip_existing: bool,
    /// Ordner rekursiv durchsuchen (Unterordner-Struktur bleibt erhalten)
    #[arg(short, long)]
    pub recursive: bool,
    /// Anzahl paralleler Dateien (Default: Kerne, höchstens 4)
    #[arg(short, long)]
    pub jobs: Option<usize>,
    /// Report zusätzlich als JSON schreiben
    #[arg(long)]
    pub report_json: Option<PathBuf>,
}

#[derive(Args)]
pub struct AnalyzeArgs {
    /// WAV-Dateien und/oder Ordner
    #[arg(required = true)]
    pub inputs: Vec<PathBuf>,
    /// Preset für die Analyseparameter
    #[arg(long, default_value = "podcast-natural")]
    pub preset: String,
    /// Einzelne Einstellung überschreiben (wie bei process)
    #[arg(long = "set", value_name = "SCHLÜSSEL=WERT")]
    pub overrides: Vec<String>,
    /// Ordner rekursiv durchsuchen
    #[arg(short, long)]
    pub recursive: bool,
    /// Anzahl paralleler Dateien
    #[arg(short, long)]
    pub jobs: Option<usize>,
    /// Report zusätzlich als JSON schreiben
    #[arg(long)]
    pub json: Option<PathBuf>,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum BitDepthArg {
    /// Wie die Eingabe (32-bit int → 24-bit)
    Same,
    #[value(name = "16")]
    I16,
    #[value(name = "24")]
    I24,
    #[value(name = "32f")]
    F32,
}

impl From<BitDepthArg> for BitDepth {
    fn from(b: BitDepthArg) -> Self {
        match b {
            BitDepthArg::Same => BitDepth::Same,
            BitDepthArg::I16 => BitDepth::I16,
            BitDepthArg::I24 => BitDepth::I24,
            BitDepthArg::F32 => BitDepth::F32,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum DereverbArg {
    /// Hall erkennen, Stärke über die Zeit regeln
    Auto,
    /// Durchgehend mit der eingestellten Stärke
    Always,
    /// Keine Enthallung
    Off,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum DereverbPresetArg {
    /// Schonend: wenig Eingriff in die Sprache
    Mild,
    /// Mittel (Standard)
    Medium,
    /// Stark: Hallfahnen fast weg, hörbarere Eingriffe
    Strong,
}

impl From<DereverbPresetArg> for DereverbPreset {
    fn from(p: DereverbPresetArg) -> Self {
        match p {
            DereverbPresetArg::Mild => DereverbPreset::Mild,
            DereverbPresetArg::Medium => DereverbPreset::Medium,
            DereverbPresetArg::Strong => DereverbPreset::Strong,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum GainRuleArg {
    /// Wiener-Filter mit Decision-Directed-Schätzung (weniger Musical Noise)
    WienerDd,
    /// Klassische Power Subtraction
    Subtract,
}

impl From<GainRuleArg> for GainRuleSetting {
    fn from(g: GainRuleArg) -> Self {
        match g {
            GainRuleArg::WienerDd => GainRuleSetting::WienerDd,
            GainRuleArg::Subtract => GainRuleSetting::Subtract,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum AiModeArg {
    /// Das Modell entscheidet je Frame
    Auto,
    /// Nie „sauber, nichts tun“; Pausen weiter auf null (Default)
    Smooth,
    /// Immer volle Verarbeitung, auch in Pausen
    Full,
    /// Immer nur die Gain-Stufe (ohne Deep Filtering)
    GainOnly,
}

impl From<AiModeArg> for AiMode {
    fn from(m: AiModeArg) -> Self {
        match m {
            AiModeArg::Auto => AiMode::Auto,
            AiModeArg::Smooth => AiMode::Smooth,
            AiModeArg::Full => AiMode::Full,
            AiModeArg::GainOnly => AiMode::GainOnly,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum MeasureArg {
    /// Gesamtlautheit (EBU R128)
    Integrated,
    /// Lautheit nur über Sprachabschnitte
    Dialog,
    /// Effektivwert in dBFS
    Rms,
}

impl From<MeasureArg> for LoudnessMeasure {
    fn from(m: MeasureArg) -> Self {
        match m {
            MeasureArg::Integrated => LoudnessMeasure::Integrated,
            MeasureArg::Dialog => LoudnessMeasure::Dialog,
            MeasureArg::Rms => LoudnessMeasure::Rms,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum LoudnessModeArg {
    /// Jede Datei trifft das Ziel
    PerFile,
    /// Ein Gain für alle Dateien; die gemeinsame Lautheit trifft das Ziel
    Album,
}

impl From<LoudnessModeArg> for LoudnessMode {
    fn from(m: LoudnessModeArg) -> Self {
        match m {
            LoudnessModeArg::PerFile => LoudnessMode::PerFile,
            LoudnessModeArg::Album => LoudnessMode::Album,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum HumArg {
    Auto,
    #[value(name = "50")]
    Hz50,
    #[value(name = "60")]
    Hz60,
}

impl From<HumArg> for tiu_audio_leveler_pipeline::HumFrequency {
    fn from(h: HumArg) -> Self {
        match h {
            HumArg::Auto => Self::Auto,
            HumArg::Hz50 => Self::Hz50,
            HumArg::Hz60 => Self::Hz60,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum FormatArg {
    Wav,
    Flac,
    Mp3,
    M4a,
    Opus,
}

impl From<FormatArg> for tiu_audio_leveler_pipeline::OutputFormat {
    fn from(f: FormatArg) -> Self {
        match f {
            FormatArg::Wav => Self::Wav,
            FormatArg::Flac => Self::Flac,
            FormatArg::Mp3 => Self::Mp3,
            FormatArg::M4a => Self::M4a,
            FormatArg::Opus => Self::Opus,
        }
    }
}
