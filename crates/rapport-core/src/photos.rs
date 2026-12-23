//! People photos, stored as blobs inside the encrypted vault.
//!
//! The UI crops and resizes images before they get here (a 512 px profile
//! photo and a 96 px thumbnail); the core only checks that both are small,
//! well-formed images and never writes them anywhere but the database.

use base64::Engine;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::invalid;
use crate::{Error, Result, Vault};

/// Largest accepted profile photo.
pub const MAX_PHOTO_BYTES: usize = 1024 * 1024;
/// Largest accepted thumbnail.
pub const MAX_THUMB_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImageFormat {
    Jpeg,
    Png,
    Webp,
}

impl ImageFormat {
    /// Detects the format from the file's magic bytes.
    pub fn sniff(bytes: &[u8]) -> Option<Self> {
        match bytes {
            [0xFF, 0xD8, 0xFF, ..] => Some(Self::Jpeg),
            [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, ..] => Some(Self::Png),
            [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some(Self::Webp),
            _ => None,
        }
    }

    pub fn mime(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
        }
    }
}

/// An image read back from the vault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Photo {
    pub format: ImageFormat,
    pub bytes: Vec<u8>,
}

impl Photo {
    fn from_bytes(bytes: Vec<u8>) -> Result<Self> {
        let format = ImageFormat::sniff(&bytes)
            .ok_or_else(|| Error::Invalid("stored photo has an unknown format".into()))?;
        Ok(Self { format, bytes })
    }

    /// A `data:` URL, which the UI can show under its strict CSP.
    pub fn data_url(&self) -> String {
        format!(
            "data:{};base64,{}",
            self.format.mime(),
            base64::engine::general_purpose::STANDARD.encode(&self.bytes)
        )
    }
}

fn check_image(what: &str, bytes: &[u8], max: usize) -> Result<()> {
    if bytes.is_empty() {
        return invalid(format!("{what} is empty"));
    }
    if bytes.len() > max {
        return invalid(format!(
            "{what} is too large ({} KiB, max {} KiB)",
            bytes.len().div_ceil(1024),
            max / 1024
        ));
    }
    if ImageFormat::sniff(bytes).is_none() {
        return invalid(format!("{what} must be a JPEG, PNG or WebP image"));
    }
    Ok(())
}

impl Vault {
    /// Stores (or replaces) a person's photo and thumbnail.
    pub fn set_person_photo(&self, person_id: i64, photo: &[u8], thumb: &[u8]) -> Result<()> {
        self.get_person(person_id)?;
        check_image("photo", photo, MAX_PHOTO_BYTES)?;
        check_image("thumbnail", thumb, MAX_THUMB_BYTES)?;
        self.conn().execute(
            "INSERT INTO person_photos (person_id, photo, thumb) VALUES (?1, ?2, ?3)
             ON CONFLICT (person_id) DO UPDATE SET photo = excluded.photo, thumb = excluded.thumb,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')",
            params![person_id, photo, thumb],
        )?;
        Ok(())
    }

    /// Removes a person's photo; does nothing if they have none.
    pub fn remove_person_photo(&self, person_id: i64) -> Result<()> {
        self.get_person(person_id)?;
        self.conn().execute(
            "DELETE FROM person_photos WHERE person_id = ?1",
            [person_id],
        )?;
        Ok(())
    }

    /// The full-size photo, if any.
    pub fn person_photo(&self, person_id: i64) -> Result<Option<Photo>> {
        self.photo_column("photo", person_id)
    }

    /// The thumbnail, if any.
    pub fn person_thumb(&self, person_id: i64) -> Result<Option<Photo>> {
        self.photo_column("thumb", person_id)
    }

    /// Every stored thumbnail, by person id (for lists and the graph).
    pub fn person_thumbs(&self) -> Result<Vec<(i64, Photo)>> {
        let mut stmt = self
            .conn()
            .prepare("SELECT person_id, thumb FROM person_photos ORDER BY person_id")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Vec<u8>>(1)?)))?;
        rows.map(|row| {
            let (id, bytes) = row?;
            Ok((id, Photo::from_bytes(bytes)?))
        })
        .collect()
    }

    fn photo_column(&self, col: &str, person_id: i64) -> Result<Option<Photo>> {
        let bytes: Option<Vec<u8>> = self
            .conn()
            .query_row(
                &format!("SELECT {col} FROM person_photos WHERE person_id = ?1"),
                [person_id],
                |r| r.get(0),
            )
            .optional()?;
        bytes.map(Photo::from_bytes).transpose()
    }
}
