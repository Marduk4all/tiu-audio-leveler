//! De-Esser: dämpft Zischlaute (S, Sch, Z) dynamisch in einem Band.
//!
//! Aufbau:
//! 1. Das Band um `frequency_hz` wird mit einem Bandpass (Biquad, Güte 1,2,
//!    Verstärkung 1 in der Mitte) herausgefiltert.
//! 2. Erkennung: Pegel des Bands relativ zum Pegel des ganzen Signals (beide
//!    gleich geglättet, Kanalmittel). Zischlaute haben fast ihre ganze Energie
//!    im Band (≈ 0 dB), Vokale deutlich darunter. Der Vergleich ist
//!    pegelunabhängig und folgt ohne Verzögerung. Unter −65 dBFS im Band wird
//!    nicht eingegriffen (Pausen, Rauschen).
//! 3. Kennlinie: Oberhalb der Schwelle wird mit 4:1 abgesenkt, höchstens um
//!    `max_reduction_db`. Attack/Release im dB-Bereich.
//! 4. Wirkung: `y = x − (1 − g) · band(x)`. Das ist eine dynamische Glocke und
//!    greift nur im Band ein; alles andere bleibt unverändert. Die Absenkung
//!    wird weich verlaufen, weil der Filter zeitinvariant bleibt und nur `g`
//!    sich ändert.
//! 5. Vorausschau: Audio und Bandsignal werden um `LOOKAHEAD_MS` verzögert, die
//!    Erkennung sieht das unverzögerte Signal.
//!
//! Stereo gekoppelt (ein Gain für alle Kanäle). Zustand in `f64`.

use crate::db_to_lin;

const Q: f64 = 1.2;
const LOOKAHEAD_MS: f64 = 2.0;
const ATTACK_MS: f64 = 1.0;
const RELEASE_MS: f64 = 40.0;
/// Glättung der Leistungen für die Erkennung.
const DETECT_MS: f64 = 4.0;
const RATIO: f64 = 4.0;
/// Bandpegel (dBFS, Leistung), unter dem nie abgesenkt wird.
const FLOOR_DB: f64 = -65.0;
/// Ab dieser Absenkung zählt ein Sample als „aktiv“ (Statistik).
const ACTIVE_DB: f64 = 0.5;

#[derive(Debug, Clone, Copy)]
pub struct DeesserParams {
    /// Mittenfrequenz des Bands.
    pub frequency_hz: f64,
    /// Schwelle: Bandpegel relativ zum Gesamtpegel in dB (≤ 0). Nur darüber
    /// wird abgesenkt.
    pub threshold_db: f64,
    /// Größte Absenkung im Band in dB (≥ 0).
    pub max_reduction_db: f64,
}

impl Default for DeesserParams {
    fn default() -> Self {
        DeesserParams {
            frequency_hz: 6500.0,
            threshold_db: -8.0,
            max_reduction_db: 6.0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct DeesserStats {
    pub max_reduction_db: f64,
    pub active_frames: u64,
    pub total_frames: u64,
}

impl DeesserStats {
    pub fn active_fraction(&self) -> f64 {
        if self.total_frames == 0 {
            0.0
        } else {
            self.active_frames as f64 / self.total_frames as f64
        }
    }
}

fn coeff(ms: f64, rate: u32) -> f64 {
    (-1.0 / (ms / 1000.0 * rate as f64)).exp()
}

pub struct Deesser {
    p: DeesserParams,
    channels: usize,
    b: [f64; 3],
    a: [f64; 2],
    /// Je Kanal: x[n-1], x[n-2], y[n-1], y[n-2].
    state: Vec<[f64; 4]>,
    delay_x: Vec<Vec<f32>>,
    delay_band: Vec<Vec<f32>>,
    dpos: usize,
    look: usize,
    det: f64,
    att: f64,
    rel: f64,
    p_band: f64,
    p_full: f64,
    gr_db: f64,
    stats: DeesserStats,
}

impl Deesser {
    pub fn new(channels: usize, sample_rate: u32, p: DeesserParams) -> Self {
        let f = p.frequency_hz.clamp(1000.0, sample_rate as f64 * 0.45);
        let w = 2.0 * std::f64::consts::PI * f / sample_rate as f64;
        let (sin, cos) = w.sin_cos();
        let alpha = sin / (2.0 * Q);
        let a0 = 1.0 + alpha;
        let look = (LOOKAHEAD_MS / 1000.0 * sample_rate as f64).round() as usize;
        Deesser {
            p,
            channels,
            // RBJ-Bandpass mit konstanter Spitzenverstärkung 1.
            b: [alpha / a0, 0.0, -alpha / a0],
            a: [-2.0 * cos / a0, (1.0 - alpha) / a0],
            state: vec![[0.0; 4]; channels],
            delay_x: vec![vec![0.0; look.max(1)]; channels],
            delay_band: vec![vec![0.0; look.max(1)]; channels],
            dpos: 0,
            look,
            det: coeff(DETECT_MS, sample_rate),
            att: coeff(ATTACK_MS, sample_rate),
            rel: coeff(RELEASE_MS, sample_rate),
            p_band: 0.0,
            p_full: 0.0,
            gr_db: 0.0,
            stats: DeesserStats::default(),
        }
    }

    /// Verzögerung des Audiosignals in Samples.
    pub fn latency(&self) -> usize {
        self.look
    }

    pub fn stats(&self) -> DeesserStats {
        self.stats
    }

    /// Zielabsenkung in dB (≤ 0) für das Verhältnis Band/Gesamt in dB.
    fn target_db(&self, ratio_db: f64) -> f64 {
        let over = ratio_db - self.p.threshold_db;
        if over <= 0.0 {
            0.0
        } else {
            (-(over * (1.0 - 1.0 / RATIO))).max(-self.p.max_reduction_db)
        }
    }

    /// Verarbeitet `frames` Frames; `output` erhält ebenso viele, um
    /// [`latency`](Self::latency) verzögert.
    pub fn process(&mut self, input: &[Vec<f32>], output: &mut [Vec<f32>], frames: usize) {
        let ch = self.channels;
        for o in output.iter_mut() {
            o.resize(frames, 0.0);
        }
        let [b0, _, b2] = self.b;
        let [a1, a2] = self.a;
        let floor = db_to_lin(FLOOR_DB).powi(2);
        let mut band = vec![0f32; ch];
        for n in 0..frames {
            let mut pb = 0f64;
            let mut pf = 0f64;
            for c in 0..ch {
                let x = input[c][n] as f64;
                let [x1, x2, y1, y2] = self.state[c];
                let y = b0 * x + b2 * x2 - a1 * y1 - a2 * y2;
                self.state[c] = [x, x1, y, y1];
                band[c] = y as f32;
                pb += y * y;
                pf += x * x;
            }
            self.p_band = self.det * self.p_band + (1.0 - self.det) * pb / ch as f64;
            self.p_full = self.det * self.p_full + (1.0 - self.det) * pf / ch as f64;
            let target = if self.p_band > floor && self.p_full > 0.0 {
                self.target_db(10.0 * (self.p_band / self.p_full).log10())
            } else {
                0.0
            };
            let k = if target < self.gr_db {
                self.att
            } else {
                self.rel
            };
            self.gr_db = k * self.gr_db + (1.0 - k) * target;
            let cut = (1.0 - db_to_lin(self.gr_db)) as f32;
            for c in 0..ch {
                let (x, bd) = if self.look == 0 {
                    (input[c][n], band[c])
                } else {
                    let x = std::mem::replace(&mut self.delay_x[c][self.dpos], input[c][n]);
                    let bd = std::mem::replace(&mut self.delay_band[c][self.dpos], band[c]);
                    (x, bd)
                };
                output[c][n] = x - cut * bd;
            }
            if self.look > 0 {
                self.dpos = (self.dpos + 1) % self.look;
            }
            self.stats.total_frames += 1;
            if -self.gr_db >= ACTIVE_DB {
                self.stats.active_frames += 1;
            }
            self.stats.max_reduction_db = self.stats.max_reduction_db.max(-self.gr_db);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// Summe von Sinustönen (Frequenz, Pegel dBFS RMS je Ton).
    fn tones(secs: f64, parts: &[(f64, f64)]) -> Vec<f32> {
        (0..(RATE as f64 * secs) as usize)
            .map(|i| {
                parts
                    .iter()
                    .map(|(f, db)| {
                        db_to_lin(*db)
                            * 2f64.sqrt()
                            * (2.0 * std::f64::consts::PI * f * i as f64 / RATE as f64).sin()
                    })
                    .sum::<f64>() as f32
            })
            .collect()
    }

    fn rms_db(x: &[f32]) -> f64 {
        10.0 * (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64).log10()
    }

    fn run(p: DeesserParams, x: &[f32]) -> (Vec<f32>, Deesser) {
        let mut d = Deesser::new(1, RATE, p);
        let mut out = vec![Vec::new()];
        d.process(std::slice::from_ref(&x.to_vec()), &mut out, x.len());
        (out.remove(0), d)
    }

    #[test]
    fn voiced_speech_like_signal_is_untouched() {
        // Tiefer Anteil dominiert, Band weit darunter.
        let x = tones(1.0, &[(220.0, -20.0), (6500.0, -45.0)]);
        let (y, d) = run(DeesserParams::default(), &x);
        let l = d.latency();
        for i in l..x.len() {
            assert!((y[i] - x[i - l]).abs() < 1e-6, "Sample {i}");
        }
        assert_eq!(d.stats().active_frames, 0);
    }

    #[test]
    fn sibilance_is_reduced_and_body_stays() {
        let x = tones(1.0, &[(6500.0, -20.0)]);
        let (y, d) = run(DeesserParams::default(), &x);
        let tail = x.len() / 2;
        let red = rms_db(&x[tail..]) - rms_db(&y[tail..]);
        assert!((red - 6.0).abs() < 0.7, "Absenkung {red}");
        assert!((d.stats().max_reduction_db - 6.0).abs() < 0.2);

        // Tiefer Ton neben dem Zischlaut bleibt erhalten.
        let x = tones(1.0, &[(300.0, -28.0), (6500.0, -20.0)]);
        let (y, d) = run(DeesserParams::default(), &x);
        // Die Differenz zum (verzögerten) Eingang ist nur der entfernte
        // Bandanteil: halbe Amplitude des −20-dB-Tons, also ≈ −26 dB.
        let l = d.latency();
        let diff: Vec<f32> = (0..x.len() - l).map(|i| y[i + l] - x[i]).collect();
        let cut = rms_db(&diff[tail..]);
        assert!((cut + 26.0).abs() < 1.5, "{cut}");
    }

    #[test]
    fn reduction_is_limited_and_threshold_matters() {
        let x = tones(1.0, &[(6500.0, -20.0)]);
        let (_, d) = run(
            DeesserParams {
                max_reduction_db: 3.0,
                ..Default::default()
            },
            &x,
        );
        assert!((d.stats().max_reduction_db - 3.0).abs() < 0.1);
        let (_, d) = run(
            DeesserParams {
                threshold_db: 0.0,
                ..Default::default()
            },
            &x,
        );
        // Reiner Bandton liegt bei ≈ 0 dB: Schwelle 0 dB greift kaum.
        assert!(
            d.stats().max_reduction_db < 0.5,
            "{}",
            d.stats().max_reduction_db
        );
    }

    #[test]
    fn quiet_band_below_floor_is_ignored() {
        let x = tones(1.0, &[(6500.0, -75.0)]);
        let (_, d) = run(DeesserParams::default(), &x);
        assert_eq!(d.stats().active_frames, 0);
    }

    #[test]
    fn block_size_does_not_change_the_result() {
        let x = tones(0.5, &[(300.0, -28.0), (6500.0, -22.0)]);
        let (whole, _) = run(DeesserParams::default(), &x);
        let mut d = Deesser::new(1, RATE, DeesserParams::default());
        let mut got = Vec::new();
        for chunk in x.chunks(777) {
            let mut out = vec![Vec::new()];
            d.process(&[chunk.to_vec()], &mut out, chunk.len());
            got.extend(out.remove(0));
        }
        assert_eq!(whole, got);
    }

    #[test]
    fn stereo_is_linked() {
        let s = tones(0.5, &[(6500.0, -20.0)]);
        let mut d = Deesser::new(2, RATE, DeesserParams::default());
        let mut out = vec![Vec::new(), Vec::new()];
        d.process(&[s.clone(), s.clone()], &mut out, s.len());
        assert_eq!(out[0], out[1]);
    }
}
