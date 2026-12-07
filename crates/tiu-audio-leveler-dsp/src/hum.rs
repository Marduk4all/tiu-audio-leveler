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
/// Perzentil für schwache Harmonische, wenn das Brummen schon sicher erkannt ist.
const WEAK_PERCENTILE: f64 = 0.9;
/// Mindest-Prominenz einer schwachen Harmonischen. Sie muss zusätzlich genau
/// auf einem Vielfachen der gemessenen Grundfrequenz liegen.
const WEAK_DB: f32 = 12.0;
/// Zulässige Abweichung der Grundfrequenz (Hz) für schwache Harmonische.
const WEAK_TOLERANCE_HZ: f64 = 0.02;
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
    /// `all_harmonics`: Ist Brummen erkannt (oder erzwungen), werden alle
    /// Harmonischen bis `MAX_HARMONIC_HZ` gefiltert statt nur die gemessenen.
    pub fn finish(mut self, forced: Option<u32>, all_harmonics: bool) -> Option<HumPlan> {
        struct Candidate {
            base: u32,
            score: f32,
            found: Vec<(u32, f32, f64)>,
            /// Zu schwach für die erste Stufe, aber vielleicht Teil eines sicher erkannten Brummens.
            weak: Vec<(u32, f32, f64)>,
        }
        let mut candidates = Vec::new();
        for base in [50u32, 60] {
            if forced.is_some_and(|f| f != base) {
                continue;
            }
            let mut found = Vec::new();
            let mut weak = Vec::new();
            for t in self.tracks.iter_mut().filter(|t| t.base == base) {
                if t.values.len() < MIN_WINDOWS {
                    continue;
                }
                t.values.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
                let at = ((t.values.len() - 1) as f64 * PERCENTILE) as usize;
                let prominence = t.values[at].0;
                if prominence < THRESHOLD_DB {
                    let top = ((t.values.len() - 1) as f64 * WEAK_PERCENTILE) as usize;
                    if t.values[top].0 >= WEAK_DB {
                        let mut f0: Vec<f64> = t.values[top..].iter().map(|v| v.1).collect();
                        f0.sort_unstable_by(f64::total_cmp);
                        weak.push((t.harmonic, t.values[top].0, f0[f0.len() / 2]));
                    }
                    continue;
                }
                let mut f0: Vec<f64> = t.values[at..].iter().map(|v| v.1).collect();
                f0.sort_unstable_by(f64::total_cmp);
                found.push((t.harmonic, prominence, f0[f0.len() / 2]));
            }
            let score = found.iter().map(|f| f.1 - THRESHOLD_DB + 1.0).sum();
            candidates.push(Candidate {
                base,
                score,
                found,
                weak,
            });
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
        // Ist das Brummen sicher erkannt, gehören auch schwächere Harmonische
        // dazu, sofern sie genau auf dem Vielfachen der Grundfrequenz stehen.
        if detected {
            best.found.extend(
                best.weak
                    .iter()
                    .copied()
                    .filter(|f| (f.2 - fundamental).abs() <= WEAK_TOLERANCE_HZ),
            );
        }
        let mut harmonics: Vec<u32> = best.found.iter().map(|f| f.0).collect();
        if forced.is_some() {
            harmonics.extend(1..=4);
        }
        if all_harmonics {
            harmonics.extend(1..=(MAX_HARMONIC_HZ / fundamental) as u32);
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

/// So viele exakte Nullen in Folge gelten als digitale Stille.
const SILENCE_RUN: usize = 32;
/// Der Ausgang darf höchstens so viel Mal den jüngsten Spitzenpegel des
/// Eingangs erreichen. Ein Kerbfilter nimmt nur Energie weg; wird er lauter
/// als sein Eingang, schwingt er nach (z. B. nach einem harten Abbruch des
/// Brummens), und das wird abgeschnitten.
const OUTPUT_LIMIT: f32 = 4.0;
/// Abklingzeit der Spitzenpegel-Verfolgung des Eingangs (Sekunden).
const ENVELOPE_S: f64 = 0.001;
/// Länge des Vorlaufs zum Einschwingen der Kerben (Sekunden).
const PRIME_S: f64 = 1.5;

/// Kette schmaler Kerbfilter (RBJ-Biquads), Zustand in `f64`, ohne Latenz.
///
/// Zwei Sonderfälle, damit schmale Kerben keine hörbaren Artefakte erzeugen:
/// - Bei digitaler Stille am Eingang bleibt der Ausgang still und der Zustand
///   wird gelöscht (sonst schwingen die Kerben nach, z. B. nach einem harten
///   Abbruch des Brummens oder an eingefügter Stille).
/// - `prime` wärmt die Kerben vor dem Dateianfang auf, damit das Brummen von
///   der ersten Sekunde an unterdrückt wird statt erst nach dem Einschwingen.
#[derive(Debug, Clone)]
pub struct HumFilter {
    /// Je Kerbe: b0, b1 (= a1), a2.
    notches: Vec<[f64; 3]>,
    /// Je Kanal und Kerbe: x[n-1], x[n-2], y[n-1], y[n-2].
    state: Vec<Vec<[f64; 4]>>,
    /// Je Kanal: Anzahl exakter Nullen in Folge am Eingang.
    zero_run: Vec<usize>,
    /// Je Kanal: Spitzenpegel des Eingangs (abklingend).
    envelope: Vec<f32>,
    /// Abklingfaktor je Sample.
    decay: f32,
    /// Zwischenspeicher: erlaubter Höchstwert je Sample.
    limit: Vec<f32>,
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
            zero_run: vec![0; channels],
            envelope: vec![0.0; channels],
            decay: (-1.0 / (ENVELOPE_S * sample_rate as f64)).exp() as f32,
            limit: Vec::new(),
            notches,
        }
    }

    /// Filtert `frames` Samples je Kanal an Ort und Stelle.
    pub fn process(&mut self, buf: &mut [Vec<f32>], frames: usize) {
        let notches = &self.notches;
        for (((ch, states), run), env) in buf
            .iter_mut()
            .zip(self.state.iter_mut())
            .zip(self.zero_run.iter_mut())
            .zip(self.envelope.iter_mut())
        {
            let x = &mut ch[..frames];
            let mut i = 0;
            while i < x.len() {
                if *run >= SILENCE_RUN {
                    // Stille: der Ausgang bleibt Null (Eingang ist Null).
                    let j = x[i..]
                        .iter()
                        .position(|&v| v != 0.0)
                        .map_or(x.len(), |p| i + p);
                    *run = if j < x.len() { 0 } else { *run + (j - i) };
                    i = j;
                } else {
                    // Normaler Abschnitt, bis die Nullfolge lang genug wird.
                    let mut j = i;
                    while j < x.len() && *run < SILENCE_RUN {
                        *run = if x[j] == 0.0 { *run + 1 } else { 0 };
                        j += 1;
                    }
                    let seg = &mut x[i..j];
                    self.limit.clear();
                    self.limit.extend(seg.iter().map(|v| {
                        *env = v.abs().max(*env * self.decay);
                        OUTPUT_LIMIT * *env
                    }));
                    filter(notches, states, seg);
                    for (v, &m) in seg.iter_mut().zip(&self.limit) {
                        *v = v.clamp(-m, m);
                    }
                    if *run >= SILENCE_RUN {
                        states.iter_mut().for_each(|s| *s = [0.0; 4]);
                    }
                    i = j;
                }
            }
        }
    }

    pub fn reset(&mut self) {
        self.state.iter_mut().flatten().for_each(|s| *s = [0.0; 4]);
        self.zero_run.iter_mut().for_each(|r| *r = 0);
        self.envelope.iter_mut().for_each(|e| *e = 0.0);
    }

    /// Wie viele Samples vom Dateianfang zum Aufwärmen gebraucht werden: ein
    /// ganzzahliges Vielfaches der Brummperiode, höchstens `PRIME_S` lang und
    /// höchstens `available`. 0, wenn weniger als eine Periode verfügbar ist.
    pub fn prime_frames(sample_rate: u32, fundamental_hz: f64, available: u64) -> usize {
        let period = sample_rate as f64 / fundamental_hz;
        let periods = ((PRIME_S * sample_rate as f64).min(available as f64) / period).floor();
        (periods * period).round() as usize
    }

    /// Wärmt die Kerben mit `head` auf (die ersten `prime_frames` Samples der
    /// Datei). Das Brummen ist periodisch; läuft der Anfang vor dem eigentlichen
    /// Anfang noch einmal durch, sind die Kerben dort schon eingeschwungen.
    /// Danach muss die Quelle wieder ab Sample 0 gelesen werden.
    pub fn prime(&mut self, head: &[Vec<f32>]) {
        let mut copy: Vec<Vec<f32>> = head.to_vec();
        let frames = copy.first().map_or(0, Vec::len);
        self.process(&mut copy, frames);
        self.zero_run.iter_mut().for_each(|r| *r = 0);
    }
}

/// Lässt `x` durch alle Kerben laufen (Zustand je Kerbe bleibt erhalten).
fn filter(notches: &[[f64; 3]], states: &mut [[f64; 4]], x: &mut [f32]) {
    for (&[b0, b1, a2], st) in notches.iter().zip(states.iter_mut()) {
        let [mut x1, mut x2, mut y1, mut y2] = *st;
        for v in x.iter_mut() {
            let xn = *v as f64;
            let y = b0 * (xn + x2) + b1 * (x1 - y1) - a2 * y2;
            x2 = x1;
            x1 = xn;
            y2 = y1;
            y1 = y;
            *v = y as f32;
        }
        *st = [x1, x2, y1, y2];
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
        d.finish(forced, false)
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

    /// Sprache verdeckt schwache Harmonische die meiste Zeit; nur in der Pause
    /// sind sie sichtbar. Sobald das Brummen sicher erkannt ist, gehören sie dazu.
    #[test]
    fn weak_harmonics_are_included_when_speech_masks_them() {
        let (loud, quiet) = (RATE as usize * 11, RATE as usize * 5);
        let mut x = noise(loud, 0.3);
        x.extend(noise(quiet, 0.003));
        for h in 1..=4 {
            add_tone(&mut x, 50.0 * h as f64, 0.05);
        }
        for h in 5..=8 {
            add_tone(&mut x, 50.0 * h as f64, 0.006);
        }
        let p = detect(&x, None).expect("Brummen erkannt");
        let harmonics: Vec<u32> = p
            .frequencies_hz
            .iter()
            .map(|f| (f / p.fundamental_hz).round() as u32)
            .collect();
        assert_eq!(harmonics, (1..=8).collect::<Vec<_>>(), "{p:?}");
    }

    #[test]
    fn all_harmonics_up_to_1_khz_once_hum_is_detected() {
        let mut x = noise(RATE as usize * 8, 0.01);
        for h in [1.0, 2.0, 3.0] {
            add_tone(&mut x, 50.0 * h, 0.01 / h);
        }
        let mut d = HumDetector::new(RATE);
        for w in x.chunks_exact(hum_window(RATE)) {
            d.push(&[w.to_vec()]);
        }
        let p = d.finish(None, true).expect("Brummen erkannt");
        // Alle Vielfachen bis 1 kHz, lückenlos ab dem Grundton.
        let expected = (MAX_HARMONIC_HZ / p.fundamental_hz) as usize;
        assert!(expected >= 19, "{p:?}");
        assert_eq!(p.frequencies_hz.len(), expected, "{p:?}");
        assert!(
            p.frequencies_hz.iter().all(|&f| f <= MAX_HARMONIC_HZ),
            "{p:?}"
        );
        // Ohne Brummen bleibt es dabei: nichts wird gefiltert.
        let mut d = HumDetector::new(RATE);
        for w in noise(RATE as usize * 8, 0.05).chunks_exact(hum_window(RATE)) {
            d.push(&[w.to_vec()]);
        }
        assert_eq!(d.finish(None, true), None);
    }

    fn hum_signal(frames: usize) -> Vec<f32> {
        let mut x = noise(frames, 0.002);
        for h in 1..=4 {
            add_tone(&mut x, 50.0 * h as f64, 0.05 / h as f64);
        }
        x
    }

    #[test]
    fn digital_silence_after_hum_stays_silent() {
        let mut x = hum_signal(RATE as usize);
        x.extend(vec![0.0; RATE as usize / 2]);
        let cut = RATE as usize;
        let freqs = [50.0, 100.0, 150.0, 200.0];
        let mut buf = [x.clone()];
        // In kleinen Blöcken, damit auch Blockgrenzen in der Stille geprüft werden.
        let mut f = HumFilter::new(1, RATE, &freqs, 2.0);
        for start in (0..x.len()).step_by(777) {
            let end = (start + 777).min(x.len());
            let mut block = vec![buf[0][start..end].to_vec()];
            f.process(&mut block, end - start);
            buf[0][start..end].copy_from_slice(&block[0]);
        }
        let tail = &buf[0][cut + 2 * SILENCE_RUN..];
        assert!(
            tail.iter().all(|&v| v == 0.0),
            "Nachschwingen in der Stille"
        );
        // Die ersten Samples nach dem Abbruch schwingen kurz nach, aber klein.
        assert!(
            buf[0][cut..cut + 2 * SILENCE_RUN]
                .iter()
                .all(|v| v.abs() < 0.05)
        );
        // Kommt Signal zurück, wird wieder gefiltert (keine Dauerstille).
        let mut again = vec![hum_signal(RATE as usize / 2)];
        let n = again[0].len();
        f.process(&mut again, n);
        assert!(rms(&again[0][n / 2..]) < 0.01);
    }

    #[test]
    fn abrupt_end_of_hum_does_not_ring_out_loudly() {
        // Das Brummen bricht hart ab, danach bleibt leises Rauschen (keine exakte Stille).
        let mut x = hum_signal(RATE as usize);
        let cut = x.len();
        x.extend(noise(RATE as usize / 2, 0.0005));
        let mut buf = vec![x];
        let n = buf[0].len();
        HumFilter::new(1, RATE, &[50.0, 100.0, 150.0, 200.0], 2.0).process(&mut buf, n);
        // Ohne Begrenzung schwingen die Kerben hier mit rund 0,05 nach.
        let after = &buf[0][cut + RATE as usize / 100..];
        let peak = after.iter().fold(0f32, |m, v| m.max(v.abs()));
        assert!(peak < 0.005, "Nachschwingen {peak}");
    }

    #[test]
    fn priming_removes_the_start_up_transient() {
        let freqs = [50.0, 100.0, 150.0, 200.0];
        let x = hum_signal(RATE as usize * 3);
        let early = ..RATE as usize / 10;
        let run = |primed: bool| {
            let mut f = HumFilter::new(1, RATE, &freqs, 2.0);
            if primed {
                let k = HumFilter::prime_frames(RATE, 50.0, x.len() as u64);
                assert!(k > 0);
                f.prime(&[x[..k].to_vec()]);
            }
            let mut buf = vec![x.clone()];
            f.process(&mut buf, x.len());
            buf.remove(0)
        };
        let (cold, warm) = (run(false), run(true));
        let steady = rms(&cold[RATE as usize * 2..]);
        let (c, w) = (rms(&cold[early]), rms(&warm[early]));
        assert!(c > 5.0 * steady, "kalt {c} vs. eingeschwungen {steady}");
        assert!(
            w < 2.0 * steady,
            "aufgewärmt {w} vs. eingeschwungen {steady}"
        );
    }

    #[test]
    fn prime_frames_is_a_whole_number_of_periods() {
        assert_eq!(HumFilter::prime_frames(48_000, 50.0, u64::MAX), 72_000);
        assert_eq!(HumFilter::prime_frames(48_000, 50.0, 2_000), 1_920);
        assert_eq!(HumFilter::prime_frames(48_000, 50.0, 500), 0);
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
