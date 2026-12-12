//! Verarbeitungskette und Batch-Orchestrierung.
//!
//! Ablauf pro Datei (Mehrpass-Streaming, konstanter Speicher):
//! - **Analyse**: Lautheit, Clipping, DC, STFT-Features, VAD, Minimum Statistics;
//!   danach Rauschprofil (automatisch, Fallback oder importiert) und
//!   Leveler-Kurve.
//! - **Messen**: Lautheit nach Rauschreduktion und Leveler.
//! - **Rendern**: Rauschreduktion → Leveler → Gain → True-Peak-Limiter → Dither → Datei,
//!   dabei die Ausgabe messen.
//!
//! Die Pipeline kennt keine Fortschrittsbalken oder Signale; sie meldet über
//! [`ProgressSink`] und bricht über [`CancelToken`] ab. So kann eine spätere
//! GUI dieselbe API nutzen.

mod ai_stage;
mod batch;
mod control;
mod denoise_stage;
mod dereverb_stage;
mod job;
mod leveler_stage;
mod noise;
mod params;
mod progress;
mod report;
mod settings;
mod stages;
mod sync;
pub mod wizard;

pub use batch::run_batch;
pub use job::{
    AlbumOutcome, DryMix, JobOptions, analyze_file, learn_profile, measure_dry_mix, process_album,
    process_file, resolve_output_spec,
};
pub use noise::{load_profile, save_profile};
pub use params::{
    PARAM_GROUPS, PARAMS, ParamKind, ParamSpec, lookup, param, settings_table, subgroup,
};
pub use progress::{CancelToken, NoProgress, Pass, ProgressSink};
pub use report::{
    AiDenoiseReport, AlbumReport, BroadcastReport, CompressorReport, DeesserReport, DenoiseReport,
    DereverbReport, FileReport, GateReport, HumReport, InputInfo, KnockReport, LimiterReport,
    NormalizationReport, OutputInfo, SyncPoint, SyncReport,
};
pub use settings::{
    AiMode, BITRATES, BitDepth, CompressorSettings, DeesserSettings, DenoiseEngine,
    DenoiseSettings, DereverbMode, DereverbPreset, DereverbSettings, DitherMode, FftSize,
    GainRuleSetting, GateSettings, HighpassSettings, HumFrequency, HumHarmonics, HumSettings,
    KnockSettings, LevelerSettings, LimiterSettings, LoudnessMeasure, LoudnessMode,
    LoudnessSettings, OutputFormat, OutputSettings, PRESET_NAMES, PRESET_SCHEMA_VERSION,
    ProfileSettings, Settings, StatisticSetting, preset_description,
};
pub use tiu_audio_leveler_analysis::{LevelerStats, LoudnessStats, NoiseProfile, ProfileSource};
pub use tiu_audio_leveler_io::{Metadata, metadata_fields};

use std::path::PathBuf;

/// Blockgröße der Verarbeitung in Frames.
pub const BLOCK_FRAMES: usize = 4096;

#[derive(Debug, thiserror::Error)]
pub enum PipelineError {
    #[error("{path}: {source}")]
    Audio {
        path: PathBuf,
        #[source]
        source: tiu_audio_leveler_io::IoError,
    },
    #[error("{path}: {message}")]
    Io { path: PathBuf, message: String },
    #[error("{0}")]
    Analysis(String),
    #[error("abgebrochen")]
    Cancelled,
}

impl PipelineError {
    pub fn is_cancelled(&self) -> bool {
        matches!(self, PipelineError::Cancelled)
    }
}

pub type Result<T> = std::result::Result<T, PipelineError>;
