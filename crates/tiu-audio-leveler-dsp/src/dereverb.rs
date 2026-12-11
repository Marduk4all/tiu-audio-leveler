//! Spektrale Unterdrückung des späten Nachhalls (Einkanal).
//!
//! Modell nach Lebart/Habets: Der späte Nachhall eines Frames entsteht aus dem
//! Signal, das mindestens `late_delay_ms` früher da war, und ist seitdem mit
//! der Abklingrate des Raumes abgeklungen (−60 dB nach `t60`). Daraus folgt
//! eine Schätzung seiner Leistung je Bin, rekursiv über alle früheren Frames:
//!
//! `λ_late(l) = e^(−2αR) · λ_late(l−1) + κ · 2αR · e^(−2α·Td) · S(l − Nd)`
//!
//! - `S` ist die zeit- und frequenzgeglättete Eingangsleistung,
//! - `α = 3·ln10/T60`, `R` der Frame-Abstand (`2αR = 6·ln10·R/T60`),
//! - `κ = 1/(1 + DRR)` der Nachhallanteil (aus `drr_db`),
//! - `Td` die Verzögerung zwischen frühem und spätem Nachhall (Default 50 ms).
//!
//! Die Rekursion ist wichtig: Nach einem Sprachende klingt die Schätzung mit der
//! Raumabklingrate weiter und deckt so die ganze Hallfahne ab. Eine Schätzung
//! nur aus dem um `Td` verzögerten Frame verliert die Fahne nach `Td`.
//!
//! Die Gain-Regel ist dieselbe wie im Denoiser: Wiener-Gain mit
//! Decision-Directed-SNR, Gain-Untergrenze und Zeitglättung (sofortiger
//! Anstieg, langsames Absinken). `T60` und `amount` lassen sich je Frame
//! ändern, damit ein Detektor die Stufe adaptiv steuern und stufenlos
//! ein- und ausblenden kann: `amount = 0` lässt das Signal bitgenau durch.
//!
//! Der frühe Nachhall (< 50 ms) bleibt absichtlich erhalten; er klingt nach
//! „Raum“, nicht nach „Hall“, und seine Entfernung erzeugt Artefakte.

use crate::stft::Complex32;

/// Größte erlaubte Stärke (200 %).
pub const MAX_AMOUNT: f64 = 2.0;

#[derive(Debug, Clone, Copy)]
pub struct DereverbParams {
    /// Nachhallzeit T60 in Sekunden (laufend per [`SpectralDereverb::set_t60`] änderbar).
    pub t60: f64,
    /// Verhältnis Direktschall zu Nachhall in dB; bestimmt den Nachhallanteil κ.
    /// Kleiner = hallig = stärkere Unterdrückung.
    pub drr_db: f64,
    /// Grenze zwischen frühem und spätem Nachhall in Millisekunden.
    pub late_delay_ms: f64,
    /// Faktor auf die geschätzte Nachhallleistung (Oversubtraction).
    pub oversubtraction: f64,
    /// Maximale Absenkung in dB.
    pub reduction_db: f64,
    /// Glättungsfaktor des Decision-Directed-Schätzers.
    pub dd_alpha: f64,
    /// Zeitkonstante, mit der der Gain absinkt (ms). Anstieg ist sofort.
    pub release_ms: f64,
    /// Zeitkonstante der Leistungsglättung (ms).
    pub smooth_ms: f64,
}

impl Default for DereverbParams {
    fn default() -> Self {
        Self::medium()
    }
}

impl DereverbParams {
    /// Schonend: wenig Eingriff in die Sprache, hörbar aber dezent.
    pub fn mild() -> Self {
        DereverbParams {
            t60: 0.6,
            drr_db: -3.0,
            late_delay_ms: 50.0,
            oversubtraction: 1.5,
            reduction_db: 15.0,
            dd_alpha: 0.92,
            release_ms: 60.0,
            smooth_ms: 25.0,
        }
    }

    /// Mittel: Hallfahnen deutlich kürzer, leichte Eingriffe in die Sprache.
    pub fn medium() -> Self {
        DereverbParams {
            drr_db: -6.0,
            oversubtraction: 3.0,
            reduction_db: 25.0,
            dd_alpha: 0.8,
            ..Self::mild()
        }
    }

    /// Stark: Hallfahnen in Pausen fast weg, dafür hörbar stärkere Eingriffe
    /// in die Sprache (Pegel sinkt um einige dB, mehr Artefakte).
    pub fn strong() -> Self {
        DereverbParams {
            drr_db: -8.0,
            oversubtraction: 5.0,
            reduction_db: 30.0,
            dd_alpha: 0.7,
            release_ms: 40.0,
            ..Self::mild()
        }
    }
}

pub struct SpectralDereverb {
    p: DereverbParams,
    bins: usize,
    /// Verzögerung in Frames (≥ 1).
    nd: usize,
    /// Ringpuffer der geglätteten Leistung, je Kanal `nd + 1` Frames.
    hist: Vec<Vec<Vec<f32>>>,
    /// Rekursiv geschätzte Leistung des späten Nachhalls je Kanal und Bin.
    late: Vec<Vec<f32>>,
    head: usize,
    smooth: Vec<Vec<f32>>,
    prev_clean: Vec<Vec<f32>>,
    prev_gain: Vec<Vec<f32>>,
    pow: Vec<f32>,
    fsm: Vec<f32>,
    gmin: f32,
    rel: f32,
    beta: f32,
    /// Abklingfaktor der Rekursion je Frame, `e^(−2αR)`.
    decay1: f32,
    /// Gewicht von `S(l − Nd)`: κ · Oversubtraction · 2αR · e^(−2α·Td).
    weight: f32,
    amount: f32,
    frames: u64,
}

impl SpectralDereverb {
    pub fn new(channels: usize, bins: usize, hop_seconds: f64, p: DereverbParams) -> Self {
        let nd = ((p.late_delay_ms / 1000.0 / hop_seconds).round() as usize).max(1);
        let gmin = 10f64.powf(-p.reduction_db / 20.0) as f32;
        let mut d = SpectralDereverb {
            bins,
            nd,
            hist: vec![vec![vec![0.0; bins]; nd + 1]; channels],
            late: vec![vec![0.0; bins]; channels],
            head: 0,
            smooth: vec![vec![0.0; bins]; channels],
            prev_clean: vec![vec![0.0; bins]; channels],
            prev_gain: vec![vec![1.0; bins]; channels],
            pow: vec![0.0; bins],
            fsm: vec![0.0; bins],
            gmin,
            rel: (-hop_seconds / (p.release_ms.max(0.1) / 1000.0)).exp() as f32,
            beta: (-hop_seconds / (p.smooth_ms.max(0.1) / 1000.0)).exp() as f32,
            decay1: 0.0,
            weight: 0.0,
            amount: 1.0,
            frames: 0,
            p,
        };
        d.update_coeff(hop_seconds);
        d
    }

    fn update_coeff(&mut self, hop_seconds: f64) {
        let t60 = self.p.t60.max(0.05);
        let td = self.nd as f64 * hop_seconds;
        let per_frame = 6.0 * 10f64.ln() * hop_seconds / t60; // 2αR
        let kappa = 1.0 / (1.0 + 10f64.powf(self.p.drr_db / 10.0));
        self.decay1 = (-per_frame).exp() as f32;
        self.weight =
            (kappa * self.p.oversubtraction * per_frame * 10f64.powf(-6.0 * td / t60)) as f32;
    }

    /// Setzt die Nachhallzeit (Sekunden) für die folgenden Frames.
    pub fn set_t60(&mut self, t60: f64, hop_seconds: f64) {
        self.p.t60 = t60;
        self.update_coeff(hop_seconds);
    }

    /// Setzt das Verhältnis Direktschall zu Nachhall (dB) für die folgenden Frames.
    pub fn set_drr_db(&mut self, drr_db: f64, hop_seconds: f64) {
        self.p.drr_db = drr_db;
        self.update_coeff(hop_seconds);
    }

    /// Stärke: 0 = Durchlass (Gain exakt 1), 1 = Wirkung der gewählten Voreinstellung.
    /// Der Gain wird in dB mit diesem Faktor skaliert. Werte über 1 überschießen,
    /// z. B. 1,3 = 130 %: Absenkungen werden 1,3-fach tiefer, auch unter der
    /// Gain-Untergrenze `reduction_db`. Erlaubt sind 0 bis [`MAX_AMOUNT`].
    pub fn set_amount(&mut self, amount: f64) {
        self.amount = amount.clamp(0.0, MAX_AMOUNT) as f32;
    }

    pub fn amount(&self) -> f32 {
        self.amount
    }

    /// Verzögerung zwischen frühem und spätem Nachhall in Frames.
    pub fn delay_frames(&self) -> usize {
        self.nd
    }

    /// Verarbeitet einen Frame (alle Kanäle) in place.
    pub fn process(&mut self, spectra: &mut [Vec<Complex32>]) {
        let bins = self.bins;
        let slot_now = self.head;
        // Der Ring hat nd+1 Plätze; der Platz nach `head` ist der älteste (l − Nd).
        let slot_old = (self.head + 1) % (self.nd + 1);
        let first = self.frames == 0;
        for (c, s) in spectra.iter_mut().enumerate() {
            // 1. Leistung, über drei Bins geglättet (senkt die Varianz der Schätzung).
            for k in 0..bins {
                self.pow[k] = s[k].norm_sqr();
            }
            for k in 0..bins {
                let a = self.pow[k.saturating_sub(1)];
                let b = self.pow[k];
                let d = self.pow[(k + 1).min(bins - 1)];
                self.fsm[k] = 0.25 * a + 0.5 * b + 0.25 * d;
            }
            // 2. Zeitglättung → S(l). Erst den alten Wert lesen, dann den Slot
            //    überschreiben (bei nd = 1 sind `slot_now` und `slot_old` verschieden,
            //    aber `slot_old` darf nicht vor dem Lesen überschrieben werden).
            let beta = if first { 0.0 } else { self.beta };
            let a = self.p.dd_alpha as f32;
            let amount = self.amount;
            for k in 0..bins {
                let late = self.decay1 * self.late[c][k] + self.weight * self.hist[c][slot_old][k];
                self.late[c][k] = late;
                let lam = late.max(1e-20);
                let v = beta * self.smooth[c][k] + (1.0 - beta) * self.fsm[k];
                self.smooth[c][k] = v;
                self.hist[c][slot_now][k] = v;

                // 3. Gain aus geschätzter Nachhallleistung.
                let pw = self.pow[k];
                let ml = (pw / lam - 1.0).max(0.0);
                let xi = if first {
                    ml
                } else {
                    a * self.prev_clean[c][k] / lam + (1.0 - a) * ml
                };
                let mut g = (xi / (1.0 + xi)).max(self.gmin);
                // Zeitglättung: sofortiger Anstieg, langsames Absinken.
                let prev = self.prev_gain[c][k];
                if g < prev {
                    g += (prev - g) * self.rel;
                }
                let g = g.clamp(self.gmin, 1.0);
                self.prev_gain[c][k] = g;
                self.prev_clean[c][k] = g * g * pw;
                let applied = if amount == 1.0 {
                    g
                } else if amount <= 0.0 {
                    1.0
                } else {
                    (amount * g.ln()).exp()
                };
                s[k] *= applied;
            }
        }
        // Der älteste Platz wird im nächsten Frame der neue.
        self.head = slot_old;
        self.frames += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(p: f32, bins: usize) -> Vec<Vec<Complex32>> {
        vec![vec![Complex32::new(p.sqrt(), 0.0); bins]]
    }

    #[test]
    fn amount_zero_is_bit_exact_passthrough() {
        let mut d = SpectralDereverb::new(1, 32, 0.01, DereverbParams::default());
        d.set_amount(0.0);
        for f in 0..50 {
            let mut s = flat(1.0 + (f % 7) as f32, 32);
            let before = s.clone();
            d.process(&mut s);
            assert_eq!(s, before);
        }
    }

    #[test]
    fn tail_after_burst_is_attenuated_more_than_burst() {
        let bins = 32;
        let mut d = SpectralDereverb::new(1, bins, 0.01, DereverbParams::default());
        // Stationärer Anteil, dann ein Sprung nach unten (Sprachende): die
        // Schätzung sieht noch die alte Leistung und senkt den Rest ab.
        let mut g_burst = 0.0;
        for _ in 0..60 {
            let mut s = flat(1.0e4, bins);
            d.process(&mut s);
            g_burst = s[0][8].norm_sqr() / 1.0e4;
        }
        let mut g_tail = 1.0;
        for _ in 0..4 {
            let mut s = flat(1.0e3, bins); // −10 dB gegenüber dem Burst
            d.process(&mut s);
            g_tail = s[0][8].norm_sqr() / 1.0e3;
        }
        assert!(g_tail < g_burst, "burst {g_burst} tail {g_tail}");
        assert!(g_tail < 0.5, "Hallfahne nicht abgesenkt: {g_tail}");
    }

    #[test]
    fn amount_above_one_overshoots_below_the_floor() {
        let bins = 32;
        let run = |amount: f64| -> f32 {
            let mut d = SpectralDereverb::new(1, bins, 0.01, DereverbParams::default());
            d.set_amount(amount);
            let mut g = 1.0;
            for _ in 0..60 {
                let mut s = flat(1.0e4, bins);
                d.process(&mut s);
                g = s[0][8].norm_sqr() / 1.0e4;
            }
            for _ in 0..30 {
                let mut s = flat(1.0, bins); // Pegelsprung auf −40 dB
                d.process(&mut s);
                g = s[0][8].norm_sqr();
            }
            g.sqrt()
        };
        let (g1, g13) = (run(1.0), run(1.3));
        let floor = 10f32.powf(-25.0 / 20.0);
        assert!(
            g1 >= floor * 0.99,
            "bei 100 % nie unter der Untergrenze: {g1}"
        );
        assert!(g13 < g1, "130 % muss tiefer absenken: {g13} gegen {g1}");
        assert!(g13 >= floor.powf(1.3) * 0.99, "Untergrenze^1,3: {g13}");
        assert_eq!(run(5.0), run(MAX_AMOUNT), "Stärke wird auf 200 % begrenzt");
    }

    #[test]
    fn gain_stays_within_bounds() {
        let bins = 64;
        let p = DereverbParams {
            reduction_db: 9.0,
            ..Default::default()
        };
        let mut d = SpectralDereverb::new(2, bins, 0.01, p);
        for f in 0..200 {
            let pw: Vec<f32> = (0..bins)
                .map(|k| (((k * 5 + f * 11) % 23) as f32 + 0.1) * 3.0)
                .collect();
            let mk =
                || -> Vec<Complex32> { pw.iter().map(|v| Complex32::new(v.sqrt(), 0.0)).collect() };
            let mut s = vec![mk(), mk()];
            d.process(&mut s);
            for (c, ch) in s.iter().enumerate() {
                for (k, v) in ch.iter().enumerate() {
                    let g = v.re / pw[k].sqrt();
                    assert!((0.354..=1.0001).contains(&g), "c{c} k{k}: {g}");
                }
            }
        }
    }
}
