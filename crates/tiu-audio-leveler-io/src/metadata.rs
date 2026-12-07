//! Titel, Autor, Cover usw. lesen und in die Ausgabe schreiben.

use crate::{IoError, Result};
use lofty::config::{ParseOptions, WriteOptions};
use lofty::file::TaggedFileExt;
use lofty::picture::{Picture, PictureType};
use lofty::probe::Probe;
use lofty::tag::{ItemKey, Tag, TagExt};
use std::io::Read;
use std::path::Path;

/// Cover-Bilder über dieser Größe werden abgelehnt.
const MAX_COVER: u64 = 16 << 20;

/// Textfelder, die übernommen werden, mit ihrem Namen für Anwender.
const FIELDS: [(&str, ItemKey); 14] = [
    ("title", ItemKey::TrackTitle),
    ("artist", ItemKey::TrackArtist),
    ("album", ItemKey::AlbumTitle),
    ("album-artist", ItemKey::AlbumArtist),
    ("genre", ItemKey::Genre),
    ("date", ItemKey::RecordingDate),
    ("comment", ItemKey::Comment),
    ("track", ItemKey::TrackNumber),
    ("track-total", ItemKey::TrackTotal),
    ("disc", ItemKey::DiscNumber),
    ("composer", ItemKey::Composer),
    ("copyright", ItemKey::CopyrightMessage),
    ("publisher", ItemKey::Publisher),
    ("language", ItemKey::Language),
];

/// Namen der Felder, die sich setzen lassen.
pub fn metadata_fields() -> impl Iterator<Item = &'static str> {
    FIELDS.iter().map(|f| f.0)
}

/// Metadaten einer Datei bzw. Vorgaben für die Ausgabe.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Metadata {
    /// Feldname → Wert.
    fields: Vec<(&'static str, String)>,
    pictures: Vec<Picture>,
}

impl Metadata {
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty() && self.pictures.is_empty()
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|f| f.0 == name)
            .map(|f| f.1.as_str())
    }

    /// Setzt ein Feld; ein leerer Wert entfernt es.
    pub fn set(&mut self, name: &str, value: &str) -> std::result::Result<(), String> {
        let name = FIELDS
            .iter()
            .find(|f| f.0 == name)
            .map(|f| f.0)
            .ok_or_else(|| {
                format!(
                    "unbekanntes Metadatenfeld „{name}“ (möglich: {})",
                    metadata_fields().collect::<Vec<_>>().join(", ")
                )
            })?;
        self.fields.retain(|f| f.0 != name);
        if !value.is_empty() {
            self.fields.push((name, value.to_string()));
        }
        Ok(())
    }

    /// Cover aus einer Bilddatei (JPEG oder PNG).
    pub fn set_cover(&mut self, path: &Path) -> std::result::Result<(), String> {
        let fail = |e: &dyn std::fmt::Display| format!("Cover {}: {e}", path.display());
        let mut data = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(MAX_COVER + 1).read_to_end(&mut data))
            .map_err(|e| fail(&e))?;
        if data.len() as u64 > MAX_COVER {
            return Err(fail(&"größer als 16 MB"));
        }
        let mime = match data.get(..4) {
            Some([0xFF, 0xD8, 0xFF, _]) => lofty::picture::MimeType::Jpeg,
            Some([0x89, b'P', b'N', b'G']) => lofty::picture::MimeType::Png,
            _ => return Err(fail(&"nur JPEG oder PNG")),
        };
        self.pictures = vec![
            Picture::unchecked(data)
                .pic_type(PictureType::CoverFront)
                .mime_type(mime)
                .build(),
        ];
        Ok(())
    }

    pub fn has_cover(&self) -> bool {
        !self.pictures.is_empty()
    }

    /// Vorgaben aus `other` über diese Metadaten legen.
    pub fn overlay(&mut self, other: &Metadata) {
        for (name, value) in &other.fields {
            self.fields.retain(|f| f.0 != *name);
            self.fields.push((name, value.clone()));
        }
        if !other.pictures.is_empty() {
            self.pictures = other.pictures.clone();
        }
    }

    /// Metadaten einer Audiodatei; unlesbare oder fehlende ergeben „leer“.
    pub fn read(path: &Path) -> Metadata {
        let tagged = Probe::open(path)
            .and_then(|p| Ok(p.guess_file_type()?))
            .map(|p| p.options(ParseOptions::new().read_properties(false)))
            .and_then(Probe::read);
        let Ok(tagged) = tagged else {
            return Metadata::default();
        };
        let mut m = Metadata::default();
        // Haupt-Tag zuerst; weitere ergänzen nur fehlende Felder.
        let primary = tagged.primary_tag();
        for tag in primary.into_iter().chain(tagged.tags()) {
            for (name, key) in FIELDS {
                if m.get(name).is_none()
                    && let Some(v) = tag.get_string(key).filter(|v| !v.is_empty())
                {
                    m.fields.push((name, v.to_string()));
                }
            }
            if m.pictures.is_empty() {
                m.pictures = tag.pictures().to_vec();
            }
        }
        m
    }

    /// In eine fertige Audiodatei schreiben (Format wird am Inhalt erkannt).
    pub fn write(&self, path: &Path) -> Result<()> {
        if self.is_empty() {
            return Ok(());
        }
        let fail = |e: &dyn std::fmt::Display| IoError::Encode(format!("Metadaten: {e}"));
        let mut head = [0u8; 4];
        std::fs::File::open(path)?.read_exact(&mut head)?;
        if &head == b"RF64" {
            return Err(fail(&"in RF64-Dateien (über 4 GB) nicht unterstützt"));
        }
        let kind = Probe::open(path)
            .map_err(|e| fail(&e))?
            .guess_file_type()?
            .file_type()
            .ok_or_else(|| fail(&"unbekanntes Format"))?;
        let mut tag = Tag::new(kind.primary_tag_type());
        for (name, key) in FIELDS {
            if let Some(v) = self.get(name) {
                tag.insert_text(key, v.to_string());
            }
        }
        for p in &self.pictures {
            tag.push_picture(p.clone());
        }
        tag.save_to_path(path, WriteOptions::default())
            .map_err(|e| fail(&e))
    }
}
