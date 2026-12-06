//! Andere Formate als WAV (MP3, M4A/AAC/ALAC, FLAC, OGG Vorbis, AIFF).
//!
//! Die Pipeline liest jede Eingabe mehrfach und springt darin. Komprimierte
//! Formate können das nicht verlässlich sampelgenau, daher wird einmal in eine
//! temporäre WAV-Datei dekodiert (konstanter Speicher, exakte Länge). Opus
//! dekodiert der eingebaute Opus-Dekoder; symphonia liefert dafür die Pakete.

use crate::mp4;
use crate::{
    AudioSink, AudioSource, AudioSpec, IoError, Result, SampleFormat, WavReader, WavWriter,
};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, BufWriter};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::SystemTime;
use symphonia::core::codecs::audio::well_known::CODEC_ID_OPUS;
use symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::{Hint, Probe, ProbeOptions};
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::packet::Packet;
use tiu_audio_leveler_opus::{Decoder as OpusDecoder, MAX_FRAME};

/// Temporäre dekodierte Datei; wird mit dem letzten Verweis gelöscht.
#[derive(Debug)]
pub(crate) struct Decoded {
    path: PathBuf,
    /// Sampleformat der Quelle (verlustbehaftet: 24 bit).
    native: SampleFormat,
    /// Kurzname des Quellformats, z. B. `"MP3"`.
    codec: String,
    warnings: Vec<String>,
}

impl Drop for Decoded {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

type Key = (PathBuf, u64, Option<SystemTime>);

/// Noch lebende Dekodate, damit dieselbe Datei nicht doppelt dekodiert wird.
fn cache() -> &'static Mutex<HashMap<Key, Weak<Decoded>>> {
    static CACHE: OnceLock<Mutex<HashMap<Key, Weak<Decoded>>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

pub(crate) fn decode_cached(path: &Path, cancelled: &dyn Fn() -> bool) -> Result<Arc<Decoded>> {
    let meta = std::fs::metadata(path)?;
    let key = (path.to_path_buf(), meta.len(), meta.modified().ok());
    if let Some(d) = cache()
        .lock()
        .expect("Cache")
        .get(&key)
        .and_then(Weak::upgrade)
    {
        return Ok(d);
    }
    let decoded = Arc::new(decode(path, cancelled)?);
    let mut map = cache().lock().expect("Cache");
    map.retain(|_, w| w.strong_count() > 0);
    map.insert(key, Arc::downgrade(&decoded));
    Ok(decoded)
}

fn temp_path() -> PathBuf {
    static N: AtomicU64 = AtomicU64::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    std::env::temp_dir().join(format!(
        "tiu-audio-leveler-input-{}-{nanos}-{n}.wav",
        std::process::id()
    ))
}

fn unsupported(e: impl std::fmt::Display) -> IoError {
    IoError::Unsupported(e.to_string())
}

/// Quellformat aus den Codec-Angaben: (natives Format, verlustfrei).
fn native_format(codec: &str, p: &AudioCodecParameters) -> (SampleFormat, bool) {
    let lossless = codec == "flac"
        || codec == "alac"
        || codec.starts_with("pcm_s")
        || codec.starts_with("pcm_u");
    match (lossless, bit_depth(codec, p)) {
        (true, Some(b)) if b <= 16 => (SampleFormat::Int16, true),
        (true, Some(b)) if b <= 24 => (SampleFormat::Int24, true),
        (true, Some(_)) => (SampleFormat::Int32, true),
        _ if codec.starts_with("pcm_f") => (SampleFormat::Float32, true),
        _ => (SampleFormat::Int24, false),
    }
}

/// ALAC nennt die Bittiefe nur in seinen Zusatzdaten (Byte 5).
fn bit_depth(codec: &str, p: &AudioCodecParameters) -> Option<u32> {
    p.bits_per_sample.or(p.bits_per_coded_sample).or_else(|| {
        (codec == "alac")
            .then(|| p.extra_data.as_ref()?.get(5).map(|&b| b as u32))
            .flatten()
    })
}

/// Wie `symphonia::default::get_probe()`, nur mit großem Suchlimit: Der
/// Standard (1 MB) lehnt Dateien ab, deren Metadatenblock (z. B. ein
/// 7-MB-Cover in einer MP3 oder WAV) vor dem Ton liegt.
fn probe() -> &'static Probe {
    static PROBE: OnceLock<Probe> = OnceLock::new();
    PROBE.get_or_init(|| {
        let mut probe = Probe::new_with_options(&ProbeOptions {
            max_probe_depth: 512 * 1024 * 1024,
            ..ProbeOptions::default()
        });
        symphonia::default::register_enabled_formats(&mut probe);
        probe
    })
}

fn decode(path: &Path, cancelled: &dyn Fn() -> bool) -> Result<Decoded> {
    let mss = MediaSourceStream::new(Box::new(File::open(path)?), Default::default());
    let mut hint = Hint::new();
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    hint.with_extension(ext);
    let mut format = probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|_| IoError::NotAudio)?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(|| unsupported("keine Tonspur gefunden"))?;
    let track_id = track.id;
    let track_delay = track.delay;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .ok_or_else(|| unsupported("Tonspur ohne Codec-Angaben"))?
        .clone();
    let mut decoder = if params.codec == CODEC_ID_OPUS {
        let channels = params.channels.as_ref().map_or(0, |c| c.count());
        if !(1..=2).contains(&channels) {
            return Err(unsupported(format!(
                "Opus mit {channels} Kanälen (nur Mono und Stereo)"
            )));
        }
        Packets::Opus(
            OpusDecoder::new(channels).map_err(unsupported)?,
            channels,
            track_delay.unwrap_or(0) as usize,
        )
    } else {
        Packets::Symphonia(
            symphonia::default::get_codecs()
                .make_audio_decoder(&params, &AudioDecoderOptions::default())
                .map_err(unsupported)?,
        )
    };
    let codec = match &decoder {
        Packets::Symphonia(d) => d.codec_info().short_name.to_string(),
        Packets::Opus(..) => "opus".to_string(),
    };
    let (native, lossless) = native_format(&codec, &params);

    let out = temp_path();
    // Sofort übernehmen, damit die Datei auch bei Fehlern verschwindet.
    let mut result = Decoded {
        path: out.clone(),
        native,
        codec: if codec.starts_with("pcm") {
            "PCM".into()
        } else {
            codec.to_uppercase()
        },
        warnings: Vec::new(),
    };
    let mut sink: Option<WavWriter<BufWriter<File>>> = None;
    let mut interleaved: Vec<f32> = Vec::new();
    let mut planar: Vec<Vec<f32>> = Vec::new();
    let mut damaged = 0u64;
    let timing = mp4::timing(path);
    let edit = match timing {
        Some(mp4::Timing::Edit(e)) => Some(e),
        _ => None,
    };
    let container = format.format_info().short_name;
    let gapless = track_delay.is_some();
    // Noch zu verwerfende bzw. höchstens zu schreibende Frames (Schnittliste).
    let (mut skip, mut left) = (0u64, u64::MAX);
    loop {
        if cancelled() {
            return Err(IoError::Cancelled);
        }
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(unsupported(e)),
        };
        if packet.track_id != track_id {
            continue;
        }
        let (frames, rate, channels) = match decoder.decode(&packet, &mut interleaved) {
            Ok(d) => d,
            Err(Error::DecodeError(_)) => {
                damaged += 1;
                continue;
            }
            Err(e) => return Err(unsupported(e)),
        };
        if frames == 0 {
            continue;
        }
        let spec = AudioSpec {
            sample_rate: rate,
            channels: channels as u16,
            format: if lossless {
                native
            } else {
                SampleFormat::Float32
            },
        };
        let w = match sink.as_mut() {
            Some(w) if w.spec() == spec => w,
            Some(_) => {
                return Err(unsupported(
                    "Samplerate oder Kanalzahl wechselt in der Datei",
                ));
            }
            None => {
                if !(1..=2).contains(&channels) {
                    return Err(unsupported(format!(
                        "{channels} Kanäle (nur Mono und Stereo)"
                    )));
                }
                if !(8_000..=384_000).contains(&rate) {
                    return Err(unsupported(format!("Samplerate {rate} Hz")));
                }
                planar = vec![Vec::new(); channels];
                let w = sink.insert(WavWriter::create(&out, spec)?);
                if let Some(e) = edit {
                    skip = (e.start_s * rate as f64).round() as u64;
                    if e.duration_s > 0.0 {
                        left = (e.duration_s * rate as f64).round() as u64;
                    }
                    // Verzögerter Toneinsatz bleibt als Stille erhalten.
                    silence(w, channels, delay_frames(e.delay_s, rate), cancelled)?;
                    result.warnings.extend(delay_warning(e.delay_s));
                }
                w
            }
        };
        let from = skip.min(frames as u64) as usize;
        skip -= from as u64;
        let count = ((frames - from) as u64).min(left) as usize;
        left -= count as u64;
        if count == 0 {
            continue;
        }
        for (c, p) in planar.iter_mut().enumerate() {
            p.clear();
            p.extend(
                interleaved
                    .iter()
                    .skip(from * channels + c)
                    .step_by(channels)
                    .take(count),
            );
        }
        w.write(&planar, count)?;
    }
    let sink = sink.ok_or_else(|| unsupported("keine dekodierbaren Audiodaten"))?;
    let rate = sink.spec().sample_rate;
    Box::new(sink).finalize()?;
    result
        .warnings
        .extend(timing_warning(&codec, container, timing, gapless, rate));
    if damaged > 0 {
        result.warnings.push(format!(
            "{damaged} defekte Datenpakete beim Dekodieren übersprungen"
        ));
    }
    Ok(result)
}

/// Dekoder für die Pakete einer Datei: symphonia oder der eingebaute für Opus.
enum Packets {
    Symphonia(Box<dyn AudioDecoder>),
    /// Dekoder, Kanäle und noch zu verwerfender Pre-Skip in Frames.
    Opus(OpusDecoder, usize, usize),
}

impl Packets {
    /// Dekodiert ein Paket nach `out` (verschränkt) und liefert
    /// (Frames, Samplerate, Kanäle). Bei Opus sind Anfang und Ende schon
    /// gemäß Pre-Skip und Granulposition beschnitten.
    fn decode(
        &mut self,
        packet: &Packet,
        out: &mut Vec<f32>,
    ) -> std::result::Result<(usize, u32, usize), Error> {
        match self {
            Packets::Symphonia(d) => {
                let audio = d.decode(packet)?;
                out.resize(audio.samples_interleaved(), 0.0);
                audio.copy_to_slice_interleaved(&mut out[..]);
                Ok((audio.frames(), audio.spec().rate(), audio.num_planes()))
            }
            Packets::Opus(d, channels, skip_left) => {
                let mut buf = vec![0.0f32; MAX_FRAME * *channels];
                let n = d
                    .decode(&packet.data, &mut buf)
                    .map_err(|_| Error::DecodeError("defektes Opus-Paket"))?;
                let channels = *channels;
                // Pre-Skip der Datei, gegebenenfalls schon als Beschnitt des Pakets.
                let want = (packet.trim_start.get() as usize).max(*skip_left);
                let start = want.min(n);
                *skip_left = want - start;
                let end = n - (packet.trim_end.get() as usize).min(n - start);
                out.clear();
                out.extend_from_slice(&buf[start * channels..end * channels]);
                Ok((end - start, 48_000, channels))
            }
        }
    }
}

/// Längere Verzögerungen gelten als Fehler in der Datei.
const MAX_DELAY_S: f64 = 3600.0;

fn delay_frames(delay_s: f64, rate: u32) -> u64 {
    if delay_s > MAX_DELAY_S {
        0
    } else {
        (delay_s * rate as f64).round() as u64
    }
}

fn delay_warning(delay_s: f64) -> Option<String> {
    (delay_s > MAX_DELAY_S).then(|| {
        format!(
            "Toneinsatz laut Datei erst nach {delay_s:.0} s; nicht übernommen, Zeitbezug prüfen"
        )
    })
}

fn silence(
    w: &mut WavWriter<BufWriter<File>>,
    channels: usize,
    mut frames: u64,
    cancelled: &dyn Fn() -> bool,
) -> Result<()> {
    let zero = vec![vec![0.0f32; 4096]; channels];
    while frames > 0 {
        if cancelled() {
            return Err(IoError::Cancelled);
        }
        let n = frames.min(4096) as usize;
        w.write(&zero, n)?;
        frames -= n as u64;
    }
    Ok(())
}

/// Warnt, wenn sich der Zeitbezug zum Original nicht sicher herstellen lässt.
fn timing_warning(
    codec: &str,
    container: &str,
    timing: Option<mp4::Timing>,
    mp3_gapless: bool,
    rate: u32,
) -> Vec<String> {
    let ms = |samples: u32| samples as f64 * 1000.0 / rate as f64;
    let mut out = Vec::new();
    if timing == Some(mp4::Timing::Cuts) {
        out.push(
            "Schnittliste mit mehreren Ausschnitten wird nicht ausgewertet; \
             Bild-Ton-Versatz prüfen"
                .to_string(),
        );
    }
    if codec == "mp3" && !mp3_gapless {
        out.push(format!(
            "MP3 ohne Angabe des Encoder-Vorlaufs: Der Ton kann später liegen als im \
             Original (typisch {:.0} ms). Für Bild-Ton-Synchronität WAV verwenden",
            ms(1105)
        ));
    }
    if codec == "aac" && (container == "aac" || timing == Some(mp4::Timing::Unknown)) {
        out.push(format!(
            "AAC ohne Angabe des Encoder-Vorlaufs: Der Ton kann später liegen als im \
             Original (typisch {:.0}–{:.0} ms). Für Bild-Ton-Synchronität M4A oder WAV verwenden",
            ms(1024),
            ms(2112)
        ));
    }
    if codec == "aac" && rate <= 24_000 {
        out.push(
            "Vermutlich HE-AAC: Der eingebaute Dekoder liefert nur den Grundanteil ohne Höhen"
                .to_string(),
        );
    }
    out
}

/// Wartet auf `ffmpeg` (AAC-Ausgabe) und beendet es bei Abbruch.
pub(crate) fn wait(
    mut child: Child,
    cancelled: &dyn Fn() -> bool,
    error: impl FnOnce() -> IoError,
) -> Result<()> {
    loop {
        if let Some(status) = child.try_wait()? {
            return if status.success() {
                Ok(())
            } else {
                Err(error())
            };
        }
        if cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            return Err(IoError::Cancelled);
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// Liest ein Dekodat und meldet das Format der ursprünglichen Datei.
pub(crate) struct DecodedSource {
    inner: WavReader<BufReader<File>>,
    decoded: Arc<Decoded>,
}

impl DecodedSource {
    pub fn open(decoded: Arc<Decoded>) -> Result<Self> {
        Ok(DecodedSource {
            inner: WavReader::open(&decoded.path)?,
            decoded,
        })
    }
}

impl AudioSource for DecodedSource {
    fn spec(&self) -> AudioSpec {
        AudioSpec {
            format: self.decoded.native,
            ..self.inner.spec()
        }
    }

    fn total_frames(&self) -> u64 {
        self.inner.total_frames()
    }

    fn read(&mut self, out: &mut [Vec<f32>], max_frames: usize) -> Result<usize> {
        self.inner.read(out, max_frames)
    }

    fn seek(&mut self, frame: u64) -> Result<()> {
        self.inner.seek(frame)
    }

    fn codec(&self) -> Option<&str> {
        Some(&self.decoded.codec)
    }

    fn warnings(&self) -> &[String] {
        &self.decoded.warnings
    }
}
