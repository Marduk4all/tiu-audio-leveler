//! Messwert, der auf das Ziel gebracht wird (Normalisierung).
//!
//! Neben der Gesamtlautheit (BS.1770, auch für den Bericht) gibt es
//! - **Dialog**: integrierte Lautheit nur über Sprachabschnitte. Deren Samples
//!   werden aneinandergereiht gemessen; an den Nahtstellen entstehen nur kurze
//!   Einschwingvorgänge der K-Gewichtung.
//! - **RMS**: ungewichteter Effektivwert über alle Samples und Kanäle (dBFS).

use crate::settings::LoudnessMeasure;
use tiu_audio_leveler_analysis::loudness::LoudnessError;
use tiu_audio_leveler_analysis::{FrameClass, LoudnessMeter, LoudnessStats};

/// Sprach-Zuordnung je Sample aus den VAD-Klassen der Eingabe (gleiche
/// Zeitachse wie die Ausgabe, da alle Stufen ihre Latenz ausgleichen).
#[derive(Clone)]
pub(crate) struct SpeechMask {
    pub classes: Vec<FrameClass>,
    pub first_center: i64,
    pub hop: usize,
}

impl SpeechMask {
    fn is_speech(&self, sample: i64) -> bool {
        let k = ((sample - self.first_center) as f64 / self.hop as f64).round();
        let k = (k.max(0.0) as usize).min(self.classes.len().saturating_sub(1));
        self.classes.get(k) == Some(&FrameClass::Speech)
    }
}

pub(crate) struct ControlMeter {
    measure: LoudnessMeasure,
    full: LoudnessMeter,
    dialog: Option<(LoudnessMeter, SpeechMask)>,
    /// Summe der Quadrate über alle Kanäle und Anzahl der Samples (RMS).
    energy: f64,
    count: u64,
}

impl ControlMeter {
    pub fn new(
        channels: usize,
        sample_rate: u32,
        measure: LoudnessMeasure,
        mask: Option<SpeechMask>,
    ) -> Result<Self, LoudnessError> {
        let dialog = match (measure, mask) {
            (LoudnessMeasure::Dialog, Some(m)) => {
                Some((LoudnessMeter::new(channels, sample_rate)?, m))
            }
            _ => None,
        };
        Ok(ControlMeter {
            measure,
            full: LoudnessMeter::new(channels, sample_rate)?,
            dialog,
            energy: 0.0,
            count: 0,
        })
    }

    /// Messung aus Pass 1 (Gesamtlautheit) übernehmen.
    pub fn from_integrated(meter: LoudnessMeter) -> Self {
        ControlMeter {
            measure: LoudnessMeasure::Integrated,
            full: meter,
            dialog: None,
            energy: 0.0,
            count: 0,
        }
    }

    /// Fügt `frames` Frames hinzu; `first_sample` ist die Position des ersten
    /// Frames in der Zeitachse der Eingabe.
    pub fn add(
        &mut self,
        data: &[Vec<f32>],
        frames: usize,
        first_sample: i64,
    ) -> Result<(), LoudnessError> {
        self.full.add(data, frames)?;
        if self.measure == LoudnessMeasure::Rms {
            for c in data {
                self.energy += c[..frames].iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
            }
            self.count += (frames * data.len()) as u64;
        }
        if let Some((meter, mask)) = self.dialog.as_mut() {
            let mut start = 0;
            while start < frames {
                let speech = mask.is_speech(first_sample + start as i64);
                let mut end = start + 1;
                while end < frames && mask.is_speech(first_sample + end as i64) == speech {
                    end += 1;
                }
                if speech {
                    let run: Vec<Vec<f32>> = data.iter().map(|c| c[start..end].to_vec()).collect();
                    meter.add(&run, end - start)?;
                }
                start = end;
            }
        }
        Ok(())
    }

    /// Gesamtmessung (BS.1770) für den Bericht.
    pub fn stats(&self) -> Result<LoudnessStats, LoudnessError> {
        self.full.stats()
    }

    /// Messwert für die Normalisierung: LUFS (Gesamt, Dialog) oder dBFS (RMS).
    pub fn value(&self) -> Option<f64> {
        match self.measure {
            LoudnessMeasure::Integrated => self.full.stats().ok()?.integrated_lufs,
            LoudnessMeasure::Dialog => match &self.dialog {
                Some((m, _)) => m.stats().ok()?.integrated_lufs,
                None => self.full.stats().ok()?.integrated_lufs,
            },
            LoudnessMeasure::Rms => rms_db(self.energy, self.count),
        }
    }

    /// Gemeinsamer Messwert mehrerer Dateien (Album-Modus).
    pub fn value_multiple<'a>(
        meters: impl Iterator<Item = &'a ControlMeter> + Clone,
    ) -> Option<f64> {
        let first = meters.clone().next()?;
        match first.measure {
            LoudnessMeasure::Integrated => {
                LoudnessMeter::integrated_multiple(meters.map(|m| &m.full))
                    .ok()
                    .flatten()
            }
            LoudnessMeasure::Dialog => {
                if meters.clone().all(|m| m.dialog.is_some()) {
                    LoudnessMeter::integrated_multiple(
                        meters.filter_map(|m| m.dialog.as_ref().map(|d| &d.0)),
                    )
                    .ok()
                    .flatten()
                } else {
                    LoudnessMeter::integrated_multiple(meters.map(|m| &m.full))
                        .ok()
                        .flatten()
                }
            }
            LoudnessMeasure::Rms => {
                let (e, n) = meters.fold((0.0, 0u64), |(e, n), m| (e + m.energy, n + m.count));
                rms_db(e, n)
            }
        }
    }
}

fn rms_db(energy: f64, count: u64) -> Option<f64> {
    (count > 0 && energy > 0.0).then(|| 10.0 * (energy / count as f64).log10())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn sine(secs: f64, db: f64) -> Vec<f32> {
        let a = 10f64.powf(db / 20.0) * 2f64.sqrt();
        (0..(RATE as f64 * secs) as usize)
            .map(|i| {
                (a * (2.0 * std::f64::consts::PI * 1000.0 * i as f64 / RATE as f64).sin()) as f32
            })
            .collect()
    }

    fn feed(m: &mut ControlMeter, x: &[f32]) {
        let mut pos = 0;
        while pos < x.len() {
            let n = 4096.min(x.len() - pos);
            m.add(&[x[pos..pos + n].to_vec()], n, pos as i64).unwrap();
            pos += n;
        }
    }

    #[test]
    fn rms_matches_sine_level() {
        let mut m = ControlMeter::new(1, RATE, LoudnessMeasure::Rms, None).unwrap();
        feed(&mut m, &sine(2.0, -20.0));
        assert!((m.value().unwrap() + 20.0).abs() < 0.01);
    }

    #[test]
    fn dialog_ignores_non_speech_sections() {
        // 10 s Sprache bei −23 dB, danach 10 s „Musik“ bei −13 dB.
        let mut x = sine(10.0, -23.0);
        x.extend(sine(10.0, -13.0));
        let hop = 1024;
        let frames = x.len() / hop + 4;
        let classes: Vec<FrameClass> = (0..frames)
            .map(|k| {
                if k * hop < 10 * RATE as usize {
                    FrameClass::Speech
                } else {
                    FrameClass::Other
                }
            })
            .collect();
        let mask = SpeechMask {
            classes,
            first_center: 0,
            hop,
        };
        let mut d = ControlMeter::new(1, RATE, LoudnessMeasure::Dialog, Some(mask)).unwrap();
        let mut g = ControlMeter::new(1, RATE, LoudnessMeasure::Integrated, None).unwrap();
        feed(&mut d, &x);
        feed(&mut g, &x);
        let dialog = d.value().unwrap();
        let all = g.value().unwrap();
        assert!((dialog + 23.0).abs() < 0.2, "Dialog {dialog}");
        assert!(all > dialog + 3.0, "Gesamt {all}");
        // Der Bericht-Wert (Gesamtlautheit) bleibt davon unberührt.
        assert!((d.stats().unwrap().integrated_lufs.unwrap() - all).abs() < 0.05);
    }

    #[test]
    fn multiple_pools_rms() {
        let mut a = ControlMeter::new(1, RATE, LoudnessMeasure::Rms, None).unwrap();
        let mut b = ControlMeter::new(1, RATE, LoudnessMeasure::Rms, None).unwrap();
        feed(&mut a, &sine(1.0, -20.0));
        feed(&mut b, &sine(1.0, -26.0));
        let v = ControlMeter::value_multiple([&a, &b].into_iter()).unwrap();
        // Mittel der Leistungen: 10·log10((1e-2 + 10^-2.6) / 2) ≈ −22,04
        assert!((v + 22.04).abs() < 0.05, "{v}");
    }
}
