//! Prüfung nach dem Export: Liegt die Datei zeitlich auf der gerenderten
//! Fassung?
//!
//! Die fertige Datei wird wie jede Eingabe dekodiert und an drei lauten
//! Stellen per Kreuzkorrelation mit dem Render verglichen. Bei gleicher
//! Samplerate misst das auf Samples genau; ändert der Encoder die Rate (MP3
//! ab 48 kHz, Opus), vergleicht die Prüfung Hüllkurven und misst auf etwa
//! 0,1 ms genau.

use crate::report::{SyncPoint, SyncReport};
use realfft::RealFftPlanner;
use realfft::num_complex::Complex;
use std::path::Path;
use tiu_audio_leveler_io::{AudioSource, Input, IoError};

/// Länge des Messfensters.
const WINDOW_S: f64 = 0.4;
/// Suchbereich bei gleicher Samplerate (Samples) bzw. sonst in Sekunden.
const REACH_SAMPLES: usize = 8192;
const REACH_S: f64 = 0.1;
/// Auflösung der Hüllkurve bei unterschiedlichen Sampleraten.
const ENV_RATE: f64 = 4000.0;
/// Ab diesem Versatz wird gewarnt.
const LIMIT_SAMPLES: f64 = 1.0;
const LIMIT_MS: f64 = 0.5;
/// Kaum Ähnlichkeit: Die Stelle zählt nicht als gemessen.
const MIN_CORRELATION: f64 = 0.3;
/// Stellen unterhalb dieses mittleren Quadrats (≈ −50 dBFS) sind zu leise.
const MIN_ENERGY: f64 = 1e-5;
/// So viele Frames darf die Länge abweichen.
const LENGTH_TOLERANCE: f64 = 2.0;

/// Mittelt Kanäle zu einem Signal und liest `len` Frames ab `start`.
/// Außerhalb der Datei steht Stille.
fn window(src: &mut dyn AudioSource, start: i64, len: usize) -> Result<Vec<f32>, IoError> {
    let channels = src.spec().channels as usize;
    let total = src.total_frames() as i64;
    let mut out = vec![0.0f32; len];
    let from = start.max(0);
    let to = (start + len as i64).min(total);
    if to <= from {
        return Ok(out);
    }
    src.seek(from as u64)?;
    let mut buf = vec![Vec::new(); channels];
    let mut at = from;
    while at < to {
        let n = src.read(&mut buf, ((to - at) as usize).min(4096))?;
        if n == 0 {
            break;
        }
        for i in 0..n {
            let sum: f32 = buf.iter().map(|c| c[i]).sum();
            out[(at - start) as usize + i] = sum / channels as f32;
        }
        at += n as i64;
    }
    Ok(out)
}

/// Mittleres Quadrat je Block von `block` Frames über die ganze Datei.
fn block_energies(src: &mut dyn AudioSource, block: usize) -> Result<Vec<f64>, IoError> {
    src.seek(0)?;
    let channels = src.spec().channels as usize;
    let mut buf = vec![Vec::new(); channels];
    let mut out = Vec::new();
    let (mut sum, mut count) = (0.0f64, 0usize);
    loop {
        let n = src.read(&mut buf, 4096)?;
        if n == 0 {
            break;
        }
        for i in 0..n {
            let m = buf.iter().map(|c| c[i] as f64).sum::<f64>() / channels as f64;
            sum += m * m;
            count += 1;
            if count == block {
                out.push(sum / block as f64);
                sum = 0.0;
                count = 0;
            }
        }
    }
    Ok(out)
}

/// Verschiebung von `b` gegenüber `a` in Einheiten der Werte: `b` enthält
/// `reach` Werte Vorlauf und Nachlauf um das Fenster `a`. Positiv = `b` später.
/// Liefert (Versatz mit Teilwert-Genauigkeit, normierte Korrelation).
fn shift(a: &[f32], b: &[f32], reach: usize) -> (f64, f64) {
    let n = (a.len() + b.len()).next_power_of_two();
    let mut planner = RealFftPlanner::<f32>::new();
    let (fwd, inv) = (planner.plan_fft_forward(n), planner.plan_fft_inverse(n));
    let spectrum = |x: &[f32]| {
        let mut input = vec![0.0f32; n];
        input[..x.len()].copy_from_slice(x);
        let mut out = fwd.make_output_vec();
        fwd.process(&mut input, &mut out).expect("FFT");
        out
    };
    let (fa, fb) = (spectrum(a), spectrum(b));
    let mut product: Vec<Complex<f32>> = fa.iter().zip(&fb).map(|(x, y)| x.conj() * y).collect();
    // Gleichanteil und Nyquist müssen reell sein.
    product[0].im = 0.0;
    if let Some(last) = product.last_mut() {
        last.im = 0.0;
    }
    let mut c = vec![0.0f32; n];
    inv.process(&mut product, &mut c).expect("FFT");
    // Energie von `b` je Fensterlage über Summen der Quadrate.
    let mut prefix = vec![0.0f64; b.len() + 1];
    for (i, v) in b.iter().enumerate() {
        prefix[i + 1] = prefix[i] + (*v as f64).powi(2);
    }
    let ea: f64 = a.iter().map(|v| (*v as f64).powi(2)).sum();
    let score = |m: usize| {
        let eb = prefix[m + a.len()] - prefix[m];
        c[m] as f64 / n as f64 / (ea * eb).sqrt().max(1e-12)
    };
    let best = (0..=2 * reach)
        .max_by(|&x, &y| score(x).total_cmp(&score(y)))
        .expect("Suchbereich");
    let mut frac = 0.0;
    if best > 0 && best < 2 * reach {
        let (l, m, r) = (score(best - 1), score(best), score(best + 1));
        let d = l - 2.0 * m + r;
        if d.abs() > 1e-12 {
            frac = 0.5 * (l - r) / d;
        }
    }
    (best as f64 - reach as f64 + frac, score(best))
}

/// Hüllkurve mit `ENV_RATE` Werten je Sekunde, Gleichanteil entfernt.
fn envelope(x: &[f32], rate: u32) -> Vec<f32> {
    let len = (x.len() as f64 * ENV_RATE / rate as f64).ceil() as usize + 1;
    let mut env = vec![0.0f32; len];
    for (i, v) in x.iter().enumerate() {
        env[(i as f64 * ENV_RATE / rate as f64) as usize] += v.abs();
    }
    let mean = env.iter().sum::<f32>() / len as f32;
    env.iter_mut().for_each(|v| *v -= mean);
    env
}

/// Gemessener Versatz an einer Stelle.
struct Measured {
    at_s: f64,
    /// In Samples der Ausgabe bei gleicher Rate, sonst in Millisekunden.
    lag: f64,
}

struct Report {
    same_rate: bool,
    points: Vec<Measured>,
    /// Abweichung der Länge in Frames der Ausgabe.
    length: f64,
}

fn measure(
    reference: &mut dyn AudioSource,
    exported: &mut dyn AudioSource,
) -> Result<Report, IoError> {
    let (ra, rb) = (reference.spec().sample_rate, exported.spec().sample_rate);
    let same_rate = ra == rb;
    let len_a = (WINDOW_S * ra as f64).round() as usize;
    let reach_a = if same_rate {
        REACH_SAMPLES
    } else {
        (REACH_S * ra as f64).round() as usize
    };
    let expected = reference.total_frames() as f64 * rb as f64 / ra as f64;
    let length = exported.total_frames() as f64 - expected;
    let energies = block_energies(reference, len_a)?;
    // Blöcke ohne Platz für den Suchbereich zählen nicht.
    let margin = reach_a.div_ceil(len_a);
    if energies.len() < 2 * margin + 3 {
        return Ok(Report {
            same_rate,
            points: Vec::new(),
            length,
        });
    }
    let usable = margin..energies.len() - margin - 1;
    let third = usable.len().div_ceil(3);
    let mut points = Vec::new();
    for part in usable.clone().step_by(third) {
        let range = part..(part + third).min(usable.end);
        let Some(block) = range
            .clone()
            .max_by(|&x, &y| energies[x].total_cmp(&energies[y]))
            .filter(|&k| energies[k] > MIN_ENERGY)
        else {
            continue;
        };
        let start = (block * len_a) as i64;
        let a = window(reference, start, len_a)?;
        let (lag, corr) = if same_rate {
            let b = window(
                exported,
                start - REACH_SAMPLES as i64,
                len_a + 2 * REACH_SAMPLES,
            )?;
            shift(&a, &b, REACH_SAMPLES)
        } else {
            let first = (start as f64 * rb as f64 / ra as f64).round() as i64;
            let reach_b = (REACH_S * rb as f64).round() as i64;
            let len_b = (WINDOW_S * rb as f64).round() as usize;
            let b = window(exported, first - reach_b, len_b + 2 * reach_b as usize)?;
            let (buckets, corr) = shift(
                &envelope(&a, ra),
                &envelope(&b, rb),
                (REACH_S * ENV_RATE) as usize,
            );
            (buckets * 1000.0 / ENV_RATE, corr)
        };
        if corr >= MIN_CORRELATION {
            points.push(Measured {
                at_s: start as f64 / ra as f64,
                lag,
            });
        }
    }
    Ok(Report {
        same_rate,
        points,
        length,
    })
}

fn is_ok(r: &Report) -> bool {
    let limit = if r.same_rate { LIMIT_SAMPLES } else { LIMIT_MS };
    r.length.abs() <= LENGTH_TOLERANCE && r.points.iter().all(|p| p.lag.abs() < limit)
}

fn report_of(r: &Report, rate: u32) -> SyncReport {
    let points: Vec<SyncPoint> = r
        .points
        .iter()
        .map(|p| SyncPoint {
            at_s: p.at_s,
            offset_samples: r.same_rate.then_some(p.lag),
            offset_ms: if r.same_rate {
                p.lag * 1000.0 / rate as f64
            } else {
                p.lag
            },
        })
        .collect();
    SyncReport {
        method: if r.same_rate { "waveform" } else { "envelope" }.into(),
        max_offset_ms: (!points.is_empty())
            .then(|| points.iter().fold(0.0f64, |m, p| m.max(p.offset_ms.abs()))),
        points,
        length_diff_samples: r.length,
        ok: is_ok(r),
    }
}

/// Ergebnis der Prüfung.
pub(crate) struct Outcome {
    /// Immer vorhanden, wenn die Prüfung laufen konnte.
    pub report: Option<SyncReport>,
    /// Nur bei Abweichung (oder wenn die Prüfung scheiterte).
    pub warning: Option<String>,
}

fn describe(r: &Report, rate: u32) -> Option<String> {
    let (limit, unit) = if r.same_rate {
        (LIMIT_SAMPLES, "Samples")
    } else {
        (LIMIT_MS, "ms")
    };
    let off = r.points.iter().any(|p| p.lag.abs() >= limit);
    let long = r.length.abs() > LENGTH_TOLERANCE;
    if !off && !long {
        return None;
    }
    let mut parts = Vec::new();
    if off {
        let list: Vec<String> = r
            .points
            .iter()
            .map(|p| {
                let ms = if r.same_rate {
                    p.lag * 1000.0 / rate as f64
                } else {
                    p.lag
                };
                if r.same_rate {
                    format!("{:+.1} Samples ({ms:+.2} ms) bei {:.0} s", p.lag, p.at_s)
                } else {
                    format!("{ms:+.2} ms bei {:.0} s", p.at_s)
                }
            })
            .collect();
        parts.push(format!("Versatz {}", list.join(", ")));
    }
    if long {
        parts.push(format!(
            "Länge {:+.0} Samples ({:+.2} ms)",
            r.length,
            r.length * 1000.0 / rate as f64
        ));
    }
    Some(format!(
        "Export nicht synchron zum Render ({unit} gemessen): {}. \
         Positiv = Ton später. Für Bild-Ton-Synchronität WAV verwenden",
        parts.join("; ")
    ))
}

/// Vergleicht die fertige Datei `exported` mit dem Render `reference`.
pub(crate) fn verify(
    reference: &Path,
    exported: &Path,
    cancelled: &dyn Fn() -> bool,
) -> Result<Outcome, IoError> {
    let run = || -> Result<Outcome, IoError> {
        let mut a = Input::prepare(reference, cancelled)?.open()?;
        let input = Input::prepare(exported, cancelled)?;
        let mut b = input.open()?;
        let rate = b.spec().sample_rate;
        let r = measure(a.as_mut(), b.as_mut())?;
        Ok(Outcome {
            warning: describe(&r, rate),
            report: Some(report_of(&r, rate)),
        })
    };
    match run() {
        Err(IoError::Cancelled) => Err(IoError::Cancelled),
        Err(e) => Ok(Outcome {
            report: None,
            warning: Some(format!("Synchronitätsprüfung nicht möglich ({e})")),
        }),
        ok => ok,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiu_audio_leveler_io::SampleFormat;
    use tiu_audio_leveler_testkit::{speechlike, write_wav};

    fn noise(n: usize, seed: u32) -> Vec<f32> {
        let mut s = seed;
        (0..n)
            .map(|_| {
                s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                ((s >> 8) as f32 / (1u32 << 24) as f32) - 0.5
            })
            .collect()
    }

    #[test]
    fn shift_finds_whole_and_fractional_offsets() {
        let x = noise(40_000, 7);
        let a = &x[10_000..14_000];
        for lag in [0i64, 5, -9, 1000, -2000] {
            let from = (10_000 - 3000 - lag) as usize;
            let b = &x[from..from + 4000 + 6000];
            let (found, corr) = shift(a, b, 3000);
            assert!((found - lag as f64).abs() < 0.05, "{lag}: {found}");
            assert!(corr > 0.99);
        }
    }

    fn file(name: &str, rate: u32, delay: usize) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("tiu-sync-{name}-{}.wav", std::process::id()));
        let mut x = speechlike(rate, 1, -20.0, 8.0, 3);
        if delay > 0 {
            x[0].splice(0..0, std::iter::repeat_n(0.0, delay));
            let keep = x[0].len() - delay;
            x[0].truncate(keep);
        }
        write_wav(&p, rate, SampleFormat::Int24, &x);
        p
    }

    #[test]
    fn identical_files_pass_and_shifted_files_warn() {
        let never = || false;
        let a = file("a", 48_000, 0);
        let same = file("same", 48_000, 0);
        assert_eq!(verify(&a, &same, &never).unwrap().warning, None);
        let late = file("late", 48_000, 48);
        let w = verify(&a, &late, &never).unwrap().warning.expect("Warnung");
        assert!(w.contains("+48.0 Samples"), "{w}");
        assert!(w.contains("+1.00 ms"), "{w}");
        for p in [a, same, late] {
            std::fs::remove_file(p).unwrap();
        }
    }

    #[test]
    fn different_rates_are_compared_by_envelope() {
        let never = || false;
        // Gleiches Signal, einmal 48 kHz und einmal 24 kHz (jedes zweite Sample).
        let a = file("hi", 48_000, 0);
        let mut x = speechlike(48_000, 1, -20.0, 8.0, 3);
        for delay in [0usize, 96] {
            let mut y: Vec<f32> = x[0].iter().step_by(2).copied().collect();
            if delay > 0 {
                y.splice(0..0, std::iter::repeat_n(0.0, delay / 2));
            }
            let p =
                std::env::temp_dir().join(format!("tiu-sync-lo{delay}-{}.wav", std::process::id()));
            write_wav(&p, 24_000, SampleFormat::Int24, &vec![y]);
            let r = verify(&a, &p, &never).unwrap().warning;
            match delay {
                0 => assert_eq!(r, None),
                _ => assert!(r.expect("Warnung").contains("+2.0"), "2 ms erwartet"),
            }
            std::fs::remove_file(p).unwrap();
        }
        x.clear();
        std::fs::remove_file(a).unwrap();
    }

    /// Echte Encoder: unverschoben kein Befund, gegen einen um 30 Samples
    /// verschobenen Render der Befund −30.
    #[test]
    fn real_encodings_are_measured() {
        use tiu_audio_leveler_io::{Encoding, encode, ffmpeg_available};
        let never = || false;
        let mut encodings = vec![
            ("mp3", Encoding::Mp3 { kbps: 128 }),
            ("opus", Encoding::Opus { kbps: 96 }),
        ];
        if ffmpeg_available() {
            encodings.push(("m4a", Encoding::M4a { kbps: 128 }));
        }
        let a = file("enc", 48_000, 0);
        let moved = file("enc-moved", 48_000, 30);
        for (ext, to) in encodings {
            let out =
                std::env::temp_dir().join(format!("tiu-sync-enc-{}.{ext}", std::process::id()));
            encode(&a, &out, to, &never).unwrap();
            assert_eq!(verify(&a, &out, &never).unwrap().warning, None, "{ext}");
            let w = verify(&moved, &out, &never)
                .unwrap()
                .warning
                .expect("Warnung");
            let expect = if ext == "opus" { "-0.63 ms" } else { "-30." };
            assert!(w.contains(expect), "{ext}: {w}");
            std::fs::remove_file(out).unwrap();
        }
        std::fs::remove_file(a).unwrap();
        std::fs::remove_file(moved).unwrap();
    }
}
