use serde::Serialize;
use std::path::PathBuf;
use tiu_audio_leveler_analysis::{Confidence, LevelerStats, LoudnessStats, ProfileSource};

#[derive(Debug, Clone, Serialize)]
pub struct InputInfo {
    pub sample_rate: u32,
    pub channels: u16,
    pub format: String,
    pub frames: u64,
    pub duration_s: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct OutputInfo {
    pub path: PathBuf,
    pub format: String,
    /// Beim Quantisieren begrenzte Samples (soll 0 sein).
    pub clipped_samples: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LimiterReport {
    pub max_gain_reduction_db: f64,
    /// Anteil der Zeit, in der der Limiter eingreift (0–1).
    pub limited_fraction: f64,
}

/// KI-Rauschminderung (DeepFilterNet3).
#[derive(Debug, Clone, Serialize)]
pub struct AiDenoiseReport {
    pub model: String,
    pub max_reduction_db: f64,
    /// Auf 48 kHz gewandelt (und zurück), weil das Modell nur 48 kHz kann.
    pub resampled: bool,
    /// Rechenzeit der KI-Stufe in Sekunden.
    pub elapsed_s: f64,
}

/// Rauschreduktion: Profil und Wirkung.
#[derive(Debug, Clone, Serialize)]
pub struct DenoiseReport {
    /// Grund, falls die Rauschreduktion nicht angewendet wurde.
    pub skipped: Option<String>,
    pub profile_source: Option<ProfileSource>,
    /// Konfidenz des automatisch gesuchten Profils (0–1).
    pub confidence: Option<f64>,
    pub confidence_detail: Option<Confidence>,
    /// Menge des Pausenmaterials, aus dem das Profil stammt.
    pub profile_duration_s: f64,
    pub pauses_used: usize,
    /// Rauschpegel laut Profil (RMS, unbewertet).
    pub noise_level_dbfs: Option<f64>,
    /// Anteil der als Sprache erkannten Frames.
    pub speech_fraction: f64,
    pub fft_size: usize,
    pub gain_rule: String,
    pub reduction_db: f64,
    /// Gemessener Pegel in Pausen vor/nach der Rauschreduktion (dBFS).
    pub pause_level_in_dbfs: Option<f64>,
    pub pause_level_out_dbfs: Option<f64>,
    /// Mittlere Absenkung in Pausen bzw. in Sprache (dB, negativ).
    pub attenuation_pauses_db: Option<f64>,
    pub attenuation_speech_db: Option<f64>,
    pub delta_path: Option<PathBuf>,
    pub profile_saved: Option<PathBuf>,
}

/// Eingriff des Brummfilters.
#[derive(Debug, Clone, Serialize)]
pub struct HumReport {
    /// Netzfrequenz: 50 oder 60.
    pub base_hz: u32,
    /// Gemessene Grundfrequenz.
    pub fundamental_hz: f64,
    /// Frequenzen der Kerbfilter.
    pub frequencies_hz: Vec<f64>,
    /// Größter gemessener Überstand über dem Umfeld.
    pub prominence_db: f64,
}

/// Eine Messstelle der Synchronitätsprüfung.
#[derive(Debug, Clone, Serialize)]
pub struct SyncPoint {
    /// Stelle in der Datei (Sekunden).
    pub at_s: f64,
    /// Versatz der fertigen Datei gegenüber dem Render in Samples
    /// (nur bei gleicher Samplerate), positiv = Ton später.
    pub offset_samples: Option<f64>,
    /// Derselbe Versatz in Millisekunden.
    pub offset_ms: f64,
}

/// Ergebnis der Prüfung nach dem Export: Liegt die fertige Datei zeitlich auf
/// dem Render? Nur bei Formaten mit Encoder (FLAC, MP3, M4A, Opus).
#[derive(Debug, Clone, Serialize)]
pub struct SyncReport {
    /// `waveform` (gleiche Samplerate, Samples genau) oder `envelope`
    /// (geänderte Samplerate, etwa 0,1 ms genau).
    pub method: String,
    /// Gemessene Stellen; leer, wenn die Datei zu kurz oder zu leise war.
    pub points: Vec<SyncPoint>,
    /// Größter Betrag des Versatzes in Millisekunden.
    pub max_offset_ms: Option<f64>,
    /// Längenabweichung in Frames der fertigen Datei (positiv = länger).
    pub length_diff_samples: f64,
    /// Kein Befund: Versatz und Länge innerhalb der Toleranz.
    pub ok: bool,
}

impl SyncReport {
    /// Einzeiler für Kommandozeile und App.
    pub fn summary(&self, english: bool) -> String {
        let t = |de: &str, en: &str| if english { en } else { de }.to_string();
        if self.points.is_empty() {
            return t(
                "Synchronitätsprüfung: nicht messbar (Datei zu kurz oder zu leise)",
                "Sync check: not measurable (file too short or too quiet)",
            );
        }
        let precise = self.method == "waveform";
        let worst = if precise {
            let samples = self
                .points
                .iter()
                .filter_map(|p| p.offset_samples)
                .fold(0.0f64, |m, v| m.max(v.abs()));
            format!("{samples:.1} {}", t("Samples", "samples"))
        } else {
            format!("{:.2} ms", self.max_offset_ms.unwrap_or(0.0))
        };
        let result = if self.ok {
            t("kein Drift", "no drift")
        } else {
            t("ABWEICHUNG", "DEVIATION")
        };
        let method = if precise {
            t("Wellenform", "waveform")
        } else {
            t("Hüllkurve", "envelope")
        };
        format!(
            "{} ({method}, {} {}): {} {worst}, {} {:+.0} {} – {result}",
            t("Synchronitätsprüfung", "Sync check"),
            self.points.len(),
            t("Stellen", "points"),
            t("größte Abweichung", "largest offset"),
            t("Länge", "length"),
            self.length_diff_samples,
            t("Samples", "samples"),
        )
    }
}

/// Bericht für eine Datei. Felder, die ein Durchgang nicht ermittelt, sind `None`.
#[derive(Debug, Clone, Serialize)]
pub struct FileReport {
    pub input_path: PathBuf,
    pub input: InputInfo,
    pub loudness_in: LoudnessStats,
    /// Folgen von ≥ 3 Samples an der Vollaussteuerung in der Eingabe.
    pub input_clip_runs: u64,
    /// Gleichspannungsanteil je Kanal in dBFS (nur gemeldet, wenn > −50 dBFS).
    pub dc_offset_dbfs: Vec<Option<f64>>,
    /// Gefiltertes Netzbrummen, falls der Brummfilter eingegriffen hat.
    pub hum: Option<HumReport>,
    /// Prüfung der fertigen Datei gegen den Render (nur mit Encoder).
    pub sync_check: Option<SyncReport>,
    /// Grenzfrequenz des Hochpasses (Hz), falls aktiv.
    pub highpass_hz: Option<f64>,
    pub denoise: Option<DenoiseReport>,
    /// KI-Rauschminderung, wenn das Verfahren „ai“ gewählt ist.
    pub ai_denoise: Option<AiDenoiseReport>,
    pub knock: Option<KnockReport>,
    pub dereverb: Option<DereverbReport>,
    pub leveler: Option<LevelerStats>,
    pub gate: Option<GateReport>,
    pub compressor: Option<CompressorReport>,
    pub deesser: Option<DeesserReport>,
    /// Messwert und Ziel der Normalisierung.
    pub normalization: Option<NormalizationReport>,
    /// Aus der WAV-Eingabe übernommene Broadcast-Chunks.
    pub broadcast: Option<BroadcastReport>,
    /// Angewendeter Normalisierungs-Gain (inklusive Korrektur).
    pub normalization_gain_db: Option<f64>,
    /// Zusätzlicher Gain der Korrekturiteration, falls eine nötig war.
    pub loudness_correction_db: Option<f64>,
    pub limiter: Option<LimiterReport>,
    pub output: Option<OutputInfo>,
    pub loudness_out: Option<LoudnessStats>,
    pub warnings: Vec<String>,
    pub elapsed_s: f64,
    /// Audiodauer / Rechenzeit.
    pub realtime_factor: f64,
}

/// Album-Modus: gemeinsamer Gain und Album-Lautheit.
#[derive(Debug, Clone, Serialize)]
pub struct AlbumReport {
    /// Anzahl der Dateien, die in die Album-Lautheit eingehen.
    pub files: usize,
    /// Gemeinsame Lautheit nach Rauschreduktion und Leveler, vor dem Gain.
    pub loudness_before_gain_lufs: Option<f64>,
    /// Für alle Dateien gleicher Normalisierungs-Gain (inklusive Korrektur).
    pub gain_db: Option<f64>,
    pub loudness_correction_db: Option<f64>,
    /// Gemeinsame Lautheit der Ausgabe.
    pub loudness_out_lufs: Option<f64>,
    pub warnings: Vec<String>,
}

/// Störgeräusche (Griffgeräusche, Knackser): erkannt und abgesenkt.
#[derive(Debug, Clone, Serialize)]
pub struct KnockReport {
    pub regions: usize,
    pub duration_s: f64,
    /// Absenkung der Tiefen in diesen Bereichen (0 = nur erkannt).
    pub reduction_db: f64,
}

/// Pausen-Absenkung (Noisefloor-Regler).
#[derive(Debug, Clone, Serialize)]
pub struct GateReport {
    pub floor_dbfs: f64,
    /// Pausenpegel in der Ausgabe ohne Pausen-Absenkung (dBFS).
    pub pause_level_dbfs: Option<f64>,
    /// Angewendete Absenkung (dB, ≥ 0).
    pub attenuation_db: f64,
    /// Anteil der Zeit mit Absenkung (0–1).
    pub gated_fraction: f64,
}

/// Erhaltene Broadcast-Chunks einer WAV-Datei (BWF, iXML, Cue-Marker).
#[derive(Debug, Clone, Serialize)]
pub struct BroadcastReport {
    /// z. B. `bext`, `iXML`, `cue`, `LIST/adtl`.
    pub chunks: Vec<String>,
    pub cue_points: u32,
    /// Lautheitsfelder des `bext`-Chunks (Version 2) mit den Werten der Ausgabe überschrieben.
    pub bext_loudness_updated: bool,
}

/// Messwert der Normalisierung: LUFS (`integrated`, `dialog`) oder dBFS (`rms`).
#[derive(Debug, Clone, Serialize)]
pub struct NormalizationReport {
    /// `integrated`, `dialog` oder `rms` (Dialog fällt ohne erkannte Sprache auf
    /// `integrated` zurück).
    pub measure: String,
    /// Messwert vor dem Normalisierungs-Gain.
    pub before: Option<f64>,
    /// Messwert der fertigen Ausgabe.
    pub after: Option<f64>,
    /// Ziel (bei Dual-Mono bereits um 3,01 LU gesenkt).
    pub target: f64,
}

/// De-Esser.
#[derive(Debug, Clone, Serialize)]
pub struct DeesserReport {
    pub frequency_hz: f64,
    pub max_reduction_db: f64,
    /// Anteil der Zeit mit ≥ 0,5 dB Absenkung (0–1).
    pub active_fraction: f64,
}

/// Kompressor.
#[derive(Debug, Clone, Serialize)]
pub struct CompressorReport {
    /// Schwelle bezogen auf die Ausgabe (dBFS RMS).
    pub threshold_dbfs: f64,
    pub ratio: f64,
    pub max_gain_reduction_db: f64,
    /// Anteil der Zeit mit ≥ 0,5 dB Absenkung (0–1).
    pub active_fraction: f64,
}

/// Enthallung: erkannter Raum und Wirkung.
#[derive(Debug, Clone, Serialize)]
pub struct DereverbReport {
    /// `auto` oder `always`.
    pub mode: String,
    pub preset: String,
    /// Eingestellte Stärke (1 = 100 %).
    pub amount: f64,
    /// Nachhallzeit T60 in Sekunden (erkannt oder fest eingestellt).
    pub t60_s: Option<f64>,
    /// Konfidenz der Erkennung (0–1).
    pub confidence: Option<f64>,
    /// Zahl der ausgewerteten Abklingphasen.
    pub decay_phases: usize,
    /// Anteil der Zeit mit spürbarer Wirkung (Stärke ≥ 5 %, 0–1).
    pub active_fraction: f64,
    /// Mittlere wirksame Stärke über die Datei (1 = 100 %).
    pub mean_strength: f64,
}
