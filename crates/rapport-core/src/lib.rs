//! Rapport core: an encrypted, single-file "work CRM" vault.
//!
//! Everything lives in one SQLCipher (AES-256) database unlocked with a master
//! password. This crate has no GUI or network dependencies so it can be tested
//! on its own; the Tauri app is a thin command layer over [`Vault`].

pub mod assistant;
pub mod colleagues;
mod error;
pub mod exchange;
mod fts;
mod schema;

pub mod history;
pub mod interactions;
pub mod intro;
pub mod landscape;
pub mod models;
pub mod org;
pub mod people;
pub mod personal;
pub mod photos;
pub mod projects;
pub mod ranking;
pub mod relationships;
pub mod roles;
pub mod search;
pub mod settings;
pub mod topics;
pub mod vault;

pub use colleagues::Colleague;
pub use error::{Error, Result};
pub use exchange::{ExchangeDoc, ImportConflict, ImportCounts, ImportReport, EXCHANGE_FORMAT};
pub use history::{TimelineEntry, TimelineKind};
pub use landscape::{Landscape, LandscapeEdge, LandscapeNode, NodePosition};
pub use models::*;
pub use personal::{CalendarEvent, FamilyMember, KeyDate, Personal};
pub use photos::{ImageFormat, Photo};
pub use ranking::{Candidate, Target};
pub use roles::{RoleCount, RoleHolder};
pub use search::{PersonHit, SearchResults, HIGHLIGHT_END, HIGHLIGHT_START};
pub use settings::Settings;
pub use vault::Vault;
