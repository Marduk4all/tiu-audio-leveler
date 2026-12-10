//! KI-Rauschminderung als Vorstufe: schreibt den entrauschten Ton als temporäre
//! Float-WAV in der Rate der Eingabe (gleiche Länge, gleicher Zeitbezug); alle
//! weiteren Stufen arbeiten dann auf dieser Datei.

use crate::progress::{CancelToken, Pass, ProgressSink};
use crate::report::AiDenoiseReport;
use crate::settings::Settings;
use crate::{BLOCK_FRAMES, PipelineError, Result};
use std::path::PathBuf;
use std::time::Instant;
use tiu_audio_leveler_ai::{AiDenoiser, MODEL_RATE};
use tiu_audio_leveler_io::{
    AudioSpec, Input, Resampler, SampleFormat, create_sink, temp_file_path,
};

/// Löscht die Temp-Datei, solange sie nicht an einen `Input` übergeben ist.
struct TempGuard(Option<PathBuf>);

impl Drop for TempGuard {
    fn drop(&mut self) {
        if let Some(p) = &self.0 {
            let _ = std::fs::remove_file(p);
        }
    }
}

fn ai_err(e: impl std::fmt::Display) -> PipelineError {
    PipelineError::Analysis(e.to_string())
}

/// Entrauscht `source` mit der KI und liefert die Eingabe mit dem neuen Ton.
pub(crate) fn ai_denoise(
    source: &Input,
    settings: &Settings,
    id: usize,
    progress: &dyn ProgressSink,
    cancel: &CancelToken,
) -> Result<(Input, AiDenoiseReport)> {
    let started = Instant::now();
    let audio = |e| PipelineError::Audio {
        path: source.path().to_path_buf(),
        source: e,
    };
    let mut src = source.open().map_err(audio)?;
    let spec = src.spec();
    let total = src.total_frames();
    let ch = spec.channels as usize;
    let rate = spec.sample_rate;
    let convert = rate != MODEL_RATE;
    let mut up = convert.then(|| Resampler::new(rate, MODEL_RATE, ch));
    let mut down = convert.then(|| Resampler::new(MODEL_RATE, rate, ch));
    let reduction = settings.denoise.ai_reduction_db;
    let mut ai =
        AiDenoiser::new(ch, reduction as f32, settings.denoise.ai_mode.into()).map_err(ai_err)?;

    let path = temp_file_path("ai");
    let mut guard = TempGuard(Some(path.clone()));
    let mut sink = create_sink(
        &path,
        AudioSpec {
            sample_rate: rate,
            channels: spec.channels,
            format: SampleFormat::Float32,
        },
    )
    .map_err(audio)?;

    let mut buf: Vec<Vec<f32>> = vec![Vec::new(); ch];
    let mut a: Vec<Vec<f32>> = vec![Vec::new(); ch];
    let mut b: Vec<Vec<f32>> = vec![Vec::new(); ch];
    let mut c: Vec<Vec<f32>> = vec![Vec::new(); ch];
    let mut written = 0u64;
    loop {
        if cancel.is_cancelled() {
            return Err(PipelineError::Cancelled);
        }
        let n = src.read(&mut buf, BLOCK_FRAMES).map_err(audio)?;
        let last = n == 0;
        // Eingabe → 48 kHz
        let (feed, feed_n): (&[Vec<f32>], usize) = match up.as_mut() {
            Some(r) => {
                a.iter_mut().for_each(Vec::clear);
                r.process(&buf, n, last, &mut a);
                (&a, a[0].len())
            }
            None => (&buf, n),
        };
        // KI
        b.iter_mut().for_each(Vec::clear);
        ai.process(feed, feed_n, last, &mut b).map_err(ai_err)?;
        // 48 kHz → Eingaberate
        let (done, done_n): (&[Vec<f32>], usize) = match down.as_mut() {
            Some(r) => {
                c.iter_mut().for_each(Vec::clear);
                let bn = b[0].len();
                r.process(&b, bn, last, &mut c);
                (&c, c[0].len())
            }
            None => (&b, b[0].len()),
        };
        // Genau `total` Frames schreiben; fehlende am Ende mit Stille auffüllen.
        let take = (done_n as u64).min(total - written) as usize;
        if take > 0 {
            sink.write(done, take).map_err(audio)?;
            written += take as u64;
        }
        if last {
            let zeros = vec![vec![0.0f32; BLOCK_FRAMES]; ch];
            while written < total {
                let k = (total - written).min(BLOCK_FRAMES as u64) as usize;
                sink.write(&zeros, k).map_err(audio)?;
                written += k as u64;
            }
            break;
        }
        progress.advance(id, Pass::Ai, n as u64);
    }
    sink.finalize().map_err(audio)?;
    let input = source.with_replaced_audio(path).map_err(audio)?;
    guard.0 = None;
    Ok((
        input,
        AiDenoiseReport {
            model: "DeepFilterNet3".into(),
            max_reduction_db: reduction,
            resampled: convert,
            elapsed_s: started.elapsed().as_secs_f64(),
        },
    ))
}
