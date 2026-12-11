//! Synthetische Raumimpulsantworten und Hall-Messgrößen für Dereverb-Tests.
//!
//! Modell: Direktschall `h[0] = 1`, danach ab 2,5 ms ein diffuser Nachhall aus
//! gaußähnlichem Rauschen mit exponentiell abklingender Hüllkurve
//! (−60 dB nach `t60` Sekunden). Das Verhältnis der Energien von Direktschall
//! zu Nachhall (DRR) ist einstellbar. Das ist das Modell, auf dem auch die
//! klassischen Schätzer (Polack, Habets, Ratnam) aufbauen. Es ersetzt keine
//! gemessenen Räume, taugt aber für reproduzierbare Tests.

use crate::Rng;
use realfft::RealFftPlanner;

/// Raumimpulsantwort mit bekanntem `t60` (Sekunden) und `drr_db`.
/// Länge: `1,3 · t60` plus Reserve, damit der Abfall vollständig enthalten ist.
pub fn synth_rir(rate: u32, t60: f64, drr_db: f64, seed: u64) -> Vec<f32> {
    let fs = rate as f64;
    let len = ((t60 * 1.3).max(0.1) * fs) as usize + 1;
    let onset = (0.0025 * fs) as usize;
    let rho = 3.0 * 10f64.ln() / (t60 * fs); // Amplitudenabfall je Sample
    let mut rng = Rng::new(seed);
    let mut h = vec![0f64; len];
    let mut e_rev = 0.0;
    for (n, v) in h.iter_mut().enumerate().skip(onset) {
        // Summe von vier Gleichverteilungen ≈ Gauß.
        let g = (rng.uniform() + rng.uniform() + rng.uniform() + rng.uniform()) * 0.5;
        *v = g * (-rho * (n - onset) as f64).exp();
        e_rev += *v * *v;
    }
    let target = 10f64.powf(-drr_db / 10.0); // Energie des Nachhalls bei E_direkt = 1
    let scale = (target / e_rev.max(1e-30)).sqrt();
    for v in h.iter_mut() {
        *v *= scale;
    }
    h[0] = 1.0;
    h.into_iter().map(|v| v as f32).collect()
}

/// Faltung per FFT (f64). Ergebnis hat die Länge von `x` (Nachlauf abgeschnitten).
pub fn convolve(x: &[f32], h: &[f32]) -> Vec<f32> {
    let n = (x.len() + h.len()).next_power_of_two();
    let mut planner = RealFftPlanner::<f64>::new();
    let fwd = planner.plan_fft_forward(n);
    let inv = planner.plan_fft_inverse(n);
    let mut a = vec![0f64; n];
    let mut b = vec![0f64; n];
    for (d, s) in a.iter_mut().zip(x) {
        *d = *s as f64;
    }
    for (d, s) in b.iter_mut().zip(h) {
        *d = *s as f64;
    }
    let mut fa = fwd.make_output_vec();
    let mut fb = fwd.make_output_vec();
    fwd.process(&mut a, &mut fa).expect("FFT-Größe passt");
    fwd.process(&mut b, &mut fb).expect("FFT-Größe passt");
    for (p, q) in fa.iter_mut().zip(&fb) {
        *p *= *q;
    }
    let mut out = vec![0f64; n];
    inv.process(&mut fa, &mut out).expect("FFT-Größe passt");
    let norm = 1.0 / n as f64;
    out[..x.len()].iter().map(|v| (v * norm) as f32).collect()
}

/// Nur der frühe Teil der Impulsantwort (Direktschall und frühe Reflexionen,
/// Standard-Referenz für Dereverb-Metriken: 50 ms).
pub fn early_part(h: &[f32], rate: u32, early_ms: f64) -> Vec<f32> {
    let n = ((early_ms / 1000.0 * rate as f64) as usize).min(h.len());
    h[..n].to_vec()
}

/// Signal-zu-Hall-Verhältnis in dB: Energie der Referenz gegenüber der
/// Energie der Abweichung `test − reference`. Beide Signale müssen ausgerichtet
/// sein. Höher ist besser.
pub fn srr_db(reference: &[f32], test: &[f32]) -> f64 {
    let n = reference.len().min(test.len());
    let mut num = 0f64;
    let mut den = 0f64;
    for i in 0..n {
        let r = reference[i] as f64;
        let d = test[i] as f64 - r;
        num += r * r;
        den += d * d;
    }
    10.0 * (num.max(1e-30) / den.max(1e-30)).log10()
}

/// Verhältnis der mittleren Leistung in Lücken zur mittleren Leistung in
/// aktiven Abschnitten (dB). `active` stammt aus `SpeechSignal::active`.
/// Zeigt, wie viel Hallfahne in den Pausen steht; `skip_ms` lässt den Anfang
/// jeder Lücke aus, damit die normale Ausklingzeit nicht mitzählt.
pub fn gap_to_active_db(x: &[f32], active: &[(usize, usize)], rate: u32, skip_ms: f64) -> f64 {
    let skip = (skip_ms / 1000.0 * rate as f64) as usize;
    let mut act = (0f64, 0usize);
    let mut gap = (0f64, 0usize);
    let mut pos = 0usize;
    let add = |acc: &mut (f64, usize), s: usize, e: usize| {
        for v in &x[s.min(x.len())..e.min(x.len())] {
            acc.0 += (*v as f64).powi(2);
            acc.1 += 1;
        }
    };
    for &(s, e) in active {
        if s > pos {
            add(&mut gap, (pos + skip).min(s), s);
        }
        add(&mut act, s, e);
        pos = e;
    }
    let pa = act.0 / act.1.max(1) as f64;
    let pg = gap.0 / gap.1.max(1) as f64;
    10.0 * (pg.max(1e-30) / pa.max(1e-30)).log10()
}
