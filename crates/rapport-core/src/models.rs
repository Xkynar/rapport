use rusqlite::types::{Assign, FromSql, FromSqlError, FromSqlResult, ToSql, ValueRef};
use serde::{Deserialize, Serialize};

macro_rules! text_enum {
    ($name:ident { $($variant:ident => $s:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "lowercase")]
        pub enum $name { $($variant),+ }

        impl $name {
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $s),+ }
            }
        }

        impl std::str::FromStr for $name {
            type Err = String;
            fn from_str(s: &str) -> Result<Self, String> {
                match s { $($s => Ok(Self::$variant),)+ other => Err(format!("unknown {}: {other}", stringify!($name))) }
            }
        }

        impl ToSql for $name {
            fn to_sql(&self, a: Assign) -> rusqlite::Result<()> {
                self.as_str().to_sql(a)
            }
        }

        impl FromSql for $name {
            fn column_result(v: ValueRef<'_>) -> FromSqlResult<Self> {
                v.as_str()?.parse().map_err(|e: String| FromSqlError::Other(e.into()))
            }
        }
    };
}

text_enum!(OrgKind { Company => "company", Department => "department", Team => "team" });
text_enum!(MembershipKind { Employee => "employee", External => "external", Contractor => "contractor" });

#[allow(clippy::derivable_impls)] // the enum is defined by text_enum!
impl Default for OrgKind {
    fn default() -> Self {
        Self::Team
    }
}

#[allow(clippy::derivable_impls)]
impl Default for MembershipKind {
    fn default() -> Self {
        Self::Employee
    }
}

impl MembershipKind {
    /// Employed by the unit's company (their home), as opposed to working
    /// there while employed elsewhere.
    pub fn is_home(self) -> bool {
        self == Self::Employee
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PersonRef {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Person {
    pub id: i64,
    pub name: String,
    /// Headline: their role in their home unit, or a title stored on the
    /// person if they have none.
    pub title: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub location: Option<String>,
    pub notes: String,
    pub is_me: bool,
    pub created_at: String,
    pub updated_at: String,
    /// Whether a photo is stored in the vault for this person.
    #[serde(default)]
    pub has_photo: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PersonInput {
    pub name: String,
    /// Legacy free-text title. Roles belong on unit memberships; on update
    /// `None` keeps the stored value and `Some("")` clears it.
    pub title: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub location: Option<String>,
    pub notes: String,
}

impl PersonInput {
    pub fn named(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrgUnit {
    pub id: i64,
    pub name: String,
    pub kind: OrgKind,
    pub parent_id: Option<i64>,
    pub notes: String,
    /// Short name or acronym ("NWC", "PLAT").
    #[serde(default)]
    pub alias: String,
    /// What the unit does.
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub location: String,
    /// A URL or internal reference (wiki page, Slack channel…). Never fetched.
    #[serde(default)]
    pub link: String,
    /// `#rrggbb`, or empty for the default colour of its kind.
    #[serde(default)]
    pub color: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OrgUnitInput {
    pub name: String,
    pub kind: OrgKind,
    #[serde(default)]
    pub parent_id: Option<i64>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub alias: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub link: String,
    #[serde(default)]
    pub color: String,
}

/// A person's membership in an org unit, as seen from the person.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Membership {
    pub org_unit: OrgUnit,
    pub role: Option<String>,
    /// Employee (home) or external / contractor.
    #[serde(default)]
    pub kind: MembershipKind,
    /// When they joined (`YYYY-MM` or `YYYY-MM-DD`), if known.
    #[serde(default)]
    pub since: Option<String>,
    /// When they left. Set means this is a past membership.
    #[serde(default)]
    pub until: Option<String>,
}

/// A member of an org unit or project, as seen from the unit/project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Member {
    pub person: PersonRef,
    pub role: Option<String>,
    /// For org units: employee or external / contractor. Always `employee`
    /// for projects.
    #[serde(default)]
    pub kind: MembershipKind,
    /// When they joined (`YYYY-MM` or `YYYY-MM-DD`), if known.
    #[serde(default)]
    pub since: Option<String>,
    /// When they left. Set means this is a past membership.
    #[serde(default)]
    pub until: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub id: i64,
    pub name: String,
    pub description: String,
    /// No planned end (what used to be called a product, e.g. "Checkout app").
    #[serde(default)]
    pub ongoing: bool,
    /// The units (usually teams) that work on it.
    #[serde(default)]
    pub unit_ids: Vec<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProjectInput {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub ongoing: bool,
    /// The units that work on it. `None` leaves the current links alone.
    #[serde(default)]
    pub unit_ids: Option<Vec<i64>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectRole {
    pub project: Project,
    pub role: Option<String>,
    /// When they joined (`YYYY-MM` or `YYYY-MM-DD`), if known.
    #[serde(default)]
    pub since: Option<String>,
    /// When they left. Set means this is a past membership.
    #[serde(default)]
    pub until: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Topic {
    pub id: i64,
    pub name: String,
}

/// How good someone is at a topic: -2 very weak, -1 weak, 0 neutral, 1 good, 2 expert.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonTopic {
    pub topic: Topic,
    pub level: i64,
    pub note: String,
}

/// A topic holder, as seen from the topic.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TopicHolder {
    pub person: PersonRef,
    pub level: i64,
    pub note: String,
}

/// Directed: how `from` relates to / feels about `to`.
/// Sentiment: -2 hostile, -1 cool, 0 acquainted (they know each
/// other, no strong feeling either way), 1 friendly, 2 close.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
/// How two people get along: one entry per pair, as judged by the vault
/// owner. `a` and `b` are in no particular order, except that
/// [`Vault::relationships_of`] puts the person asked about in `a`.
pub struct Relationship {
    pub id: i64,
    pub a: PersonRef,
    pub b: PersonRef,
    pub kind: String,
    pub sentiment: i64,
    pub notes: String,
}

impl Relationship {
    /// The other person, seen from `person_id`.
    pub fn other(&self, person_id: i64) -> &PersonRef {
        if self.a.id == person_id {
            &self.b
        } else {
            &self.a
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RelationshipInput {
    pub a_id: i64,
    pub b_id: i64,
    pub kind: String,
    #[serde(default)]
    pub sentiment: i64,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Interaction {
    pub id: i64,
    pub person_id: i64,
    /// `YYYY-MM-DD`
    pub date: String,
    pub kind: String,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InteractionInput {
    pub person_id: i64,
    pub date: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub summary: String,
}

/// Everything about one person, for the detail view.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonDetail {
    pub person: Person,
    pub memberships: Vec<Membership>,
    pub projects: Vec<ProjectRole>,
    pub topics: Vec<PersonTopic>,
    /// Everyone this person has a relationship with (they are always `a`).
    pub relationships: Vec<Relationship>,
    pub interactions: Vec<Interaction>,
    pub personal: crate::Personal,
}

pub fn sentiment_label(s: i64) -> &'static str {
    match s {
        i64::MIN..=-2 => "hostile",
        -1 => "cool",
        0 => "acquainted",
        1 => "friendly",
        _ => "close",
    }
}

pub fn level_label(l: i64) -> &'static str {
    match l {
        i64::MIN..=-2 => "very weak",
        -1 => "weak",
        0 => "neutral",
        1 => "good",
        _ => "expert",
    }
}

/// Formats a `YYYY-MM[-DD]` date for reasons: "Mar 2026". Falls back to the input.
pub fn month_year(date: &str) -> String {
    const M: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    match (
        date.get(0..4),
        date.get(5..7).and_then(|m| m.parse::<usize>().ok()),
    ) {
        (Some(y), Some(m)) if (1..=12).contains(&m) => format!("{} {y}", M[m - 1]),
        _ => date.to_string(),
    }
}
