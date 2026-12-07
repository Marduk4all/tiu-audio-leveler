//! Broadcast-Chunks einer WAV-Datei (EBU Tech 3285 BWF, iXML, Cue-Marker),
//! die beim Bearbeiten erhalten bleiben sollen.
//!
//! Gelesen werden `bext`, `iXML`, `cue ` und `LIST` vom Typ `adtl` (Namen der
//! Marker) – vor und nach dem `data`-Chunk, auch in RF64/BW64-Dateien. Die
//! Pipeline ändert weder Länge noch Zeitlage; Zeitreferenz (`bext`) und
//! Cue-Positionen (Samples) bleiben deshalb gültig.
//!
//! Die Chunks werden beim Schreiben zwischen `fmt ` und `data` eingefügt. Nur
//! die Lautheitsfelder von `bext` ab Version 2 beschreiben das Signal und
//! werden nach der Bearbeitung neu gesetzt ([`patch_bext_loudness`]).

use crate::{IoError, Result};
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::path::Path;

/// Größter Chunk, der übernommen wird (iXML und Cue-Listen sind klein).
const MAX_CHUNK: u64 = 16 << 20;
const U32_SENTINEL: u32 = 0xFFFF_FFFF;

/// Kleinste Größe eines `bext`-Chunks ab Version 2 (ohne Coding History).
const BEXT_V2_LEN: usize = 602;
const BEXT_VERSION: usize = 346;
const BEXT_LOUDNESS: usize = 412;
/// „Nicht gemessen“ in den `bext`-Lautheitsfeldern.
const NOT_SET: i16 = 0x7FFF;

/// Übernommene Chunks in Dateireihenfolge.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BroadcastChunks {
    chunks: Vec<([u8; 4], Vec<u8>)>,
    /// Chunks, die zu groß waren und weggelassen wurden.
    pub skipped: Vec<String>,
}

fn name(tag: &[u8; 4]) -> String {
    String::from_utf8_lossy(tag).into_owned()
}

impl BroadcastChunks {
    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }

    /// Namen der übernommenen Chunks, z. B. `bext`, `iXML`, `cue `, `LIST/adtl`.
    pub fn names(&self) -> Vec<String> {
        self.chunks
            .iter()
            .map(|(t, d)| {
                if t == b"LIST" {
                    format!("LIST/{}", name(&[d[0], d[1], d[2], d[3]]))
                } else {
                    name(t).trim_end().to_string()
                }
            })
            .collect()
    }

    /// Anzahl der Cue-Punkte.
    pub fn cue_points(&self) -> u32 {
        self.get(b"cue ")
            .filter(|d| d.len() >= 4)
            .map_or(0, |d| u32::from_le_bytes([d[0], d[1], d[2], d[3]]))
    }

    pub fn get(&self, tag: &[u8; 4]) -> Option<&[u8]> {
        self.chunks
            .iter()
            .find(|(t, _)| t == tag)
            .map(|(_, d)| d.as_slice())
    }

    /// Ohne `iXML` (z. B. wenn sich die Kanalzahl ändert und die Spurliste
    /// nicht mehr passt).
    pub fn without_ixml(mut self) -> Self {
        self.chunks.retain(|(t, _)| t != b"iXML");
        self
    }

    /// Serialisiert für das Schreiben: Kennung, Größe, Daten, Füllbyte.
    pub(crate) fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for (tag, data) in &self.chunks {
            out.extend_from_slice(tag);
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(data);
            if data.len() % 2 == 1 {
                out.push(0);
            }
        }
        out
    }

    /// Liest die Chunks einer WAV/RF64-Datei. Andere Formate und unlesbare
    /// Dateien ergeben „leer“.
    pub fn read(path: &Path) -> BroadcastChunks {
        File::open(path)
            .ok()
            .and_then(|f| scan(&mut BufReader::new(f)).ok())
            .unwrap_or_default()
    }
}

fn keep(tag: &[u8; 4]) -> bool {
    matches!(tag, b"bext" | b"iXML" | b"cue " | b"LIST")
}

fn read_exact_or_eof<R: Read>(r: &mut R, buf: &mut [u8]) -> Result<bool> {
    match r.read_exact(buf) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => Ok(false),
        Err(e) => Err(e.into()),
    }
}

fn scan<R: Read + Seek>(r: &mut R) -> Result<BroadcastChunks> {
    let len = r.seek(SeekFrom::End(0))?;
    r.seek(SeekFrom::Start(0))?;
    let mut head = [0u8; 12];
    if !read_exact_or_eof(r, &mut head)? {
        return Err(IoError::NotWav);
    }
    let rf64 = match &head[..4] {
        b"RIFF" => false,
        b"RF64" | b"BW64" => true,
        _ => return Err(IoError::NotWav),
    };
    if &head[8..12] != b"WAVE" {
        return Err(IoError::NotWav);
    }
    let mut out = BroadcastChunks::default();
    let mut ds64_data: Option<u64> = None;
    let mut pos = 12u64;
    while pos + 8 <= len {
        let mut h = [0u8; 8];
        if !read_exact_or_eof(r, &mut h)? {
            break;
        }
        let tag = [h[0], h[1], h[2], h[3]];
        let size32 = u32::from_le_bytes([h[4], h[5], h[6], h[7]]);
        pos += 8;
        let mut size = size32 as u64;
        if &tag == b"ds64" {
            let mut d = vec![0u8; size.min(28) as usize];
            if !read_exact_or_eof(r, &mut d)? {
                break;
            }
            if d.len() >= 16 {
                ds64_data = Some(u64::from_le_bytes(d[8..16].try_into().unwrap()));
            }
            r.seek(SeekFrom::Start(pos + size))?;
        } else if &tag == b"data" {
            if rf64 && size32 == U32_SENTINEL {
                size = ds64_data.unwrap_or(0);
            }
            if size == 0 && size32 == U32_SENTINEL {
                break;
            }
            r.seek(SeekFrom::Start(pos.saturating_add(size)))?;
        } else if keep(&tag) {
            if size > MAX_CHUNK {
                out.skipped.push(name(&tag).trim_end().to_string());
                r.seek(SeekFrom::Start(pos + size))?;
            } else {
                let mut d = vec![0u8; size as usize];
                if !read_exact_or_eof(r, &mut d)? {
                    break;
                }
                // Von LIST nur die Marker-Namen (adtl); INFO behandeln die Metadaten.
                if &tag != b"LIST" || (d.len() >= 4 && &d[..4] == b"adtl") {
                    out.chunks.push((tag, d));
                }
            }
        } else {
            r.seek(SeekFrom::Start(pos + size))?;
        }
        pos = pos.saturating_add(size + (size % 2));
        r.seek(SeekFrom::Start(pos))?;
    }
    Ok(out)
}

/// Gemessene Lautheit für die `bext`-Felder (ab Version 2).
#[derive(Debug, Clone, Copy)]
pub struct BextLoudness {
    pub integrated_lufs: Option<f64>,
    pub range_lu: Option<f64>,
    pub true_peak_dbtp: Option<f64>,
}

fn field(v: Option<f64>) -> i16 {
    v.filter(|x| x.is_finite() && x.abs() < 327.0)
        .map_or(NOT_SET, |x| (x * 100.0).round() as i16)
}

/// Setzt die Lautheitsfelder im `bext`-Chunk einer fertigen WAV-Datei und die
/// Version auf 2. Momentan- und Kurzzeit-Maximum werden als „nicht gemessen“
/// markiert. Liefert `false`, wenn kein ausreichend großer `bext`-Chunk da ist
/// (dann bleibt die Datei unverändert).
pub fn patch_bext_loudness(path: &Path, l: BextLoudness) -> Result<bool> {
    let mut f = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)?;
    let len = f.seek(SeekFrom::End(0))?;
    f.seek(SeekFrom::Start(12))?;
    let mut pos = 12u64;
    while pos + 8 <= len {
        let mut h = [0u8; 8];
        f.seek(SeekFrom::Start(pos))?;
        if !read_exact_or_eof(&mut f, &mut h)? {
            break;
        }
        let size = u32::from_le_bytes([h[4], h[5], h[6], h[7]]) as u64;
        if &h[..4] == b"bext" {
            if (size as usize) < BEXT_V2_LEN {
                return Ok(false);
            }
            let base = pos + 8;
            f.seek(SeekFrom::Start(base + BEXT_VERSION as u64))?;
            f.write_all(&2u16.to_le_bytes())?;
            f.seek(SeekFrom::Start(base + BEXT_LOUDNESS as u64))?;
            for v in [
                field(l.integrated_lufs),
                field(l.range_lu),
                field(l.true_peak_dbtp),
                NOT_SET,
                NOT_SET,
            ] {
                f.write_all(&v.to_le_bytes())?;
            }
            f.flush()?;
            return Ok(true);
        }
        if &h[..4] == b"data" && size == U32_SENTINEL as u64 {
            return Ok(false);
        }
        pos += 8 + size + (size % 2);
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AudioSink, AudioSource, AudioSpec, SampleFormat, WavReader, WavWriter};
    use std::io::Cursor;

    fn spec() -> AudioSpec {
        AudioSpec {
            sample_rate: 48_000,
            channels: 1,
            format: SampleFormat::Int16,
        }
    }

    pub fn sample_chunks() -> BroadcastChunks {
        let mut bext = vec![0u8; BEXT_V2_LEN + 9];
        bext[..11].copy_from_slice(b"Beschreibun");
        bext[338..346].copy_from_slice(&123_456u64.to_le_bytes());
        let mut cue = 2u32.to_le_bytes().to_vec();
        for (id, pos) in [(1u32, 4800u32), (2, 9600)] {
            cue.extend_from_slice(&id.to_le_bytes());
            cue.extend_from_slice(&pos.to_le_bytes());
            cue.extend_from_slice(b"data");
            cue.extend_from_slice(&[0u8; 4]);
            cue.extend_from_slice(&[0u8; 4]);
            cue.extend_from_slice(&pos.to_le_bytes());
        }
        let mut adtl = b"adtl".to_vec();
        adtl.extend_from_slice(b"labl");
        adtl.extend_from_slice(&9u32.to_le_bytes());
        adtl.extend_from_slice(&1u32.to_le_bytes());
        adtl.extend_from_slice(b"Intro\0"); // ungerade Länge: Füllbyte folgt
        adtl.push(0);
        BroadcastChunks {
            chunks: vec![
                (*b"bext", bext),
                (*b"iXML", b"<BWFXML><PROJECT>x</PROJECT></BWFXML>".to_vec()),
                (*b"cue ", cue),
                (*b"LIST", adtl),
            ],
            skipped: Vec::new(),
        }
    }

    fn write(chunks: &BroadcastChunks) -> Vec<u8> {
        let mut w = WavWriter::new_with_chunks(Cursor::new(Vec::new()), spec(), chunks).unwrap();
        let data = vec![
            (0..1000)
                .map(|i| (i as f32 * 0.01).sin() * 0.5)
                .collect::<Vec<f32>>(),
        ];
        w.write(&data, 1000).unwrap();
        w.into_inner().unwrap().into_inner()
    }

    #[test]
    fn chunks_survive_a_write_and_read_roundtrip() {
        let chunks = sample_chunks();
        let bytes = write(&chunks);
        // RIFF-Größe stimmt mit der Dateigröße überein.
        let riff = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        assert_eq!(riff, bytes.len() - 8);
        // Audio bleibt lesbar.
        let mut r = WavReader::new(Cursor::new(bytes.clone())).unwrap();
        assert_eq!(r.total_frames(), 1000);
        let mut out = vec![Vec::new()];
        assert_eq!(r.read(&mut out, 2000).unwrap(), 1000);
        // Chunks identisch.
        let back = scan(&mut Cursor::new(bytes)).unwrap();
        assert_eq!(back.chunks, chunks.chunks);
        assert_eq!(back.names(), ["bext", "iXML", "cue", "LIST/adtl"]);
        assert_eq!(back.cue_points(), 2);
    }

    #[test]
    fn chunks_after_data_are_found_and_info_lists_are_ignored() {
        let mut bytes = write(&BroadcastChunks::default());
        let chunks = sample_chunks();
        // Hinter dem data-Chunk anhängen, dazu eine LIST/INFO.
        let mut tail = chunks.to_bytes();
        let info = b"INFOINAM\x04\x00\x00\x00abc\0";
        tail.extend_from_slice(b"LIST");
        tail.extend_from_slice(&(info.len() as u32).to_le_bytes());
        tail.extend_from_slice(info);
        bytes.extend_from_slice(&tail);
        let riff = (bytes.len() - 8) as u32;
        bytes[4..8].copy_from_slice(&riff.to_le_bytes());
        let back = scan(&mut Cursor::new(bytes)).unwrap();
        assert_eq!(back.chunks, chunks.chunks);
    }

    #[test]
    fn not_a_wav_gives_empty() {
        assert!(scan(&mut Cursor::new(b"fLaC....".to_vec())).is_err());
        assert!(BroadcastChunks::read(Path::new("/nonexistent/x.wav")).is_empty());
    }

    #[test]
    fn bext_loudness_is_patched_in_place() {
        let dir = std::env::temp_dir().join(format!("tiu-bext-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.wav");
        let bytes = write(&sample_chunks());
        std::fs::write(&p, &bytes).unwrap();
        assert!(
            patch_bext_loudness(
                &p,
                BextLoudness {
                    integrated_lufs: Some(-16.04),
                    range_lu: Some(5.5),
                    true_peak_dbtp: None,
                },
            )
            .unwrap()
        );
        let patched = std::fs::read(&p).unwrap();
        assert_eq!(patched.len(), bytes.len());
        let back = BroadcastChunks::read(&p);
        let b = back.get(b"bext").unwrap();
        assert_eq!(u16::from_le_bytes([b[346], b[347]]), 2);
        assert_eq!(i16::from_le_bytes([b[412], b[413]]), -1604);
        assert_eq!(i16::from_le_bytes([b[414], b[415]]), 550);
        assert_eq!(i16::from_le_bytes([b[416], b[417]]), NOT_SET);
        // Zeitreferenz und Beschreibung unberührt.
        assert_eq!(&b[..11], b"Beschreibun");
        assert_eq!(u64::from_le_bytes(b[338..346].try_into().unwrap()), 123_456);
        // Zu kurzer bext (Version 0/1) bleibt unberührt.
        let short = BroadcastChunks {
            chunks: vec![(*b"bext", vec![0u8; 358])],
            skipped: Vec::new(),
        };
        std::fs::write(&p, write(&short)).unwrap();
        assert!(
            !patch_bext_loudness(
                &p,
                BextLoudness {
                    integrated_lufs: Some(-16.0),
                    range_lu: None,
                    true_peak_dbtp: None
                }
            )
            .unwrap()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
