//! Audio-Ein-/Ausgabe für TIU Audio Leveler.
//!
//! WAV (RIFF und RF64/BW64) wird direkt gelesen und geschrieben. Andere
//! Eingabeformate werden in eine temporäre WAV-Datei dekodiert ([`Input`]).
//!
//! Konvention für Integer-Formate: `float = int / 2^(bits-1)`, beim Schreiben
//! umgekehrt mit Rundung und Begrenzung. Damit sind 16/24-bit-Roundtrips bitexakt.

mod broadcast;
mod decode;
mod encode;
mod flac;
mod metadata;
mod mp4;
mod opus;
mod resample;
mod wav;

pub use broadcast::{BextLoudness, BroadcastChunks, patch_bext_loudness};
pub use encode::{Encoding, encode, ffmpeg_available, ffmpeg_path};
pub use metadata::{Metadata, metadata_fields};
pub use wav::{WavReader, WavWriter};

use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Dateiendungen, die beim Durchsuchen von Ordnern als Eingabe gelten.
pub const INPUT_EXTENSIONS: [&str; 12] = [
    "wav", "wave", "mp3", "m4a", "m4b", "aac", "flac", "ogg", "oga", "opus", "aif", "aiff",
];

/// Sampleformat einer Datei.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SampleFormat {
    Int16,
    Int24,
    Int32,
    Float32,
}

impl SampleFormat {
    pub fn bytes_per_sample(self) -> usize {
        match self {
            SampleFormat::Int16 => 2,
            SampleFormat::Int24 => 3,
            SampleFormat::Int32 | SampleFormat::Float32 => 4,
        }
    }

    pub fn bits(self) -> u16 {
        (self.bytes_per_sample() * 8) as u16
    }

    pub fn is_float(self) -> bool {
        matches!(self, SampleFormat::Float32)
    }

    /// Kurzname für Reports, z. B. `"24-bit int"`.
    pub fn label(self) -> &'static str {
        match self {
            SampleFormat::Int16 => "16-bit int",
            SampleFormat::Int24 => "24-bit int",
            SampleFormat::Int32 => "32-bit int",
            SampleFormat::Float32 => "32-bit float",
        }
    }
}

/// Grunddaten eines Audiostroms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioSpec {
    pub sample_rate: u32,
    pub channels: u16,
    pub format: SampleFormat,
}

impl AudioSpec {
    pub fn block_align(&self) -> usize {
        self.channels as usize * self.format.bytes_per_sample()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum IoError {
    #[error("E/A-Fehler: {0}")]
    Io(#[from] std::io::Error),
    #[error("keine WAV-Datei (RIFF/RF64-Kopf fehlt)")]
    NotWav,
    #[error("unbekanntes Audioformat")]
    NotAudio,
    #[error("abgebrochen")]
    Cancelled,
    #[error("Kodieren fehlgeschlagen: {0}")]
    Encode(String),
    #[error("nicht unterstütztes Format: {0}")]
    Unsupported(String),
    #[error("defekte WAV-Datei: {0}")]
    Malformed(String),
    #[error("Ausgabe überschreitet 4 GiB und RF64 ist abgeschaltet")]
    TooLarge,
}

pub type Result<T> = std::result::Result<T, IoError>;

/// Blockweise lesbare Audioquelle mit Seek (für Mehrpass-Verarbeitung).
pub trait AudioSource: Send {
    fn spec(&self) -> AudioSpec;
    fn total_frames(&self) -> u64;
    /// Liest bis zu `max_frames` Frames planar nach `out` (ein Vec pro Kanal,
    /// wird geleert und neu befüllt). Gibt die Anzahl gelesener Frames zurück,
    /// 0 am Dateiende.
    fn read(&mut self, out: &mut [Vec<f32>], max_frames: usize) -> Result<usize>;
    fn seek(&mut self, frame: u64) -> Result<()>;
    /// Quellformat, wenn die Eingabe dekodiert wurde (z. B. `"MP3"`).
    fn codec(&self) -> Option<&str> {
        None
    }
    /// Auffälligkeiten beim Dekodieren.
    fn warnings(&self) -> &[String] {
        &[]
    }
}

/// Blockweise beschreibbare Audiosenke.
pub trait AudioSink: Send {
    fn spec(&self) -> AudioSpec;
    /// Schreibt `frames` Frames aus planaren Kanalpuffern.
    fn write(&mut self, channels: &[Vec<f32>], frames: usize) -> Result<()>;
    /// Anzahl der beim Quantisieren auf ±Vollaussteuerung begrenzten Samples.
    fn clipped_samples(&self) -> u64;
    /// Schließt die Datei ab (Größenfelder). Muss aufgerufen werden.
    fn finalize(self: Box<Self>) -> Result<()>;
}

/// Eine vorbereitete Eingabedatei, die sich beliebig oft öffnen lässt.
/// Dekodierte Formate bleiben dekodiert, solange ein `Input` oder eine Quelle
/// davon lebt.
#[derive(Debug, Clone)]
pub struct Input {
    path: PathBuf,
    decoded: Option<Arc<decode::Decoded>>,
}

impl Input {
    /// Prüft die Datei anhand ihres Inhalts und dekodiert sie bei Bedarf.
    /// `cancelled` wird während des Dekodierens abgefragt.
    pub fn prepare(path: &Path, cancelled: &dyn Fn() -> bool) -> Result<Input> {
        let decoded = match WavReader::open(path) {
            Ok(_) => None,
            // Kein WAV oder ein WAV-Codec, den der eigene Leser nicht kennt.
            Err(e @ (IoError::NotWav | IoError::Unsupported(_))) => {
                match decode::decode_cached(path, cancelled) {
                    Ok(d) => Some(d),
                    Err(IoError::NotAudio) => return Err(e_or_not_audio(e)),
                    Err(other) => return Err(other),
                }
            }
            Err(e) => return Err(e),
        };
        Ok(Input {
            path: path.to_path_buf(),
            decoded,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn open(&self) -> Result<Box<dyn AudioSource>> {
        Ok(match &self.decoded {
            Some(d) => Box::new(decode::DecodedSource::open(d.clone())?),
            None => Box::new(WavReader::open(&self.path)?),
        })
    }
}

fn e_or_not_audio(wav: IoError) -> IoError {
    match wav {
        IoError::NotWav => IoError::NotAudio,
        other => other,
    }
}

/// Öffnet eine Audiodatei anhand ihres Inhalts.
pub fn open_source(path: &Path) -> Result<Box<dyn AudioSource>> {
    Input::prepare(path, &|| false)?.open()
}

/// Legt eine Audiodatei an (derzeit immer WAV, RF64 bei Bedarf).
pub fn create_sink(path: &Path, spec: AudioSpec) -> Result<Box<dyn AudioSink>> {
    Ok(Box::new(WavWriter::create(path, spec)?))
}

/// Wie [`create_sink`], mit Broadcast-Chunks (BWF, iXML, Cue) in der WAV-Datei.
pub fn create_sink_with_chunks(
    path: &Path,
    spec: AudioSpec,
    chunks: &BroadcastChunks,
) -> Result<Box<dyn AudioSink>> {
    Ok(Box::new(WavWriter::create_with_chunks(path, spec, chunks)?))
}
