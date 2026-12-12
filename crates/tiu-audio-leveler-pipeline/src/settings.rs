//! Einstellungen (serde, für TOML-Presets und JSON-Reports).
//!
//! Unbekannte Schlüssel sind ein Fehler, damit Tippfehler in Presets auffallen.

use serde::{Deserialize, Serialize};
use tiu_audio_leveler_io::{Encoding, ffmpeg_available};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub hum: HumSettings,
    pub highpass: HighpassSettings,
    pub denoise: DenoiseSettings,
    pub knock: KnockSettings,
    pub dereverb: DereverbSettings,
    pub leveler: LevelerSettings,
    pub gate: GateSettings,
    pub compressor: CompressorSettings,
    pub deesser: DeesserSettings,
    pub loudness: LoudnessSettings,
    pub limiter: LimiterSettings,
    pub output: OutputSettings,
}

/// Netzbrummen: schmale Kerbfilter auf 50/60 Hz und Harmonische, vor dem Hochpass.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HumSettings {
    pub enabled: bool,
    pub frequency: HumFrequency,
    /// Welche Harmonischen gefiltert werden.
    pub harmonics: HumHarmonics,
    /// Breite jeder Kerbe bei −3 dB.
    pub bandwidth_hz: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HumFrequency {
    /// Nur filtern, wenn Brummen erkannt wird.
    Auto,
    #[serde(rename = "50")]
    Hz50,
    #[serde(rename = "60")]
    Hz60,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HumHarmonics {
    /// Die im Material gemessenen Harmonischen.
    Detected,
    /// Alle Vielfachen der Netzfrequenz bis 1 kHz, sobald Brummen erkannt ist.
    All,
}

impl HumFrequency {
    pub fn forced_hz(self) -> Option<u32> {
        match self {
            HumFrequency::Auto => None,
            HumFrequency::Hz50 => Some(50),
            HumFrequency::Hz60 => Some(60),
        }
    }
}

impl Default for HumSettings {
    fn default() -> Self {
        HumSettings {
            enabled: true,
            frequency: HumFrequency::Auto,
            harmonics: HumHarmonics::Detected,
            bandwidth_hz: 2.0,
        }
    }
}

/// Hochpass vor allen anderen Stufen (Rumpeln, Trittschall).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HighpassSettings {
    pub enabled: bool,
    pub frequency_hz: f64,
}

impl Default for HighpassSettings {
    fn default() -> Self {
        HighpassSettings {
            enabled: true,
            frequency_hz: 70.0,
        }
    }
}

/// Störgeräusche (Griffgeräusche, Knackser): Erkennung und Absenkung der Tiefen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct KnockSettings {
    /// Erkennung an/aus. Aus = Verhalten wie vor Phase 5 (Störgeräusche zählen als Sprache).
    pub enabled: bool,
    /// Frames, deren Sprachband (300–3400 Hz) um mehr als diesen Wert unter den
    /// Tiefen (20–300 Hz) liegt, gelten als Störgeräusch.
    pub max_speech_to_low_db: f64,
    /// Absenkung der Tiefen (< 300 Hz) in Störgeräuschen; 0 = nur erkennen.
    pub reduction_db: f64,
}

impl Default for KnockSettings {
    fn default() -> Self {
        KnockSettings {
            enabled: true,
            max_speech_to_low_db: -15.0,
            reduction_db: 15.0,
        }
    }
}

/// Pausen-Absenkung (Noisefloor-Regler).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GateSettings {
    pub enabled: bool,
    /// Zielpegel der Pausen in der fertigen Datei (dBFS).
    pub floor_dbfs: f64,
    pub max_attenuation_db: f64,
    pub min_pause_ms: f64,
    /// Haltezeit nach dem letzten Laut, bevor die Absenkung beginnt.
    pub hold_ms: f64,
    /// So viel früher vor dem nächsten Sprachbeginn ist die Absenkung aufgehoben.
    pub pre_open_ms: f64,
    /// Ausblenden in die Pause hinein.
    pub fade_out_ms: f64,
    /// Aufblenden vor dem nächsten Sprachbeginn.
    pub fade_in_ms: f64,
}

impl Default for GateSettings {
    fn default() -> Self {
        GateSettings {
            enabled: false,
            floor_dbfs: -60.0,
            max_attenuation_db: 30.0,
            min_pause_ms: 400.0,
            hold_ms: 50.0,
            pre_open_ms: 50.0,
            fade_out_ms: 150.0,
            fade_in_ms: 50.0,
        }
    }
}

/// Kompressor für starke Dynamik (laute Ausreißer vor dem Limiter abfangen).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CompressorSettings {
    pub enabled: bool,
    /// 0–1: 0 = 1:1, 0,4 ≈ 1,5:1, 0,5 = 2:1, 1 = 6:1.
    pub amount: f64,
    /// Schwelle relativ zum Sprach-Referenzpegel der Datei.
    pub threshold_above_ref_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
}

impl Default for CompressorSettings {
    fn default() -> Self {
        CompressorSettings {
            enabled: true,
            amount: 0.4,
            threshold_above_ref_db: 8.0,
            attack_ms: 5.0,
            release_ms: 150.0,
        }
    }
}

impl CompressorSettings {
    /// Wirkt der Kompressor überhaupt? (`amount = 0` ⇒ bitidentisch zum Bypass.)
    pub fn active(&self) -> bool {
        self.enabled && self.amount > 0.0
    }
}

/// De-Esser: dämpft Zischlaute (S, Sch, Z) dynamisch, nach dem Kompressor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DeesserSettings {
    pub enabled: bool,
    /// Mittenfrequenz des Zischlaut-Bands.
    pub frequency_hz: f64,
    /// Schwelle: Pegel des Bands relativ zum Gesamtpegel (dB, −20 bis 0).
    pub threshold_db: f64,
    /// Größte Absenkung im Band in dB.
    pub max_reduction_db: f64,
}

impl Default for DeesserSettings {
    fn default() -> Self {
        DeesserSettings {
            enabled: false,
            frequency_hz: 6500.0,
            threshold_db: -8.0,
            max_reduction_db: 6.0,
        }
    }
}

impl DeesserSettings {
    /// Wirkt der De-Esser überhaupt?
    pub fn active(&self) -> bool {
        self.enabled && self.max_reduction_db > 0.0
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DenoiseSettings {
    pub enabled: bool,
    /// Verfahren: eigener spektraler Entrauscher oder KI (DeepFilterNet3).
    pub engine: DenoiseEngine,
    /// Stärkste Absenkung der KI in dB (100 = unbegrenzt).
    pub ai_reduction_db: f64,
    /// Wie die KI zwischen ihren Verarbeitungsarten umschaltet.
    pub ai_mode: AiMode,
    pub gain_rule: GainRuleSetting,
    /// Maximale Absenkung in dB.
    pub reduction_db: f64,
    pub oversubtraction: f64,
    /// Spectral Floor β relativ zum Rauschprofil (nur `subtract`).
    pub floor: f64,
    pub release_ms: f64,
    /// Frequenzglättung des Gains in Oktaven (0 = aus).
    pub freq_smooth_oct: f64,
    pub fft_size: FftSize,
    /// Gemeinsamer Gain für beide Kanäle (erhält das Stereobild).
    pub stereo_link: bool,
    pub profile: ProfileSettings,
}

/// Verfahren der Rauschreduktion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DenoiseEngine {
    /// Spektrale Rauschminderung mit Rauschprofil.
    Spectral,
    /// KI-Rauschminderung (DeepFilterNet3), 48 kHz intern, deutlich langsamer.
    Ai,
}

/// Umschaltverhalten der KI-Rauschminderung (siehe `tiu_audio_leveler_ai::AiMode`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AiMode {
    /// Das Modell entscheidet je Frame.
    Auto,
    /// Nie „sauber, nichts tun“; Pausen weiter auf null (Standard).
    #[default]
    Smooth,
    /// Immer volle Verarbeitung, auch in Pausen (keine Nullmaske).
    Full,
    /// Immer nur Stufe 1 (Gain je Frequenzband, ohne Deep Filtering).
    GainOnly,
}

impl From<AiMode> for tiu_audio_leveler_ai::AiMode {
    fn from(m: AiMode) -> Self {
        match m {
            AiMode::Auto => Self::Auto,
            AiMode::Smooth => Self::Smooth,
            AiMode::Full => Self::Full,
            AiMode::GainOnly => Self::GainOnly,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProfileSettings {
    /// Mindestmenge Pausenmaterial für ein automatisches Profil.
    pub min_duration_s: f64,
    /// Ab dieser Menge gilt die Menge als voll ausreichend.
    pub target_duration_s: f64,
    pub statistic: StatisticSetting,
    /// Unterhalb dieser Konfidenz wird Minimum Statistics verwendet.
    pub min_confidence: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GainRuleSetting {
    WienerDd,
    Subtract,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StatisticSetting {
    Mean,
    Trimmed,
    Median,
}

/// FFT-Größe: `"auto"` (≈ 43 ms) oder eine Zweierpotenz 512 … 8192.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FftSize {
    Auto,
    Fixed(usize),
}

impl FftSize {
    pub fn resolve(self, sample_rate: u32) -> usize {
        match self {
            FftSize::Auto => tiu_audio_leveler_dsp::auto_fft_size(sample_rate),
            FftSize::Fixed(n) => n,
        }
    }
}

impl Serialize for FftSize {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            FftSize::Auto => s.serialize_str("auto"),
            FftSize::Fixed(n) => s.serialize_u64(*n as u64),
        }
    }
}

impl<'de> Deserialize<'de> for FftSize {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Num(usize),
            Str(String),
        }
        match Raw::deserialize(d)? {
            Raw::Num(n) => Ok(FftSize::Fixed(n)),
            Raw::Str(s) if s == "auto" => Ok(FftSize::Auto),
            Raw::Str(s) => Err(serde::de::Error::custom(format!(
                "fft_size muss \"auto\" oder eine Zahl sein, nicht \"{s}\""
            ))),
        }
    }
}

impl Default for DenoiseSettings {
    fn default() -> Self {
        DenoiseSettings {
            enabled: true,
            engine: DenoiseEngine::Ai,
            ai_reduction_db: 60.0,
            ai_mode: AiMode::Smooth,
            gain_rule: GainRuleSetting::WienerDd,
            reduction_db: 12.0,
            oversubtraction: 1.3,
            floor: 0.05,
            release_ms: 40.0,
            freq_smooth_oct: 0.0,
            fft_size: FftSize::Auto,
            stereo_link: false,
            profile: ProfileSettings::default(),
        }
    }
}

impl Default for ProfileSettings {
    fn default() -> Self {
        ProfileSettings {
            min_duration_s: 0.3,
            target_duration_s: 2.0,
            statistic: StatisticSetting::Trimmed,
            min_confidence: 0.4,
        }
    }
}

/// Enthallung (De-Reverb): unterdrückt den späten Nachhall des Raumes.
///
/// Im Modus `auto` erkennt die Analyse die Nachhallzeit (T60) aus den
/// Sprachausklängen und regelt die Stärke über die Zeit: trockenes Material
/// bleibt unberührt, hallige Stellen werden bearbeitet, Raumwechsel werden
/// nachgeführt. Im Modus `always` gilt die Stärke durchgehend.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DereverbSettings {
    pub enabled: bool,
    pub mode: DereverbMode,
    pub preset: DereverbPreset,
    /// Stärke 0–1,3 (0–130 %); über 1 wird überschossen.
    pub amount: f64,
    /// Feste Nachhallzeit in Sekunden; 0 = aus der Aufnahme erkennen.
    pub t60_s: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DereverbMode {
    /// Die Analyse entscheidet über Einsatz und Stärke.
    Auto,
    /// Durchgehend mit der eingestellten Stärke.
    Always,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DereverbPreset {
    Mild,
    Medium,
    Strong,
}

impl Default for DereverbSettings {
    fn default() -> Self {
        DereverbSettings {
            // Wie jede neue Stufe zunächst Opt-in: bestehende Ergebnisse bleiben gleich.
            enabled: false,
            mode: DereverbMode::Auto,
            preset: DereverbPreset::Medium,
            amount: 1.0,
            t60_s: 0.0,
        }
    }
}

/// Adaptiver Leveler (gleicht unterschiedlich laute Sprecher/Phrasen an).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LevelerSettings {
    pub enabled: bool,
    /// 0–1 (0 = keine Wirkung, 1 = volle Angleichung an den Referenzpegel).
    pub strength: f64,
    pub max_boost_db: f64,
    pub max_cut_db: f64,
    /// Obergrenze des Gains in langen Pausen (≥ 2 s).
    pub pause_max_boost_db: f64,
    /// Maximale Gain-Änderung innerhalb einer Phrase.
    pub slew_db_per_s: f64,
}

impl Default for LevelerSettings {
    fn default() -> Self {
        LevelerSettings {
            enabled: true,
            // 100 % = Sprecher gleich laut. Nur das Preset „podcast-punchy“ korrigiert
            // bewusst über (130 %, Abstandstest 2026-11-27) und gleicht wechselnden
            // Mikrofonabstand (1 m ↔ 5 cm) voll aus.
            strength: 1.0,
            max_boost_db: 20.0,
            max_cut_db: 10.0,
            pause_max_boost_db: 0.0,
            slew_db_per_s: 2.0,
        }
    }
}

impl LevelerSettings {
    /// Wirkt der Leveler überhaupt? (`strength = 0` ⇒ bitidentisch zum Bypass.)
    pub fn active(&self) -> bool {
        self.enabled && self.strength > 0.0
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LoudnessSettings {
    pub enabled: bool,
    /// Ziel-Lautheit in LUFS.
    pub target_lufs: f64,
    /// Jede Datei einzeln oder ein gemeinsamer Gain für alle (Album).
    pub mode: LoudnessMode,
    /// Was gemessen und auf das Ziel gebracht wird.
    pub measure: LoudnessMeasure,
    /// Ziel bei `measure = rms` in dBFS (ACX/Audible: −23 bis −18).
    pub target_rms_dbfs: f64,
    /// Mono-Datei so messen, als käme sie aus zwei Lautsprechern (−3 LU
    /// gegenüber der Mono-Messung nach BS.1770). Nur bei Mono-Ausgabe.
    pub dual_mono: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LoudnessMeasure {
    /// Integrierte Lautheit (EBU R128, ITU-R BS.1770-4) über die ganze Datei.
    Integrated,
    /// Integrierte Lautheit nur über Sprachabschnitte (Musik, Geräusche und
    /// Pausen zählen nicht).
    Dialog,
    /// Ungewichteter Effektivwert über die ganze Datei in dBFS (ACX/Audible).
    Rms,
}

impl LoudnessSettings {
    /// Das Ziel des Messwerts (LUFS bzw. bei RMS dBFS) für `channels`
    /// Ausgabekanäle. Dual-Mono senkt das Ziel der Mono-Messung um 3,01 LU.
    pub fn target(&self, channels: usize) -> f64 {
        match self.measure {
            LoudnessMeasure::Rms => self.target_rms_dbfs,
            _ if self.dual_mono && channels == 1 => self.target_lufs - DUAL_MONO_OFFSET_LU,
            _ => self.target_lufs,
        }
    }
}

/// 10·log10(2): Leistungsverdopplung beim Abspielen über zwei Lautsprecher.
pub const DUAL_MONO_OFFSET_LU: f64 = 3.010_299_956_639_812;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LoudnessMode {
    /// Jede Datei trifft das Ziel.
    PerFile,
    /// Ein gemeinsamer Gain; die Album-Lautheit trifft das Ziel, relative
    /// Unterschiede zwischen den Dateien bleiben erhalten.
    Album,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LimiterSettings {
    pub enabled: bool,
    pub ceiling_dbtp: f64,
    /// Obergrenze automatisch nach Ausgabeformat wählen (statt `ceiling_dbtp`).
    pub ceiling_auto: bool,
    pub lookahead_ms: f64,
    pub release_ms: f64,
    /// Oversampling der True-Peak-Detektion (mindestens 4).
    pub oversampling: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BitDepth {
    /// Wie die Eingabe (32-bit int wird zu 24-bit).
    Same,
    #[serde(rename = "16")]
    I16,
    #[serde(rename = "24")]
    I24,
    #[serde(rename = "32f")]
    F32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DitherMode {
    /// TPDF bei 16 bit, sonst aus.
    Auto,
    On,
    Off,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct OutputSettings {
    pub format: OutputFormat,
    /// Bitrate verlustbehafteter Formate in kbit/s.
    pub bitrate_kbps: u32,
    /// Stereo vor der Bearbeitung auf Mono mischen.
    pub mono: bool,
    /// Nur WAV und FLAC.
    pub bit_depth: BitDepth,
    pub dither: DitherMode,
}

/// Zulässige Bitraten in kbit/s.
pub const BITRATES: [u32; 7] = [64, 96, 128, 160, 192, 256, 320];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    Wav,
    Flac,
    Mp3,
    /// AAC in M4A (braucht `ffmpeg`).
    M4a,
    /// Opus in Ogg (eingebaut).
    Opus,
}

impl OutputFormat {
    pub fn extension(self) -> &'static str {
        match self {
            OutputFormat::Wav => "wav",
            OutputFormat::Flac => "flac",
            OutputFormat::Mp3 => "mp3",
            OutputFormat::M4a => "m4a",
            OutputFormat::Opus => "opus",
        }
    }

    /// Verlustbehaftet, also mit Bitrate.
    pub fn is_lossy(self) -> bool {
        matches!(
            self,
            OutputFormat::Mp3 | OutputFormat::M4a | OutputFormat::Opus
        )
    }
}

impl LimiterSettings {
    /// Wirksame Obergrenze in dBTP. „Auto“ wählt nach Ausgabeformat: verlustfrei
    /// −1; verlustbehaftet −1,5 ab 128 kbit/s, darunter −2 (Encoder überschwingen
    /// bei niedrigen Bitraten stärker).
    pub fn ceiling(&self, output: &OutputSettings) -> f64 {
        if !self.ceiling_auto {
            return self.ceiling_dbtp;
        }
        match output.format {
            OutputFormat::Wav | OutputFormat::Flac => -1.0,
            _ if output.bitrate_kbps >= 128 => -1.5,
            _ => -2.0,
        }
    }
}

impl OutputSettings {
    /// Nachträgliche Wandlung der gerenderten WAV-Datei, falls nötig.
    pub fn encoding(&self) -> Option<Encoding> {
        let kbps = self.bitrate_kbps;
        match self.format {
            OutputFormat::Wav => None,
            OutputFormat::Flac => Some(Encoding::Flac),
            OutputFormat::Mp3 => Some(Encoding::Mp3 { kbps }),
            OutputFormat::M4a => Some(Encoding::M4a { kbps }),
            OutputFormat::Opus => Some(Encoding::Opus { kbps }),
        }
    }

    /// Fehlermeldung, wenn das Format hier nicht erzeugt werden kann.
    pub fn check_available(&self) -> std::result::Result<(), String> {
        match self.encoding() {
            Some(e) if e.needs_ffmpeg() && !ffmpeg_available() => Err(format!(
                "Ausgabeformat {} braucht ein installiertes ffmpeg; WAV, FLAC, MP3 und Opus gehen ohne",
                self.format.extension()
            )),
            _ => Ok(()),
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings::preset("podcast-natural").expect("eingebautes Preset")
    }
}

impl Default for LoudnessSettings {
    fn default() -> Self {
        LoudnessSettings {
            enabled: true,
            target_lufs: -16.0,
            mode: LoudnessMode::PerFile,
            measure: LoudnessMeasure::Integrated,
            target_rms_dbfs: -20.0,
            dual_mono: false,
        }
    }
}

impl Default for LimiterSettings {
    fn default() -> Self {
        LimiterSettings {
            enabled: true,
            ceiling_dbtp: -1.0,
            ceiling_auto: false,
            lookahead_ms: 5.0,
            release_ms: 100.0,
            oversampling: 8,
        }
    }
}

impl Default for OutputSettings {
    fn default() -> Self {
        OutputSettings {
            format: OutputFormat::Wav,
            bitrate_kbps: 192,
            mono: false,
            bit_depth: BitDepth::Same,
            dither: DitherMode::Auto,
        }
    }
}

/// Version des Preset-Formats.
pub const PRESET_SCHEMA_VERSION: i64 = 1;

fn merge(base: &mut toml::Table, patch: toml::Table) {
    for (k, v) in patch {
        match (base.get_mut(&k), v) {
            (Some(toml::Value::Table(b)), toml::Value::Table(p)) => merge(b, p),
            (_, v) => {
                base.insert(k, v);
            }
        }
    }
}

/// Namen der eingebauten Presets.
pub const PRESET_NAMES: [&str; 8] = [
    "podcast-natural",
    "podcast-mono",
    "podcast-punchy",
    "broadcast-r128",
    "ai-denoise-only",
    "room-dereverb",
    "video-outdoor",
    "music-live",
];

/// Kurzbeschreibung der eingebauten Presets.
pub fn preset_description(name: &str) -> &'static str {
    match name {
        "podcast-natural" => {
            "Standard für Sprache, −16 LUFS: KI-Rauschminderung, Brummfilter, Hochpass 70 Hz, Leveler 100 %, leichte Kompression. Pausen bleiben natürlich; keine Enthallung, kein De-Esser."
        }
        "podcast-mono" => {
            "Wie podcast-natural, aber −19 LUFS für Mono-Dateien (gleich laut wie Stereo mit −16). Mischt Stereo nicht selbst auf Mono."
        }
        "podcast-punchy" => {
            "Kräftig, −16 LUFS: Pausen fast still (−60 dBFS), Leveler 130 %, Kompressor 60 %, Hochpass 80 Hz. Weniger Raumton, weniger natürlich; keine Enthallung."
        }
        "broadcast-r128" => {
            "Rundfunk, −23 LUFS (EBU R128): gleiche Bearbeitung wie podcast-natural, nur leiser. Keine Pausen-Absenkung, kein De-Esser."
        }
        "ai-denoise-only" => {
            "Nur KI-Rauschminderung und Brummfilter (bei erkanntem Brummen). Ändert Pegel, Dynamik und Klang sonst nicht: kein Leveler, kein Kompressor, keine Normalisierung, kein Hochpass."
        }
        "room-dereverb" => {
            "Wie podcast-natural, dazu automatische Enthallung (mittel) für Wohnung, Büro, halligen Raum. Sprache klingt etwas trockener; nicht für Musik."
        }
        "video-outdoor" => {
            "Handy und draußen, −16 LUFS: Hochpass 90 Hz gegen Wind, KI-Rauschminderung, Leveler 130 %, Kompressor 50 %, De-Esser. Keine Enthallung, keine Pausen-Absenkung."
        }
        "music-live" => {
            "Musik und Live-Mitschnitte, −16 LUFS: nur Hochpass 30 Hz, Normalisierung und Limiter. Keine Rauschreduktion, kein Leveler, kein Kompressor, kein Brummfilter: Klang und Dynamik bleiben."
        }
        _ => "",
    }
}

/// Frühere Namen der eingebauten Presets (bis v0.6): weiterhin gültig, etwa in
/// eigenen Preset-Dateien mit `base = "podcast-stereo"`.
fn canonical_preset_name(name: &str) -> &str {
    match name {
        "podcast-stereo" => "podcast-natural",
        "podcast-kraeftig" => "podcast-punchy",
        "ebu-r128" => "broadcast-r128",
        "ki-rauschminderung" => "ai-denoise-only",
        "raum-enthallt" => "room-dereverb",
        "konzert-musik" => "music-live",
        other => other,
    }
}

impl Settings {
    /// Eingebaute Presets.
    pub fn preset(name: &str) -> Option<Settings> {
        let name = canonical_preset_name(name);
        let target = match name {
            "podcast-natural" | "podcast-punchy" => -16.0,
            "podcast-mono" => -19.0,
            "broadcast-r128" => -23.0,
            "ai-denoise-only" | "room-dereverb" | "video-outdoor" | "music-live" => -16.0,
            _ => return None,
        };
        let mut s = Settings {
            hum: HumSettings::default(),
            highpass: HighpassSettings::default(),
            denoise: DenoiseSettings::default(),
            knock: KnockSettings::default(),
            dereverb: DereverbSettings::default(),
            leveler: LevelerSettings::default(),
            gate: GateSettings::default(),
            compressor: CompressorSettings::default(),
            deesser: DeesserSettings::default(),
            loudness: LoudnessSettings {
                target_lufs: target,
                ..LoudnessSettings::default()
            },
            limiter: LimiterSettings::default(),
            output: OutputSettings::default(),
        };
        if name == "podcast-punchy" {
            // PLAN 4.5, Spalte „Kräftig“.
            s.highpass.frequency_hz = 80.0;
            s.knock.reduction_db = 20.0;
            s.denoise.reduction_db = 15.0;
            s.compressor.amount = 0.6;
            s.gate.enabled = true;
            s.gate.floor_dbfs = -60.0;
            // Überkorrigierend: gleicht auch starke Abstandswechsel (1 m ↔ 5 cm) aus.
            s.leveler.strength = 1.3;
        }
        if name == "room-dereverb" {
            // Automatisch: trockene Stellen bleiben unberührt (Szenarientest 2026-12-11:
            // Hallfahne −13 dB bei mittlerer Stufe, Sprachspektrum ±2,4 dB).
            s.dereverb.enabled = true;
            s.dereverb.mode = DereverbMode::Auto;
            s.dereverb.preset = DereverbPreset::Medium;
        }
        if name == "video-outdoor" {
            // Wind und Rumpeln (höherer Hochpass), Abstandswechsel (130 % Leveler),
            // harte Handy-Mikrofone (De-Esser).
            s.highpass.frequency_hz = 90.0;
            s.knock.reduction_db = 20.0;
            s.leveler.strength = 1.3;
            s.compressor.amount = 0.5;
            s.deesser.enabled = true;
        }
        if name == "music-live" {
            // Szenarientest 2026-12-11: Rauschreduktion, Leveler und Kompressor
            // verbiegen Musik (Spektrum bis 17 dB, Lautheitsumfang 12 → 22 LU).
            // Brummfilter aus: Basstöne bei 50/100/150 Hz sind kein Brummen.
            s.hum.enabled = false;
            s.highpass.frequency_hz = 30.0;
            s.denoise.enabled = false;
            s.knock.enabled = false;
            s.dereverb.enabled = false;
            s.leveler.enabled = false;
            s.gate.enabled = false;
            s.compressor.enabled = false;
            s.deesser.enabled = false;
        }
        if name == "ai-denoise-only" {
            // Nur die KI (und der Brummfilter, der nur bei erkanntem Brummen wirkt):
            // keine Veränderung von Pegel, Dynamik oder Klang außer dem Rauschen.
            s.denoise.enabled = true;
            s.denoise.engine = DenoiseEngine::Ai;
            s.highpass.enabled = false;
            s.knock.enabled = false;
            s.leveler.enabled = false;
            s.gate.enabled = false;
            s.compressor.enabled = false;
            s.deesser.enabled = false;
            s.loudness.enabled = false;
        }
        Some(s)
    }

    /// Preset-Datei (TOML) laden und schichten: eingebautes Basis-Preset
    /// (`base`, Default `podcast-natural`) ← Werte aus der Datei. Die Datei darf
    /// unvollständig sein; unbekannte Schlüssel sind ein Fehler.
    ///
    /// Metadaten auf oberster Ebene: `schema_version` (muss 1 sein), `name`, `base`.
    pub fn from_preset_toml(text: &str) -> std::result::Result<Settings, String> {
        let mut table: toml::Table = toml::from_str(text).map_err(|e| e.to_string())?;
        match table.remove("schema_version") {
            None => {}
            Some(toml::Value::Integer(v)) if v == PRESET_SCHEMA_VERSION => {}
            Some(v) => {
                return Err(format!(
                    "schema_version = {v} wird nicht unterstützt (erwartet {PRESET_SCHEMA_VERSION})"
                ));
            }
        }
        match table.remove("name") {
            None | Some(toml::Value::String(_)) => {}
            Some(_) => return Err("name muss ein Text sein".into()),
        }
        let base = match table.remove("base") {
            None => "podcast-natural".to_string(),
            Some(toml::Value::String(b)) => b,
            Some(_) => return Err("base muss ein Text sein".into()),
        };
        let base = Settings::preset(&base).ok_or_else(|| {
            format!(
                "base = \"{base}\": unbekanntes Preset (eingebaut: {})",
                PRESET_NAMES.join(", ")
            )
        })?;
        base.layered(table)
    }

    /// Einzelnen Wert überschreiben, z. B. `denoise.reduction_db=15` oder
    /// `loudness.mode=album`. Der Wert ist ein TOML-Wert; ohne Anführungszeichen
    /// wird er als Text genommen, wenn er sonst nicht lesbar ist.
    pub fn apply_override(&mut self, assignment: &str) -> std::result::Result<(), String> {
        let (key, value) = assignment
            .split_once('=')
            .ok_or_else(|| format!("„{assignment}“: erwartet SCHLÜSSEL=WERT"))?;
        let key = key.trim();
        let value = value.trim();
        if key.is_empty() || key.split('.').any(str::is_empty) {
            return Err(format!("„{assignment}“: ungültiger Schlüssel"));
        }
        let parsed = toml::from_str::<toml::Table>(&format!("v = {value}"))
            .ok()
            .and_then(|mut t| t.remove("v"))
            .unwrap_or_else(|| toml::Value::String(value.to_string()));
        let mut patch = toml::Table::new();
        let parts: Vec<&str> = key.split('.').collect();
        let mut cur = &mut patch;
        for p in &parts[..parts.len() - 1] {
            cur = cur
                .entry(p.to_string())
                .or_insert_with(|| toml::Value::Table(toml::Table::new()))
                .as_table_mut()
                .expect("Tabelle");
        }
        cur.insert(parts[parts.len() - 1].to_string(), parsed);
        *self = self
            .layered(patch)
            .map_err(|e| format!("--set {assignment}: {e}"))?;
        Ok(())
    }

    /// Als vollständige Preset-Datei ausgeben (Vorlage für eigene Presets).
    pub fn to_preset_toml(&self, name: &str) -> String {
        let body = toml::to_string_pretty(self).expect("Settings sind serialisierbar");
        format!(
            "schema_version = {PRESET_SCHEMA_VERSION}\nname = {}\n\n{body}",
            toml::Value::String(name.to_string())
        )
    }

    /// `patch` rekursiv über diese Einstellungen legen.
    pub(crate) fn layered(&self, patch: toml::Table) -> std::result::Result<Settings, String> {
        let mut base = toml::Table::try_from(self).map_err(|e| e.to_string())?;
        merge(&mut base, patch);
        toml::Value::Table(base)
            .try_into()
            .map_err(|e: toml::de::Error| e.message().to_string())
    }

    /// Prüft Wertebereiche. Gibt eine Fehlermeldung für den Anwender zurück.
    pub fn validate(&self) -> std::result::Result<(), String> {
        if !(0.5..=10.0).contains(&self.hum.bandwidth_hz) {
            return Err("hum.bandwidth_hz muss zwischen 0,5 und 10 Hz liegen".into());
        }
        let h = &self.highpass;
        if !(20.0..=200.0).contains(&h.frequency_hz) {
            return Err("highpass.frequency_hz muss zwischen 20 und 200 Hz liegen".into());
        }
        let k = &self.knock;
        if !(-30.0..=-5.0).contains(&k.max_speech_to_low_db) {
            return Err("knock.max_speech_to_low_db muss zwischen −30 und −5 dB liegen".into());
        }
        if !(0.0..=40.0).contains(&k.reduction_db) {
            return Err("knock.reduction_db muss zwischen 0 und 40 dB liegen".into());
        }
        let g = &self.gate;
        if !(-90.0..=-30.0).contains(&g.floor_dbfs) {
            return Err("gate.floor_dbfs muss zwischen −90 und −30 dBFS liegen".into());
        }
        if !(0.0..=60.0).contains(&g.max_attenuation_db) {
            return Err("gate.max_attenuation_db muss zwischen 0 und 60 dB liegen".into());
        }
        if !(100.0..=2000.0).contains(&g.min_pause_ms)
            || !(0.0..=500.0).contains(&g.hold_ms)
            || !(0.0..=200.0).contains(&g.pre_open_ms)
            || !(10.0..=1000.0).contains(&g.fade_out_ms)
            || !(10.0..=500.0).contains(&g.fade_in_ms)
        {
            return Err(
                "gate: min_pause_ms 100–2000, hold_ms 0–500, pre_open_ms 0–200, fade_out_ms 10–1000, fade_in_ms 10–500"
                    .into(),
            );
        }
        let c = &self.compressor;
        if !(0.0..=1.0).contains(&c.amount) {
            return Err("compressor.amount muss zwischen 0 und 1 liegen (0–100 %)".into());
        }
        if !(0.0..=20.0).contains(&c.threshold_above_ref_db) {
            return Err(
                "compressor.threshold_above_ref_db muss zwischen 0 und 20 dB liegen".into(),
            );
        }
        if !(0.5..=50.0).contains(&c.attack_ms) || !(20.0..=1000.0).contains(&c.release_ms) {
            return Err("compressor: attack_ms 0,5–50, release_ms 20–1000".into());
        }
        let e = &self.deesser;
        if !(4000.0..=10000.0).contains(&e.frequency_hz) {
            return Err("deesser.frequency_hz muss zwischen 4000 und 10000 Hz liegen".into());
        }
        if !(-20.0..=0.0).contains(&e.threshold_db) {
            return Err("deesser.threshold_db muss zwischen −20 und 0 dB liegen".into());
        }
        if !(0.0..=12.0).contains(&e.max_reduction_db) {
            return Err("deesser.max_reduction_db muss zwischen 0 und 12 dB liegen".into());
        }
        let d = &self.denoise;
        if !(6.0..=100.0).contains(&d.ai_reduction_db) {
            return Err("denoise.ai_reduction_db muss zwischen 6 und 100 dB liegen".into());
        }
        if !(0.0..=40.0).contains(&d.reduction_db) {
            return Err("denoise.reduction_db muss zwischen 0 und 40 dB liegen".into());
        }
        if !(0.5..=4.0).contains(&d.oversubtraction) {
            return Err("denoise.oversubtraction muss zwischen 0,5 und 4 liegen".into());
        }
        if !(0.0..=1.0).contains(&d.floor) {
            return Err("denoise.floor muss zwischen 0 und 1 liegen".into());
        }
        if !(0.0..=1000.0).contains(&d.release_ms) {
            return Err("denoise.release_ms muss zwischen 0 und 1000 ms liegen".into());
        }
        if !(0.0..=1.0).contains(&d.freq_smooth_oct) {
            return Err("denoise.freq_smooth_oct muss zwischen 0 und 1 Oktave liegen".into());
        }
        if let FftSize::Fixed(n) = d.fft_size
            && (!n.is_power_of_two() || !(512..=8192).contains(&n))
        {
            return Err(format!(
                "denoise.fft_size = {n}: erlaubt sind \"auto\" oder 512, 1024, 2048, 4096, 8192"
            ));
        }
        let pr = &d.profile;
        if !(0.1..=60.0).contains(&pr.min_duration_s)
            || !(0.1..=60.0).contains(&pr.target_duration_s)
            || pr.target_duration_s < pr.min_duration_s
        {
            return Err(
                "denoise.profile: min_duration_s und target_duration_s 0,1–60 s, Mindestdauer ≤ Zieldauer"
                    .into(),
            );
        }
        if !(0.0..=1.0).contains(&pr.min_confidence) {
            return Err("denoise.profile.min_confidence muss zwischen 0 und 1 liegen".into());
        }
        let r = &self.dereverb;
        if !(0.0..=1.3).contains(&r.amount) {
            return Err("dereverb.amount muss zwischen 0 und 1,3 liegen (0–130 %)".into());
        }
        if r.t60_s != 0.0 && !(0.1..=3.0).contains(&r.t60_s) {
            return Err("dereverb.t60_s muss 0 (automatisch) oder 0,1–3 s sein".into());
        }
        let v = &self.leveler;
        if !(0.0..=1.3).contains(&v.strength) {
            return Err("leveler.strength muss zwischen 0 und 1,3 liegen (0–130 %)".into());
        }
        if !(0.0..=20.0).contains(&v.max_boost_db) || !(0.0..=20.0).contains(&v.max_cut_db) {
            return Err(
                "leveler.max_boost_db und max_cut_db müssen zwischen 0 und 20 dB liegen".into(),
            );
        }
        if !(-10.0..=10.0).contains(&v.pause_max_boost_db) {
            return Err("leveler.pause_max_boost_db muss zwischen −10 und +10 dB liegen".into());
        }
        if !(0.5..=10.0).contains(&v.slew_db_per_s) {
            return Err("leveler.slew_db_per_s muss zwischen 0,5 und 10 dB/s liegen".into());
        }
        let l = &self.loudness;
        if !(-70.0..=-5.0).contains(&l.target_lufs) {
            return Err(format!(
                "loudness.target_lufs = {} liegt außerhalb von −70 … −5 LUFS",
                l.target_lufs
            ));
        }
        if !(-40.0..=-5.0).contains(&l.target_rms_dbfs) {
            return Err(format!(
                "loudness.target_rms_dbfs = {} liegt außerhalb von −40 … −5 dBFS",
                l.target_rms_dbfs
            ));
        }
        if !BITRATES.contains(&self.output.bitrate_kbps) {
            return Err("output.bitrate_kbps: 64, 96, 128, 160, 192, 256 oder 320".into());
        }
        let m = &self.limiter;
        if !(-20.0..=0.0).contains(&m.ceiling_dbtp) {
            return Err(format!(
                "limiter.ceiling_dbtp = {} liegt außerhalb von −20 … 0 dBTP",
                m.ceiling_dbtp
            ));
        }
        if !(0.5..=50.0).contains(&m.lookahead_ms) {
            return Err("limiter.lookahead_ms muss zwischen 0,5 und 50 ms liegen".into());
        }
        if !(1.0..=2000.0).contains(&m.release_ms) {
            return Err("limiter.release_ms muss zwischen 1 und 2000 ms liegen".into());
        }
        if ![4, 8, 16].contains(&m.oversampling) {
            return Err("limiter.oversampling muss 4, 8 oder 16 sein".into());
        }
        Ok(())
    }
}

impl Settings {
    /// Läuft die KI-Rauschminderung (statt der spektralen)?
    pub fn ai_denoise(&self) -> bool {
        self.denoise.enabled && self.denoise.engine == DenoiseEngine::Ai
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_exist_and_validate() {
        for name in PRESET_NAMES {
            let s = Settings::preset(name).unwrap();
            s.validate().unwrap();
        }
        assert_eq!(
            Settings::preset("broadcast-r128")
                .unwrap()
                .loudness
                .target_lufs,
            -23.0
        );
    }

    #[test]
    fn leveler_is_100_percent_except_in_the_punchy_preset() {
        for name in PRESET_NAMES {
            let s = Settings::preset(name).unwrap();
            if name == "music-live" || name == "ai-denoise-only" {
                assert!(!s.leveler.active(), "{name}");
                continue;
            }
            let want = if matches!(name, "podcast-punchy" | "video-outdoor") {
                1.3
            } else {
                1.0
            };
            assert_eq!(s.leveler.strength, want, "{name}");
        }
    }

    #[test]
    fn former_german_names_still_work() {
        for (old, new) in [
            ("podcast-stereo", "podcast-natural"),
            ("podcast-kraeftig", "podcast-punchy"),
            ("ebu-r128", "broadcast-r128"),
            ("ki-rauschminderung", "ai-denoise-only"),
            ("raum-enthallt", "room-dereverb"),
            ("konzert-musik", "music-live"),
        ] {
            assert_eq!(Settings::preset(old), Settings::preset(new), "{old}");
            assert!(!PRESET_NAMES.contains(&old));
        }
        let s = Settings::from_preset_toml("base = \"ebu-r128\"\n").unwrap();
        assert_eq!(s.loudness.target_lufs, -23.0);
    }

    #[test]
    fn every_preset_has_a_description_saying_what_it_does_not() {
        for name in PRESET_NAMES {
            let d = preset_description(name);
            assert!(d.len() > 60, "{name}");
        }
    }

    #[test]
    fn use_case_presets_do_what_their_name_says() {
        let room = Settings::preset("room-dereverb").unwrap();
        assert!(room.dereverb.enabled && room.dereverb.mode == DereverbMode::Auto);
        let video = Settings::preset("video-outdoor").unwrap();
        assert!(video.deesser.enabled && video.highpass.frequency_hz >= 90.0);
        let music = Settings::preset("music-live").unwrap();
        assert!(!music.denoise.enabled && !music.ai_denoise());
        assert!(!music.leveler.active() && !music.compressor.active() && !music.gate.enabled);
        assert!(!music.deesser.enabled && !music.dereverb.enabled && !music.knock.enabled);
        assert!(music.limiter.enabled && music.loudness.enabled);
    }

    #[test]
    fn ai_only_preset_changes_nothing_but_noise() {
        let s = Settings::preset("ai-denoise-only").unwrap();
        assert!(s.ai_denoise());
        assert!(!s.leveler.active());
        assert!(!s.compressor.enabled && !s.gate.enabled && !s.deesser.enabled);
        assert!(!s.highpass.enabled && !s.knock.enabled && !s.loudness.enabled);
    }

    #[test]
    fn toml_partial_and_unknown_keys() {
        let s: Settings =
            toml::from_str("[loudness]\ntarget_lufs = -19.0\n[output]\nbit_depth = \"32f\"\n")
                .unwrap();
        assert_eq!(s.loudness.target_lufs, -19.0);
        assert_eq!(s.output.bit_depth, BitDepth::F32);
        assert_eq!(s.limiter, LimiterSettings::default());

        let err = toml::from_str::<Settings>("[loudness]\ntarget_lfus = -19.0\n");
        assert!(err.is_err());
    }

    #[test]
    fn preset_layering() {
        // Basis broadcast-r128, nur zwei Werte geändert; der Rest kommt vom Basis-Preset.
        let s = Settings::from_preset_toml(
            "schema_version = 1\nname = \"funk\"\nbase = \"broadcast-r128\"\n\
             [denoise]\nreduction_db = 18.0\n[leveler]\nstrength = 0.3\n",
        )
        .unwrap();
        let mut expected = Settings::preset("broadcast-r128").unwrap();
        expected.denoise.reduction_db = 18.0;
        expected.leveler.strength = 0.3;
        assert_eq!(s, expected);

        // Ohne base: podcast-natural.
        let s = Settings::from_preset_toml("[loudness]\nmode = \"album\"\n").unwrap();
        assert_eq!(s.loudness.mode, LoudnessMode::Album);
        assert_eq!(s.loudness.target_lufs, -16.0);

        // Danach --set: überschreibt Datei-Werte, Rest bleibt.
        let mut s = Settings::from_preset_toml("[denoise]\nreduction_db = 18.0\n").unwrap();
        s.apply_override("denoise.reduction_db=9").unwrap();
        s.apply_override("loudness.mode = album").unwrap();
        s.apply_override("output.bit_depth=\"24\"").unwrap();
        s.apply_override("denoise.profile.statistic=median")
            .unwrap();
        assert_eq!(s.denoise.reduction_db, 9.0);
        assert_eq!(s.loudness.mode, LoudnessMode::Album);
        assert_eq!(s.output.bit_depth, BitDepth::I24);
        assert_eq!(s.denoise.profile.statistic, StatisticSetting::Median);
        assert_eq!(s.leveler, LevelerSettings::default());

        // Ausgabe von `preset show` lässt sich wieder laden.
        let text = Settings::preset("podcast-mono")
            .unwrap()
            .to_preset_toml("podcast-mono");
        assert_eq!(
            Settings::from_preset_toml(&text).unwrap(),
            Settings::preset("podcast-mono").unwrap()
        );
    }

    #[test]
    fn preset_errors() {
        let err = |t: &str| Settings::from_preset_toml(t).unwrap_err();
        assert!(err("[denoise]\nreduction_dB = 3.0\n").contains("reduction_dB"));
        assert!(err("[denose]\nenabled = false\n").contains("denose"));
        assert!(err("tempo = 3\n").contains("tempo"));
        assert!(err("schema_version = 2\n").contains("schema_version"));
        assert!(err("base = \"radio\"\n").contains("radio"));
        assert!(Settings::from_preset_toml("[loudness]\ntarget_lufs = \"laut\"\n").is_err());

        let mut s = Settings::default();
        let before = s.clone();
        assert!(
            s.apply_override("denoise.reduktion=3")
                .unwrap_err()
                .contains("reduktion")
        );
        assert!(s.apply_override("loudness.mode=radio").is_err());
        assert!(s.apply_override("limiter.ceiling_dbtp").is_err());
        assert!(s.apply_override("limiter..x=1").is_err());
        assert!(s.apply_override("denoise=3").is_err());
        assert_eq!(s, before, "fehlgeschlagenes --set ändert nichts");
    }

    #[test]
    fn denoise_settings_toml() {
        let s: Settings = toml::from_str(
            "[denoise]\ngain_rule = \"subtract\"\nfft_size = 1024\n[denoise.profile]\nstatistic = \"median\"\n",
        )
        .unwrap();
        assert_eq!(s.denoise.gain_rule, GainRuleSetting::Subtract);
        assert_eq!(s.denoise.fft_size, FftSize::Fixed(1024));
        assert_eq!(s.denoise.profile.statistic, StatisticSetting::Median);
        s.validate().unwrap();
        let back: Settings =
            toml::from_str(&toml::to_string(&Settings::default()).unwrap()).unwrap();
        assert_eq!(back, Settings::default());
        let bad: Settings = toml::from_str("[leveler]\nstrength = 1.5\n").unwrap();
        assert!(bad.validate().is_err());
        let bad: Settings = toml::from_str("[denoise]\nfft_size = 1000\n").unwrap();
        assert!(bad.validate().is_err());
        assert!(toml::from_str::<Settings>("[denoise]\nfft_size = \"gross\"\n").is_err());
    }
}
