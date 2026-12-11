//! Analyse-Bausteine ohne Datei-I/O.
//!
//! - Lautheitsmessung nach ITU-R BS.1770-4 / EBU R128
//! - Frame-Features, Sprach-/Pausenerkennung (VAD)
//! - Automatische Rauschprofilsuche mit Konfidenz, Minimum-Statistics-Fallback
//! - Leveler-Gain-Kurve (offline, phrasenbasiert)
//! - Blinde Hall-Erkennung (T60 aus freien Abklingphasen) mit Zeitverlauf

pub mod features;
pub mod leveler;
pub mod loudness;
pub mod minstat;
pub mod profile;
pub mod reverb;
pub mod vad;

pub use features::{
    FeatureExtractor, FrameFeatures, band_level_db, k_weighted_power, k_weights, power_scale,
};
pub use leveler::{LevelerCurve, LevelerParams, LevelerStats, leveler_curve};
pub use loudness::{LoudnessMeter, LoudnessStats};
pub use minstat::MinStatTracker;
pub use profile::{
    Confidence, NoiseProfile, PROFILE_FORMAT_VERSION, ProfileBuilder, ProfileSearchParams,
    ProfileSource, ProfileStatistic, Selection, confidence, select_frames,
};
pub use reverb::{
    DecaySegment, ReverbAnalysis, ReverbAnalyzer, ReverbEstimate, ReverbParams, ReverbTimeline,
    TimelineParams,
};
pub use vad::{FrameClass, VadParams, classify};
