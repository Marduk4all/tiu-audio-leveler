//! KI-Rauschminderung mit DeepFilterNet3 (MIT/Apache-2.0, Modell eingebettet).
//!
//! Das Modell arbeitet nur mit 48 kHz und hat eine feste Latenz. [`AiDenoiser`]
//! nimmt planare Blöcke beliebiger Größe an, gleicht die Latenz aus und liefert
//! am Ende genau so viele Frames, wie hineingegangen sind.
//!
//! Die Inferenz ist reines Rust (tract) und auf einer Maschine reproduzierbar;
//! zwischen Prozessoren und Betriebssystemen können Ergebnisse in den letzten
//! Bits abweichen.

use deep_filter::tract::{DfParams, DfTract, RuntimeParams};
use ndarray::{Array2, Axis};

/// Feste Abtastrate des Modells.
pub const MODEL_RATE: u32 = 48_000;
/// Obergrenze der Absenkung; ab hier gilt „unbegrenzt“.
pub const MAX_REDUCTION_DB: f32 = 100.0;

/// Wie das Modell zwischen seinen Verarbeitungsarten umschaltet.
///
/// DeepFilterNet schätzt je Frame den lokalen Signal-Rausch-Abstand und wählt
/// danach: Maske auf null (nur Rauschen), Stufe 1 + 2 (normal), nur Stufe 1
/// (wenig Rauschen) oder gar nichts (sauber). Häufiges Umschalten mitten im Wort
/// kann abgehackt klingen; die festen Modi unterbinden es.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AiMode {
    /// Das Modell entscheidet je Frame (Voreinstellung des Modells).
    #[default]
    Auto,
    /// Wie `Auto`, lässt aber nie „sauber, nichts tun“ zu und schaltet nicht
    /// auf Stufe 1 allein; Pausen werden weiter auf null gesetzt.
    Smooth,
    /// Immer Stufe 1 + 2, auch in Pausen (keine Nullmaske).
    Full,
    /// Immer nur Stufe 1 (Gain je Frequenzband, ohne Deep Filtering).
    GainOnly,
}

impl AiMode {
    /// Schwellen (`min_db`, `max_db_erb`, `max_db_df`) in dB lokalem SNR.
    fn thresholds(self) -> Option<(f32, f32, f32)> {
        match self {
            AiMode::Auto => None,
            AiMode::Smooth => Some((-10.0, 60.0, 60.0)),
            AiMode::Full => Some((-100.0, 100.0, 100.0)),
            AiMode::GainOnly => Some((-100.0, 100.0, -100.0)),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum AiError {
    #[error("KI-Modell konnte nicht geladen werden: {0}")]
    Model(String),
    #[error("KI-Rauschminderung fehlgeschlagen: {0}")]
    Inference(String),
}

pub struct AiDenoiser {
    model: DfTract,
    channels: usize,
    hop: usize,
    /// Latenz des Modells in Samples.
    delay: usize,
    pending: Vec<Vec<f32>>,
    /// Bisher hineingegebene und bisher verworfene/ausgegebene Frames.
    fed: u64,
    produced: u64,
    emitted: u64,
}

impl AiDenoiser {
    /// `max_reduction_db`: stärkste erlaubte Absenkung (kleiner = natürlicher).
    pub fn new(channels: usize, max_reduction_db: f32, mode: AiMode) -> Result<Self, AiError> {
        let mut rp = RuntimeParams::default_with_ch(channels);
        if max_reduction_db < MAX_REDUCTION_DB {
            rp = rp.with_atten_lim(max_reduction_db);
        }
        if let Some((min, erb, df)) = mode.thresholds() {
            rp = rp.with_thresholds(min, erb, df);
        }
        let params = DfParams::default();
        let model = DfTract::new(params, &rp).map_err(|e| AiError::Model(e.to_string()))?;
        let hop = model.hop_size;
        let delay = model.fft_size - model.hop_size + model.lookahead * model.hop_size;
        Ok(AiDenoiser {
            model,
            channels,
            hop,
            delay,
            pending: vec![Vec::new(); channels],
            fed: 0,
            produced: 0,
            emitted: 0,
        })
    }

    /// Hängt `frames` Frames an und die fertigen Frames an `out`.
    /// `last`: Es kommt nichts mehr; der Rest wird geleert.
    pub fn process(
        &mut self,
        input: &[Vec<f32>],
        frames: usize,
        last: bool,
        out: &mut [Vec<f32>],
    ) -> Result<(), AiError> {
        for (p, c) in self.pending.iter_mut().zip(input) {
            p.extend_from_slice(&c[..frames]);
        }
        self.fed += frames as u64;
        if last {
            // Latenz ausspielen: so viel Stille anhängen, dass `fed + delay` fertig wird.
            let need = (self.fed + self.delay as u64)
                .saturating_sub(self.produced + self.pending[0].len() as u64)
                as usize;
            for p in &mut self.pending {
                p.resize(p.len() + need, 0.0);
            }
            let rem = self.pending[0].len() % self.hop;
            if rem != 0 {
                for p in &mut self.pending {
                    p.resize(p.len() + self.hop - rem, 0.0);
                }
            }
        }
        let blocks = self.pending[0].len() / self.hop;
        let mut noisy = Array2::<f32>::zeros((self.channels, self.hop));
        let mut enh = Array2::<f32>::zeros((self.channels, self.hop));
        for b in 0..blocks {
            for (c, p) in self.pending.iter().enumerate() {
                noisy
                    .index_axis_mut(Axis(0), c)
                    .assign(&ndarray::ArrayView1::from(
                        &p[b * self.hop..(b + 1) * self.hop],
                    ));
            }
            self.model
                .process(noisy.view(), enh.view_mut())
                .map_err(|e| AiError::Inference(e.to_string()))?;
            for k in 0..self.hop {
                let pos = self.produced + k as u64;
                // Latenz überspringen, hinter dem Ende (Auffüllung) nichts ausgeben.
                if pos >= self.delay as u64 && self.emitted < self.fed {
                    for c in 0..self.channels {
                        out[c].push(enh[[c, k]]);
                    }
                    self.emitted += 1;
                }
            }
            self.produced += self.hop as u64;
        }
        for p in &mut self.pending {
            p.drain(..blocks * self.hop);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(chunk: usize, total: usize) -> Vec<f32> {
        let sig: Vec<f32> = (0..total)
            .map(|i| 0.1 * ((i as f32) * 0.05).sin())
            .collect();
        let mut ai = AiDenoiser::new(1, MAX_REDUCTION_DB, AiMode::Auto).unwrap();
        let mut out = vec![Vec::new()];
        let mut pos = 0;
        while pos < total {
            let n = chunk.min(total - pos);
            ai.process(&[sig[pos..pos + n].to_vec()], n, false, &mut out)
                .unwrap();
            pos += n;
        }
        ai.process(&[Vec::new()], 0, true, &mut out).unwrap();
        out.remove(0)
    }

    #[test]
    fn length_is_preserved() {
        for (chunk, total) in [(480, 48_000), (1000, 48_123), (97, 5_000), (4096, 1)] {
            assert_eq!(
                run(chunk, total).len(),
                total,
                "chunk {chunk} total {total}"
            );
        }
    }

    #[test]
    fn chunking_does_not_change_result() {
        let a = run(480, 20_000);
        let b = run(1234, 20_000);
        assert_eq!(a, b);
    }
}
