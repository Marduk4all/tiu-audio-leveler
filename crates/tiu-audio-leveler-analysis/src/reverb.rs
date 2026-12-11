//! Blinde Hall-Erkennung: Nachhallzeit (T60) aus freien Abklingphasen der Sprache.
//!
//! Verfahren (Einkanal, ohne Vorwissen):
//! 1. Pro STFT-Frame wird die Leistung im Sprachband (200 Hz–4 kHz) summiert.
//! 2. In der Pegelkurve (dB) werden **freie Abklingphasen** gesucht: ein Pegelmaximum
//!    (Sprachende), danach ein monotones Abfallen, das nicht von einem neuen Einsatz
//!    oder vom Rauschboden unterbrochen wird.
//! 3. Eine Gerade durch die Phase liefert die Abklingrate; `T60 = 60 dB / Steigung`.
//! 4. Die Sprecherstimme selbst klingt schneller ab als der Raum, jede Phase liefert
//!    also eine **Untergrenze** für T60. Ein hohes Perzentil über viele Phasen
//!    (Ansatz wie bei Ratnam et al. und im ACE-Challenge-Umfeld) trifft den Raum.
//! 5. Über die Datei gleitet ein Zeitfenster; daraus entstehen T60-Verlauf,
//!    Konfidenz und die Stärke („Amount“) für die Dereverb-Stufe. So schaltet sich die
//!    Stufe bei trockenem Material ab und bei Raumwechseln nach.
//!
//! Die Analyse arbeitet offline in Pass 1 und braucht nur eine Zahl je Frame.

use tiu_audio_leveler_dsp::Complex32;

#[derive(Debug, Clone, Copy)]
pub struct ReverbParams {
    /// Unterer und oberer Rand des ausgewerteten Bandes (Hz).
    pub band_hz: (f64, f64),
    /// Mindestabstand des Pegelmaximums zum Rauschboden (dB).
    pub min_peak_snr_db: f64,
    /// Die Gerade beginnt, sobald der Pegel so weit unter dem Maximum liegt (dB).
    pub fit_start_db: f64,
    /// Die Phase endet spätestens, wenn der Pegel so weit unter dem Maximum liegt (dB).
    pub fit_end_db: f64,
    /// Mindestabstand der Phase zum Rauschboden am Ende (dB).
    pub floor_margin_db: f64,
    /// Mindestens überstrichener Pegelabfall (dB), sonst ist die Steigung unsicher.
    pub min_drop_db: f64,
    /// Mindestlänge in Frames.
    pub min_frames: usize,
    /// Anstieg über das laufende Minimum, ab dem ein neuer Einsatz erkannt wird (dB).
    pub onset_rise_db: f64,
    /// Mindest-R² der Geradenanpassung.
    pub min_r2: f64,
}

impl Default for ReverbParams {
    fn default() -> Self {
        ReverbParams {
            band_hz: (200.0, 4000.0),
            min_peak_snr_db: 25.0,
            fit_start_db: 3.0,
            fit_end_db: 30.0,
            floor_margin_db: 8.0,
            min_drop_db: 12.0,
            min_frames: 6,
            onset_rise_db: 3.0,
            min_r2: 0.85,
        }
    }
}

/// Eine ausgewertete freie Abklingphase.
#[derive(Debug, Clone, Copy)]
pub struct DecaySegment {
    /// Erster Frame der Anpassung.
    pub start: usize,
    pub frames: usize,
    /// Aus der Steigung abgeleitetes T60 in Sekunden.
    pub t60: f64,
    pub r2: f64,
    /// Überstrichener Pegelabfall in dB.
    pub drop_db: f64,
}

pub struct ReverbAnalyzer {
    p: ReverbParams,
    lo: usize,
    hi: usize,
    hop_s: f64,
    power: Vec<f64>,
}

impl ReverbAnalyzer {
    pub fn new(sample_rate: u32, fft_size: usize, hop_seconds: f64, p: ReverbParams) -> Self {
        let bin_hz = sample_rate as f64 / fft_size as f64;
        let bins = fft_size / 2 + 1;
        let lo = ((p.band_hz.0 / bin_hz).round() as usize).clamp(1, bins - 1);
        let hi = ((p.band_hz.1 / bin_hz).round() as usize).clamp(lo + 1, bins);
        ReverbAnalyzer {
            p,
            lo,
            hi,
            hop_s: hop_seconds,
            power: Vec::new(),
        }
    }

    /// Nimmt einen Frame (alle Kanäle) auf. Die Reihenfolge entspricht den STFT-Frames.
    pub fn push(&mut self, spectra: &[Vec<Complex32>]) {
        let mut sum = 0f64;
        for s in spectra {
            for v in &s[self.lo..self.hi] {
                sum += v.norm_sqr() as f64;
            }
        }
        self.power.push(sum / spectra.len().max(1) as f64);
    }

    pub fn frames(&self) -> usize {
        self.power.len()
    }

    pub fn finish(self) -> ReverbAnalysis {
        let n = self.power.len();
        // Pegel in dB, über drei Frames geglättet (Leistungsmittel).
        let level: Vec<f64> = (0..n)
            .map(|i| {
                let a = self.power[i.saturating_sub(1)];
                let b = self.power[i];
                let c = self.power[(i + 1).min(n - 1)];
                10.0 * ((a + 2.0 * b + c) / 4.0 + 1e-20).log10()
            })
            .collect();
        let floor_db = percentile(&level, 0.05);
        let segments = find_segments(&level, floor_db, self.hop_s, &self.p);
        ReverbAnalysis {
            hop_s: self.hop_s,
            frames: n,
            floor_db,
            segments,
        }
    }
}

fn percentile(v: &[f64], q: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    s[((s.len() - 1) as f64 * q).round() as usize]
}

fn find_segments(level: &[f64], floor_db: f64, hop_s: f64, p: &ReverbParams) -> Vec<DecaySegment> {
    let n = level.len();
    let mut out = Vec::new();
    let mut i = 2;
    while i + 2 < n {
        let is_peak = level[i] >= level[i - 1]
            && level[i] >= level[i - 2]
            && level[i] > level[i + 1]
            && level[i] >= level[(i + 2).min(n - 1)];
        if !is_peak || level[i] < floor_db + p.min_peak_snr_db {
            i += 1;
            continue;
        }
        let peak = level[i];
        let mut min_so_far = peak;
        let mut end = i;
        let mut j = i + 1;
        while j < n {
            let l = level[j];
            if l > min_so_far + p.onset_rise_db {
                break; // neuer Einsatz
            }
            if l < floor_db + p.floor_margin_db || l < peak - p.fit_end_db {
                break; // Rauschboden bzw. weit genug abgefallen
            }
            min_so_far = min_so_far.min(l);
            end = j;
            j += 1;
        }
        // Anpassung ab dem ersten Frame, der `fit_start_db` unter dem Maximum liegt.
        let start = (i + 1..=end).find(|&k| level[k] <= peak - p.fit_start_db);
        if let Some(start) = start {
            let len = end + 1 - start;
            let drop = level[start] - level[end];
            if len >= p.min_frames
                && drop >= p.min_drop_db
                && let Some((slope, r2)) = fit_line(&level[start..=end])
                && slope < 0.0
                && r2 >= p.min_r2
            {
                out.push(DecaySegment {
                    start,
                    frames: len,
                    t60: 60.0 / (-slope / hop_s),
                    r2,
                    drop_db: drop,
                });
            }
        }
        i = end.max(i) + 1;
    }
    out
}

/// Ausgleichsgerade `y = a + s·x`; liefert Steigung je Frame und R².
fn fit_line(y: &[f64]) -> Option<(f64, f64)> {
    let n = y.len() as f64;
    if y.len() < 3 {
        return None;
    }
    let mx = (n - 1.0) / 2.0;
    let my = y.iter().sum::<f64>() / n;
    let (mut sxx, mut sxy, mut syy) = (0.0, 0.0, 0.0);
    for (i, v) in y.iter().enumerate() {
        let dx = i as f64 - mx;
        let dy = v - my;
        sxx += dx * dx;
        sxy += dx * dy;
        syy += dy * dy;
    }
    if sxx <= 0.0 || syy <= 1e-12 {
        return None;
    }
    Some((sxy / sxx, sxy * sxy / (sxx * syy)))
}

/// Ergebnis der Analyse einer ganzen Datei.
#[derive(Debug, Clone)]
pub struct ReverbAnalysis {
    pub hop_s: f64,
    pub frames: usize,
    pub floor_db: f64,
    pub segments: Vec<DecaySegment>,
}

/// Schätzung für einen Zeitbereich.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReverbEstimate {
    pub t60: f64,
    /// 0…1, wächst mit der Zahl der Abklingphasen und ihrer Einheitlichkeit.
    pub confidence: f64,
    pub segments: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct TimelineParams {
    /// Halbe Breite des gleitenden Fensters in Sekunden.
    pub window_s: f64,
    /// Welches Perzentil der T60-Kandidaten gilt als Raum (0,5…0,9).
    pub percentile: f64,
    /// Ab so vielen Abklingphasen im Fenster ist die Konfidenz voll.
    pub full_confidence_segments: usize,
    /// Mindestzahl an Phasen für überhaupt eine Aussage.
    pub min_segments: usize,
    /// Unterhalb dieses T60 (s) ist der Raum „trocken“: Stärke 0.
    pub t60_off: f64,
    /// Ab diesem T60 (s) ist die Stärke voll.
    pub t60_full: f64,
    /// Abstand der Stützstellen in Sekunden.
    pub step_s: f64,
    /// Höchste Änderung der Stärke je Sekunde (sanftes Ein- und Ausblenden).
    pub max_slew_per_s: f64,
}

impl Default for TimelineParams {
    fn default() -> Self {
        TimelineParams {
            window_s: 15.0,
            percentile: 0.6,
            full_confidence_segments: 10,
            min_segments: 3,
            t60_off: 0.25,
            t60_full: 0.6,
            step_s: 0.5,
            max_slew_per_s: 0.25,
        }
    }
}

impl ReverbAnalysis {
    /// Schätzung über die ganze Datei (oder `None` bei zu wenig Material).
    pub fn global(&self, tp: &TimelineParams) -> Option<ReverbEstimate> {
        self.estimate(0, self.frames, tp)
    }

    fn estimate(&self, from: usize, to: usize, tp: &TimelineParams) -> Option<ReverbEstimate> {
        let mut cands: Vec<(f64, f64)> = self
            .segments
            .iter()
            .filter(|s| s.start >= from && s.start < to)
            .map(|s| (s.t60, s.r2))
            .collect();
        if cands.len() < tp.min_segments {
            return None;
        }
        cands.sort_by(|a, b| a.0.total_cmp(&b.0));
        let idx = ((cands.len() - 1) as f64 * tp.percentile).round() as usize;
        let t60 = cands[idx].0;
        // Einheitlichkeit: Verhältnis des oberen zum mittleren Quartil.
        let q50 = cands[(cands.len() - 1) / 2].0;
        let spread = (t60 / q50.max(1e-3)).clamp(1.0, 4.0);
        let count_conf = (cands.len() as f64 / tp.full_confidence_segments as f64).min(1.0);
        let confidence = count_conf * (1.0 - (spread - 1.0) / 3.0).clamp(0.3, 1.0);
        Some(ReverbEstimate {
            t60,
            confidence,
            segments: cands.len(),
        })
    }

    /// Zeitverlauf von T60 und Dereverb-Stärke.
    pub fn timeline(&self, tp: &TimelineParams) -> ReverbTimeline {
        let step = ((tp.step_s / self.hop_s).round() as usize).max(1);
        let half = (tp.window_s / self.hop_s).round() as usize;
        let points = self.frames.div_ceil(step).max(1);
        let mut t60 = Vec::with_capacity(points);
        let mut amount = Vec::with_capacity(points);
        let mut last_t60 = None::<f64>;
        let mut prev_amt = 0.0f64;
        let slew = tp.max_slew_per_s * step as f64 * self.hop_s;
        for p in 0..points {
            let center = p * step;
            let est = self.estimate(center.saturating_sub(half), center + half, tp);
            let (t, conf) = match est {
                Some(e) => {
                    last_t60 = Some(e.t60);
                    (e.t60, e.confidence)
                }
                // Keine Aussage: letzten Wert halten, Stärke abklingen lassen.
                None => (last_t60.unwrap_or(0.0), 0.0),
            };
            let target = wet_score(t, tp) * conf;
            let a = prev_amt + (target - prev_amt).clamp(-slew, slew);
            prev_amt = a;
            t60.push(t as f32);
            amount.push(a as f32);
        }
        ReverbTimeline {
            step_frames: step,
            t60,
            amount,
        }
    }
}

/// 0 bei trockenem Raum, 1 bei deutlichem Hall, dazwischen weich (smoothstep).
fn wet_score(t60: f64, tp: &TimelineParams) -> f64 {
    let x = ((t60 - tp.t60_off) / (tp.t60_full - tp.t60_off).max(1e-6)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Stützstellen für T60 und Stärke, linear interpoliert abrufbar.
#[derive(Debug, Clone)]
pub struct ReverbTimeline {
    pub step_frames: usize,
    pub t60: Vec<f32>,
    pub amount: Vec<f32>,
}

impl ReverbTimeline {
    fn interp(v: &[f32], step: usize, frame: usize) -> f64 {
        let x = frame as f64 / step as f64;
        let i = (x.floor() as usize).min(v.len() - 1);
        let j = (i + 1).min(v.len() - 1);
        let f = x - i as f64;
        v[i] as f64 * (1.0 - f) + v[j] as f64 * f
    }

    /// T60 (Sekunden) am Frame.
    pub fn t60_at(&self, frame: usize) -> f64 {
        Self::interp(&self.t60, self.step_frames, frame)
    }

    /// Dereverb-Stärke 0…1 am Frame.
    pub fn amount_at(&self, frame: usize) -> f64 {
        Self::interp(&self.amount, self.step_frames, frame).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pegelkurve mit exponentiellem Abfall nach einem Sprachende.
    fn decay_level(t60: f64, hop_s: f64) -> Vec<f64> {
        let mut l = vec![-80.0; 20];
        l.extend(vec![-20.0; 15]);
        let slope = -60.0 / t60 * hop_s;
        for k in 1..400 {
            l.push((-20.0 + slope * k as f64).max(-80.0));
        }
        l
    }

    #[test]
    fn clean_exponential_decay_gives_exact_t60() {
        let hop = 0.0107;
        for t60 in [0.3, 0.6, 1.0] {
            let lv = decay_level(t60, hop);
            let floor = percentile(&lv, 0.05);
            let segs = find_segments(&lv, floor, hop, &ReverbParams::default());
            assert!(!segs.is_empty(), "t60 {t60}: keine Phase");
            assert!(
                (segs[0].t60 / t60 - 1.0).abs() < 0.03,
                "t60 {t60}: {}",
                segs[0].t60
            );
        }
    }

    #[test]
    fn fit_line_recovers_slope() {
        let y: Vec<f64> = (0..20).map(|i| -3.0 * i as f64 + 5.0).collect();
        let (s, r2) = fit_line(&y).unwrap();
        assert!((s + 3.0).abs() < 1e-9 && r2 > 0.999999);
    }

    #[test]
    fn wet_score_is_monotonic_and_bounded() {
        let tp = TimelineParams::default();
        let mut prev = -1.0;
        for i in 0..=200 {
            let w = wet_score(i as f64 * 0.01, &tp);
            assert!((0.0..=1.0).contains(&w) && w >= prev);
            prev = w;
        }
        assert_eq!(wet_score(0.1, &tp), 0.0);
        assert_eq!(wet_score(1.5, &tp), 1.0);
    }

    #[test]
    fn no_segments_means_no_amount() {
        let a = ReverbAnalysis {
            hop_s: 0.01,
            frames: 6000,
            floor_db: -80.0,
            segments: vec![],
        };
        let tl = a.timeline(&TimelineParams::default());
        assert!(tl.amount.iter().all(|v| *v == 0.0));
    }
}
