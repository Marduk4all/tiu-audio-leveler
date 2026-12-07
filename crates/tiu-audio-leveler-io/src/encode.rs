//! Fertige WAV-Dateien in andere Formate wandeln.
//!
//! FLAC, MP3 und Opus sind eingebaut. AAC (M4A) läuft über ein vorhandenes
//! `ffmpeg`.

use crate::{AudioSource, IoError, Result, WavReader};
use mp3lame_encoder::{Bitrate, Builder, DualPcm, FlushGap, Mode, MonoPcm, Quality};
use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

const BLOCK: usize = 4096;

/// Zielformat und, bei verlustbehafteten, die Bitrate in kbit/s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    Flac,
    Mp3 { kbps: u32 },
    M4a { kbps: u32 },
    Opus { kbps: u32 },
}

impl Encoding {
    /// Braucht dieses Format ein installiertes `ffmpeg`?
    pub fn needs_ffmpeg(self) -> bool {
        matches!(self, Encoding::M4a { .. })
    }
}

/// Wo `ffmpeg` gefunden wurde: neben dem Programm, im Suchpfad oder an den
/// üblichen Orten (aus dem Finder gestartete Apps haben auf dem Mac einen
/// kurzen Suchpfad und finden Homebrew sonst nicht).
pub fn ffmpeg_path() -> Option<&'static Path> {
    static FOUND: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOUND
        .get_or_init(|| {
            let name = if cfg!(windows) {
                "ffmpeg.exe"
            } else {
                "ffmpeg"
            };
            let mut candidates: Vec<PathBuf> = Vec::new();
            if let Some(dir) = std::env::current_exe()
                .ok()
                .and_then(|e| e.parent().map(Path::to_path_buf))
            {
                candidates.push(dir.join(name));
            }
            candidates.push(PathBuf::from(name));
            for dir in [
                "/opt/homebrew/bin",
                "/usr/local/bin",
                "/opt/local/bin",
                "/snap/bin",
            ] {
                candidates.push(Path::new(dir).join(name));
            }
            candidates.into_iter().find(|c| {
                Command::new(c)
                    .arg("-version")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .is_ok_and(|s| s.success())
            })
        })
        .as_deref()
}

/// Ist `ffmpeg` aufrufbar?
pub fn ffmpeg_available() -> bool {
    ffmpeg_path().is_some()
}

fn failed(e: impl std::fmt::Debug) -> IoError {
    IoError::Encode(format!("{e:?}"))
}

/// Wandelt `wav` nach `out`. FLAC erwartet 16- oder 24-bit-Eingabe.
pub fn encode(wav: &Path, out: &Path, to: Encoding, cancelled: &dyn Fn() -> bool) -> Result<()> {
    match to {
        Encoding::Flac => flac(wav, out, cancelled),
        Encoding::Mp3 { kbps } => mp3(wav, out, kbps, cancelled),
        Encoding::M4a { kbps } => ffmpeg(wav, out, "aac", "ipod", kbps, cancelled),
        Encoding::Opus { kbps } => opus(wav, out, kbps, cancelled),
    }
}

/// Liest blockweise bis zum Ende.
fn blocks(
    src: &mut dyn AudioSource,
    cancelled: &dyn Fn() -> bool,
    mut each: impl FnMut(&[Vec<f32>], usize) -> Result<()>,
) -> Result<()> {
    let mut buf = vec![Vec::new(); src.spec().channels as usize];
    loop {
        if cancelled() {
            return Err(IoError::Cancelled);
        }
        let n = src.read(&mut buf, BLOCK)?;
        if n == 0 {
            return Ok(());
        }
        each(&buf, n)?;
    }
}

fn flac(wav: &Path, out: &Path, cancelled: &dyn Fn() -> bool) -> Result<()> {
    let mut src = WavReader::open(wav)?;
    let mut file = BufWriter::new(File::create(out)?);
    crate::flac::write(&mut src, &mut file, cancelled)
}

fn opus(wav: &Path, out: &Path, kbps: u32, cancelled: &dyn Fn() -> bool) -> Result<()> {
    let mut src = WavReader::open(wav)?;
    let file = BufWriter::new(File::create(out)?);
    crate::opus::write(&mut src, file, kbps, cancelled)
}

fn bitrate(kbps: u32) -> Result<Bitrate> {
    Ok(match kbps {
        64 => Bitrate::Kbps64,
        96 => Bitrate::Kbps96,
        128 => Bitrate::Kbps128,
        160 => Bitrate::Kbps160,
        192 => Bitrate::Kbps192,
        256 => Bitrate::Kbps256,
        320 => Bitrate::Kbps320,
        other => return Err(IoError::Encode(format!("Bitrate {other} kbit/s"))),
    })
}

fn mp3(wav: &Path, out: &Path, kbps: u32, cancelled: &dyn Fn() -> bool) -> Result<()> {
    let mut src = WavReader::open(wav)?;
    let spec = src.spec();
    let mut builder = Builder::new().ok_or_else(|| IoError::Encode("LAME".into()))?;
    builder.set_sample_rate(spec.sample_rate).map_err(failed)?;
    builder
        .set_num_channels(spec.channels as u8)
        .map_err(failed)?;
    builder.set_brate(bitrate(kbps)?).map_err(failed)?;
    builder
        .set_mode(if spec.channels == 1 {
            Mode::Mono
        } else {
            Mode::JointStereo
        })
        .map_err(failed)?;
    builder.set_quality(Quality::NearBest).map_err(failed)?;
    // Info-Kopf mit Vorlauf und Auffüllung, damit Player lückenlos spielen.
    builder.set_to_write_vbr_tag(true).map_err(failed)?;
    let mut encoder = builder.build().map_err(failed)?;
    let mut file = BufWriter::new(File::create(out)?);
    let mut data = Vec::new();
    blocks(&mut src, cancelled, |buf, n| {
        data.clear();
        data.reserve(mp3lame_encoder::max_required_buffer_size(n));
        if buf.len() == 1 {
            encoder.encode_to_vec(MonoPcm(&buf[0][..n]), &mut data)
        } else {
            encoder.encode_to_vec(
                DualPcm {
                    left: &buf[0][..n],
                    right: &buf[1][..n],
                },
                &mut data,
            )
        }
        .map_err(failed)?;
        file.write_all(&data)?;
        Ok(())
    })?;
    data.clear();
    data.reserve(mp3lame_encoder::max_required_buffer_size(BLOCK));
    encoder
        .flush_to_vec::<FlushGap>(&mut data)
        .map_err(failed)?;
    file.write_all(&data)?;
    let mut tag = Vec::with_capacity(encoder.lame_tag_size());
    if encoder.lame_tag_encode_to_vec(&mut tag).is_some() {
        file.seek(SeekFrom::Start(encoder.id3v2_tag_size() as u64))?;
        file.write_all(&tag)?;
    }
    file.flush()?;
    Ok(())
}

fn ffmpeg(
    wav: &Path,
    out: &Path,
    codec: &str,
    container: &str,
    kbps: u32,
    cancelled: &dyn Fn() -> bool,
) -> Result<()> {
    // Absolute Pfade: Namen, die mit „-“ beginnen, sind sonst Optionen.
    let (wav, out) = (std::path::absolute(wav)?, std::path::absolute(out)?);
    let program =
        ffmpeg_path().ok_or_else(|| IoError::Encode("ffmpeg ist nicht installiert".into()))?;
    let child = Command::new(program)
        .args(["-nostdin", "-v", "error", "-y", "-i"])
        .arg(wav)
        .args(["-c:a", codec, "-b:a", &format!("{kbps}k"), "-f", container])
        .arg(out)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| IoError::Encode("ffmpeg ist nicht installiert".into()))?;
    crate::decode::wait(child, cancelled, || {
        IoError::Encode(format!("ffmpeg ({codec}) ist fehlgeschlagen"))
    })
}
