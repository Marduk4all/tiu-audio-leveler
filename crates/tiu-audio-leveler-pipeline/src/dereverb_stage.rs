//! Enthallung als Teil der Spektralstufe: Planung aus der Hall-Analyse (Pass 1)
//! und Laufzeitzustand für Messen und Rendern.

use crate::report::DereverbReport;
use crate::settings::{DereverbMode, DereverbPreset, DereverbSettings};
use tiu_audio_leveler_analysis::{ReverbAnalysis, ReverbTimeline, TimelineParams};
use tiu_audio_leveler_dsp::{Complex32, DereverbParams, SpectralDereverb};

/// T60 für den Modus `always`, wenn nichts erkannt wurde (typisches Zimmer).
const FALLBACK_T60: f64 = 0.6;

/// Ergebnis der Planung: Verlauf von T60 und Stärke über die Datei.
#[derive(Debug, Clone)]
pub struct ReverbPlan {
    pub timeline: ReverbTimeline,
    /// Stärke der Einstellung (1 = 100 %), multipliziert sich mit dem Verlauf.
    pub strength: f64,
    pub preset: DereverbPreset,
    pub report: DereverbReport,
    pub warnings: Vec<String>,
}

fn preset_name(p: DereverbPreset) -> &'static str {
    match p {
        DereverbPreset::Mild => "mild",
        DereverbPreset::Medium => "medium",
        DereverbPreset::Strong => "strong",
    }
}

pub fn dsp_params(p: DereverbPreset) -> DereverbParams {
    match p {
        DereverbPreset::Mild => DereverbParams::mild(),
        DereverbPreset::Medium => DereverbParams::medium(),
        DereverbPreset::Strong => DereverbParams::strong(),
    }
}

/// Plan aus der Analyse. Ohne Abklingphasen bleibt der Modus `auto` aus.
pub fn plan_reverb(analysis: &ReverbAnalysis, s: &DereverbSettings) -> ReverbPlan {
    let tp = TimelineParams::default();
    let global = analysis.global(&tp);
    let mut warnings = Vec::new();
    let mut timeline = analysis.timeline(&tp);
    let fixed = (s.t60_s > 0.0).then_some(s.t60_s);
    let t60 = fixed.or(global.map(|e| e.t60));
    match s.mode {
        DereverbMode::Auto => {
            if global.is_none() && fixed.is_none() {
                warnings.push(
                    "Enthallung: zu wenige Sprachausklänge für die Hall-Erkennung; Stufe bleibt aus"
                        .into(),
                );
            }
            if let Some(t) = fixed {
                timeline.t60.iter_mut().for_each(|v| *v = t as f32);
            }
        }
        DereverbMode::Always => {
            let t = t60.unwrap_or(FALLBACK_T60);
            timeline = ReverbTimeline {
                step_frames: 1,
                t60: vec![t as f32],
                amount: vec![1.0],
            };
            if t60.is_none() {
                warnings.push(format!(
                    "Enthallung: Nachhallzeit nicht erkennbar, es gilt {FALLBACK_T60} s"
                ));
            }
        }
    }
    let n = timeline.amount.len().max(1) as f64;
    let active = timeline.amount.iter().filter(|a| **a >= 0.05).count() as f64 / n;
    let mean = timeline.amount.iter().map(|a| *a as f64).sum::<f64>() / n * s.amount;
    let report = DereverbReport {
        mode: match s.mode {
            DereverbMode::Auto => "auto",
            DereverbMode::Always => "always",
        }
        .into(),
        preset: preset_name(s.preset).into(),
        amount: s.amount,
        t60_s: t60,
        confidence: global.map(|e| e.confidence),
        decay_phases: analysis.segments.len(),
        active_fraction: active,
        mean_strength: mean,
    };
    ReverbPlan {
        timeline,
        strength: s.amount,
        preset: s.preset,
        report,
        warnings,
    }
}

/// Laufzeit der Enthallung innerhalb des Spektral-Callbacks.
pub struct DereverbRuntime {
    dr: SpectralDereverb,
    timeline: ReverbTimeline,
    strength: f64,
    hop_s: f64,
}

impl DereverbRuntime {
    pub fn new(plan: &ReverbPlan, channels: usize, bins: usize, hop_s: f64) -> Self {
        DereverbRuntime {
            dr: SpectralDereverb::new(channels, bins, hop_s, dsp_params(plan.preset)),
            timeline: plan.timeline.clone(),
            strength: plan.strength,
            hop_s,
        }
    }

    /// Wendet die Enthallung auf einen Frame an (Frame-Nummer wie in der Analyse).
    pub fn process(&mut self, frame: usize, spectra: &mut [Vec<Complex32>]) {
        self.dr
            .set_t60(self.timeline.t60_at(frame).max(0.1), self.hop_s);
        self.dr
            .set_amount(self.timeline.amount_at(frame) * self.strength);
        self.dr.process(spectra);
    }
}
