//! Netzbrummen (50/60 Hz samt Harmonischen): Erkennung und schmale Kerbfilter.
//!
//! Erkennung: In langen Fenstern (≥ 1 s, Auflösung < 1 Hz) wird für jede
//! Harmonische gemessen, wie weit die Spitze über dem Umfeld liegt. Brummen
//! ist stationär und frequenzstabil, steht also in den meisten Fenstern an
//! derselben Stelle; Sprache wandert und fällt beim Perzentil heraus.

use crate::stft::Complex32;
use realfft::{RealFftPlanner, RealToComplex};
use std::sync::Arc;

/// Höchste untersuchte Harmonische in Hz.
const MAX_HARMONIC_HZ: f64 = 1000.0;
/// Perzentil der Prominenz über die Fenster (Sprache verdeckt das Brummen zeitweise).
const PERCENTILE: f64 = 0.7;
/// Ab dieser Prominenz (dB über dem Median des Umfelds) gilt eine Harmonische.
const THRESHOLD_DB: f32 = 15.0;
/// Eine einzelne Harmonische reicht erst ab dieser Prominenz.
const SINGLE_DB: f32 = 22.0;
/// Weniger Fenster ergeben kein verlässliches Urteil.
const MIN_WINDOWS: usize = 3;

/// Ergebnis der Erkennung.
#[derive(Debug, Clone, PartialEq)]
pub struct HumPlan {
    /// Netzfrequenz: 50 oder 60.
    pub base_hz: u32,
    /// Gemessene Grundfrequenz.
    pub fundamental_hz: f64,
    /// Frequenzen der Kerbfilter.
    pub frequencies_hz: Vec<f64>,
    /// Größte gemessene Prominenz in dB.
    pub prominence_db: f64,
}

/// Fenstergröße der Erkennung (Zweierpotenz ≥ 1 s).
pub fn hum_window(sample_rate: u32) -> usize {
    (sample_rate as usize).next_power_of_two()
}

struct Track {
    base: u32,
    harmonic: u32,
    /// Je Fenster: (Prominenz in dB, geschätzte Grundfrequenz).
    values: Vec<(f32, f64)>,
}

/// Sammelt Fenster und entscheidet am Ende.
pub struct HumDetector {
    fft: Arc<dyn RealToComplex<f32>>,
    sample_rate: u32,
    size: usize,
    input: Vec<f32>,
    spectrum: Vec<Complex32>,
    power: Vec<f32>,
    tracks: Vec<Track>,
}

impl HumDetector {
    pub fn new(sample_rate: u32) -> Self {
        let size = hum_window(sample_rate);
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(size);
        let tracks = [50u32, 60]
            .into_iter()
            .flat_map(|base| {
                (1..=(MAX_HARMONIC_HZ as u32 / base)).map(move |harmonic| Track {
                    base,
                    harmonic,
                    values: Vec::new(),
                })
            })
            .collect();
        HumDetector {
            input: fft.make_input_vec(),
            spectrum: fft.make_output_vec(),
            power: vec![0.0; size / 2 + 1],
            fft,
            sample_rate,
            size,
            tracks,
        }
    }

    /// Ein Fenster aus `hum_window` Frames je Kanal.
    pub fn push(&mut self, channels: &[Vec<f32>]) {
        self.power.iter_mut().for_each(|p| *p = 0.0);
        for ch in channels {
            if ch.len() < self.size {
                return;
            }
            for (i, (d, s)) in self.input.iter_mut().zip(ch).enumerate() {
                let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / self.size as f64).cos();
                *d = s * w as f32;
            }
            self.fft
                .process(&mut self.input, &mut self.spectrum)
                .expect("FFT-Puffer passen");
            for (p, c) in self.power.iter_mut().zip(&self.spectrum) {
                *p += c.norm_sqr();
            }
        }
        let bin_hz = self.sample_rate as f64 / self.size as f64;
        let mut around = Vec::new();
        for t in &mut self.tracks {
            let hz = (t.base * t.harmonic) as f64;
            let tol = (0.004 * hz).max(1.0);
            let lo = ((hz - tol) / bin_hz).floor() as usize;
            let hi = ((hz + tol) / bin_hz).ceil() as usize;
            let peak = (lo..=hi)
                .max_by(|&a, &b| self.power[a].total_cmp(&self.power[b]))
                .expect("Bereich nicht leer");
            around.clear();
            let from = ((hz - 12.0) / bin_hz).max(1.0) as usize;
            let to = (((hz + 12.0) / bin_hz) as usize).min(self.power.len() - 2);
            around.extend(
                (from..=to)
                    .filter(|&k| (k as f64 * bin_hz - hz).abs() > tol + 2.0 * bin_hz)
                    .map(|k| self.power[k]),
            );
            around.sort_unstable_by(f32::total_cmp);
            let floor = around[around.len() / 2].max(1e-20);
            let prominence = 10.0 * (self.power[peak].max(1e-20) / floor).log10();
            // Parabel durch die logarithmierten Nachbarn.
            let l = |k: usize| (self.power[k].max(1e-20) as f64).ln();
            let (a, b, c) = (l(peak - 1), l(peak), l(peak + 1));
            let den = a - 2.0 * b + c;
            let delta = if den < 0.0 {
                (0.5 * (a - c) / den).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            t.values.push((
                prominence,
                (peak as f64 + delta) * bin_hz / t.harmonic as f64,
            ));
        }
    }

    /// Entscheidung. `forced` = 50 oder 60 erzwingt die Netzfrequenz; dann
    /// werden mindestens die ersten vier Harmonischen gefiltert.
    pub fn finish(mut self, forced: Option<u32>) -> Option<HumPlan> {
        struct Candidate {
            base: u32,
            score: f32,
            found: Vec<(u32, f32, f64)>,
        }
        let mut candidates = Vec::new();
        for base in [50u32, 60] {
            if forced.is_some_and(|f| f != base) {
                continue;
            }
            let mut found = Vec::new();
            for t in self.tracks.iter_mut().filter(|t| t.base == base) {
                if t.values.len() < MIN_WINDOWS {
                    continue;
                }
                t.values.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
                let at = ((t.values.len() - 1) as f64 * PERCENTILE) as usize;
                let prominence = t.values[at].0;
                if prominence < THRESHOLD_DB {
                    continue;
                }
                let mut f0: Vec<f64> = t.values[at..].iter().map(|v| v.1).collect();
                f0.sort_unstable_by(f64::total_cmp);
                found.push((t.harmonic, prominence, f0[f0.len() / 2]));
            }
            let score = found.iter().map(|f| f.1 - THRESHOLD_DB + 1.0).sum();
            candidates.push(Candidate { base, score, found });
        }
        let mut best = candidates
            .into_iter()
            .max_by(|a, b| a.score.total_cmp(&b.score))?;
        // Grundfrequenz aus der stärksten tiefen Harmonischen. Alle anderen
        // müssen dazu passen, sonst sind es fremde Töne in der Nähe.
        let anchor = best
            .found
            .iter()
            .filter(|f| f.0 <= 4)
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|f| f.2);
        let fundamental = anchor.unwrap_or(best.base as f64);
        best.found
            .retain(|f| (f.2 - fundamental).abs() <= (0.4 / f.0 as f64).max(0.06));
        let strongest = best.found.iter().map(|f| f.1).fold(0.0, f32::max);
        let detected = anchor.is_some() && (best.found.len() >= 2 || strongest >= SINGLE_DB);
        if !detected && forced.is_none() {
            return None;
        }
        let mut harmonics: Vec<u32> = best.found.iter().map(|f| f.0).collect();
        if forced.is_some() {
            harmonics.extend(1..=4);
        }
        harmonics.sort_unstable();
        harmonics.dedup();
        Some(HumPlan {
            base_hz: best.base,
            fundamental_hz: fundamental,
            frequencies_hz: harmonics.iter().map(|&h| h as f64 * fundamental).collect(),
            prominence_db: strongest as f64,
        })
    }
}

/// Kette schmaler Kerbfilter (RBJ-Biquads), Zustand in `f64`, ohne Latenz.
#[derive(Debug, Clone)]
pub struct HumFilter {
    /// Je Kerbe: b0, b1 (= a1), a2.
    notches: Vec<[f64; 3]>,
    /// Je Kanal und Kerbe: x[n-1], x[n-2], y[n-1], y[n-2].
    state: Vec<Vec<[f64; 4]>>,
}

impl HumFilter {
    /// `bandwidth_hz`: Breite jeder Kerbe bei −3 dB.
    pub fn new(
        channels: usize,
        sample_rate: u32,
        frequencies_hz: &[f64],
        bandwidth_hz: f64,
    ) -> Self {
        let notches: Vec<[f64; 3]> = frequencies_hz
            .iter()
            .filter(|&&f| f > 0.0 && f < 0.45 * sample_rate as f64)
            .map(|&f| {
                let w = std::f64::consts::TAU * f / sample_rate as f64;
                let alpha = w.sin() * bandwidth_hz / (2.0 * f);
                let a0 = 1.0 + alpha;
                [1.0 / a0, -2.0 * w.cos() / a0, (1.0 - alpha) / a0]
            })
            .collect();
        HumFilter {
            state: vec![vec![[0.0; 4]; notches.len()]; channels],
            notches,
        }
    }

    /// Filtert `frames` Samples je Kanal an Ort und Stelle.
    pub fn process(&mut self, buf: &mut [Vec<f32>], frames: usize) {
        for (ch, states) in buf.iter_mut().zip(self.state.iter_mut()) {
            for (&[b0, b1, a2], st) in self.notches.iter().zip(states.iter_mut()) {
                let [mut x1, mut x2, mut y1, mut y2] = *st;
                for v in &mut ch[..frames] {
                    let x = *v as f64;
                    let y = b0 * (x + x2) + b1 * (x1 - y1) - a2 * y2;
                    x2 = x1;
                    x1 = x;
                    y2 = y1;
                    y1 = y;
                    *v = y as f32;
                }
                *st = [x1, x2, y1, y2];
            }
        }
    }

    pub fn reset(&mut self) {
        self.state.iter_mut().flatten().for_each(|s| *s = [0.0; 4]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn noise(n: usize, level: f32) -> Vec<f32> {
        let mut s = 0x2545_f491_4f6c_dd1du64;
        (0..n)
            .map(|_| {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                ((s >> 40) as f32 / (1u64 << 23) as f32 - 1.0) * level
            })
            .collect()
    }

    fn add_tone(x: &mut [f32], hz: f64, amp: f64) {
        for (i, v) in x.iter_mut().enumerate() {
            *v += (amp * (std::f64::consts::TAU * hz * i as f64 / RATE as f64).sin()) as f32;
        }
    }

    fn detect(x: &[f32], forced: Option<u32>) -> Option<HumPlan> {
        let mut d = HumDetector::new(RATE);
        for w in x.chunks_exact(hum_window(RATE)) {
            d.push(&[w.to_vec()]);
        }
        d.finish(forced)
    }

    fn rms(x: &[f32]) -> f64 {
        (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt()
    }

    #[test]
    fn finds_mains_hum_with_harmonics() {
        for (base, actual) in [(50u32, 50.03), (60, 59.96)] {
            let mut x = noise(RATE as usize * 8, 0.01);
            for h in [1.0, 2.0, 3.0] {
                add_tone(&mut x, actual * h, 0.01 / h);
            }
            let p = detect(&x, None).expect("Brummen erkannt");
            assert_eq!(p.base_hz, base);
            assert!((p.fundamental_hz - actual).abs() < 0.05, "{p:?}");
            assert_eq!(p.frequencies_hz.len(), 3, "{p:?}");
        }
    }

    #[test]
    fn plain_noise_and_off_mains_tones_are_left_alone() {
        let mut x = noise(RATE as usize * 8, 0.05);
        assert_eq!(detect(&x, None), None);
        add_tone(&mut x, 440.0, 0.2);
        add_tone(&mut x, 137.0, 0.2);
        // Ton neben der 20. Harmonischen von 50 Hz allein ist kein Brummen.
        add_tone(&mut x, 997.0, 0.2);
        assert_eq!(detect(&x, None), None);
        let forced = detect(&x, Some(60)).unwrap();
        assert_eq!(forced.frequencies_hz, vec![60.0, 120.0, 180.0, 240.0]);
    }

    #[test]
    fn too_short_for_a_verdict() {
        let mut x = noise(RATE as usize * 2, 0.01);
        add_tone(&mut x, 50.0, 0.1);
        assert_eq!(detect(&x, None), None);
    }

    #[test]
    fn notches_remove_hum_and_keep_the_rest() {
        let n = RATE as usize * 4;
        let mut hum = vec![0f32; n];
        add_tone(&mut hum, 50.0, 0.1);
        add_tone(&mut hum, 150.0, 0.05);
        let mut other = vec![0f32; n];
        add_tone(&mut other, 1000.0, 0.1);
        add_tone(&mut other, 90.0, 0.1);
        let run = |x: &[f32]| {
            let mut buf = vec![x.to_vec()];
            HumFilter::new(1, RATE, &[50.0, 150.0], 2.0).process(&mut buf, x.len());
            buf.remove(0)
        };
        let tail = n / 2..;
        assert!(rms(&run(&hum)[tail.clone()]) < rms(&hum[tail.clone()]) * 0.01);
        let kept = rms(&run(&other)[tail.clone()]) / rms(&other[tail]);
        assert!((kept - 1.0).abs() < 0.02, "{kept}");
    }
}
