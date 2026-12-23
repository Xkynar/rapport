//! Personal details worth remembering about someone: family (with birth years
//! so ages stay current), key dates (birthdays, anniversaries, one-off
//! events) and interests. Interests are reusable tags like
//! roles: "cycling" and "Cycling" are the same interest.

use std::collections::{HashMap, HashSet};

use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::exchange::fold_name;
use crate::interactions::check_date;
use crate::roles::RoleCount;
use crate::{fts, Error, PersonRef, Result, Vault};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FamilyMember {
    pub name: String,
    /// "partner", "daughter", "son"…
    pub relation: String,
    pub birth_year: Option<i64>,
    /// `MM-DD`, when their birthday is known.
    pub birthday: Option<String>,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyDate {
    /// "Birthday", "Joined Acme", "Wedding", "Moving house"…
    pub label: String,
    /// `YYYY-MM-DD`, or `MM-DD` when the year isn't known.
    pub date: String,
    /// Comes back every year (birthdays, anniversaries). Otherwise a one-off.
    #[serde(default = "yes")]
    pub yearly: bool,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Personal {
    pub family: Vec<FamilyMember>,
    pub dates: Vec<KeyDate>,
    /// Interests and hobbies, as tags.
    pub interests: Vec<String>,
}

/// One occurrence of a birthday or other date (for "Coming up").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarEvent {
    /// `YYYY-MM-DD` of this occurrence.
    pub date: String,
    pub person: PersonRef,
    /// "Birthday", "Mia's birthday (daughter)", "Wedding anniversary"…
    pub title: String,
    /// "turns 7", "5 years", when the year is known.
    pub detail: Option<String>,
    /// birthday / family / date
    pub kind: String,
}

fn clean(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `MM-DD` with a real month and day (29 Feb allowed).
fn check_month_day(field: &str, md: &str) -> Result<()> {
    check_date(&format!("2000-{md}"))
        .map_err(|_| Error::Invalid(format!("{field} must look like MM-DD, got {md:?}")))
}

fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

/// This year's date for a yearly `MM-DD` (29 Feb falls on 28 Feb otherwise).
fn on_year(year: i64, md: &str) -> String {
    if md == "02-29" && !is_leap(year) {
        format!("{year:04}-02-28")
    } else {
        format!("{year:04}-{md}")
    }
}

fn year_of(d: &str) -> i64 {
    d.get(..4).and_then(|y| y.parse().ok()).unwrap_or(0)
}

impl Vault {
    /// Someone's personal details.
    pub fn personal(&self, person_id: i64) -> Result<Personal> {
        let c = self.conn();
        let mut st = c.prepare(
            "SELECT name, relation, birth_year, birthday, notes FROM family_members WHERE person_id = ?1 ORDER BY position, id",
        )?;
        let family = st
            .query_map([person_id], |r| {
                Ok(FamilyMember {
                    name: r.get(0)?,
                    relation: r.get(1)?,
                    birth_year: r.get(2)?,
                    birthday: r.get(3)?,
                    notes: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut st = c.prepare(
            "SELECT label, date, yearly FROM key_dates WHERE person_id = ?1 ORDER BY position, id",
        )?;
        let dates = st
            .query_map([person_id], |r| {
                Ok(KeyDate {
                    label: r.get(0)?,
                    date: r.get(1)?,
                    yearly: r.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut st = c.prepare("SELECT name FROM person_interests WHERE person_id = ?1")?;
        let mut interests: Vec<String> = st
            .query_map([person_id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        interests.sort_by_key(|i| fold_name(i));
        Ok(Personal {
            family,
            dates,
            interests,
        })
    }

    /// Replaces someone's personal details. Interests reuse existing
    /// spellings ("cycling" becomes "Cycling" if that's in use).
    pub fn set_personal(&self, person_id: i64, p: &Personal) -> Result<Personal> {
        self.get_person(person_id)?;
        // Validate everything first.
        let mut family = Vec::new();
        for f in &p.family {
            let name = clean(&f.name);
            if name.is_empty() {
                continue;
            }
            if let Some(y) = f.birth_year {
                if !(1900..=2200).contains(&y) {
                    return Err(Error::Invalid(format!(
                        "{name}'s birth year looks wrong: {y}"
                    )));
                }
            }
            let birthday = f
                .birthday
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from);
            if let Some(b) = &birthday {
                check_month_day(&format!("{name}'s birthday"), b)?;
            }
            family.push(FamilyMember {
                name,
                relation: clean(&f.relation),
                birth_year: f.birth_year,
                birthday,
                notes: f.notes.trim().to_string(),
            });
        }
        let mut dates = Vec::new();
        for d in &p.dates {
            let label = clean(&d.label);
            let date = d.date.trim().to_string();
            if label.is_empty() && date.is_empty() {
                continue;
            }
            if label.is_empty() {
                return Err(Error::Invalid(
                    "each date needs a name, e.g. Birthday".into(),
                ));
            }
            match date.len() {
                5 if d.yearly => check_month_day(&label, &date)?,
                5 => {
                    return Err(Error::Invalid(format!(
                        "{label}: a one-off date needs a year (YYYY-MM-DD)"
                    )))
                }
                _ => check_date(&date).map_err(|_| {
                    Error::Invalid(format!(
                        "{label}: the date must look like YYYY-MM-DD or MM-DD, got {date:?}"
                    ))
                })?,
            }
            dates.push(KeyDate {
                label,
                date,
                yearly: d.yearly,
            });
        }
        let known = self.interest_names()?;
        let mut seen = HashSet::new();
        let mut interests = Vec::new();
        for i in &p.interests {
            let i = clean(i);
            let k = fold_name(&i);
            if k.is_empty() || !seen.insert(k.clone()) {
                continue;
            }
            interests.push(known.get(&k).cloned().unwrap_or(i));
        }

        let tx = self.tx()?;
        for t in ["family_members", "key_dates", "person_interests"] {
            tx.execute(
                &format!("DELETE FROM {t} WHERE person_id = ?1"),
                [person_id],
            )?;
        }
        for (n, f) in family.iter().enumerate() {
            tx.execute(
                "INSERT INTO family_members (person_id, position, name, relation, birth_year, birthday, notes) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![person_id, n as i64, f.name, f.relation, f.birth_year, f.birthday, f.notes],
            )?;
        }
        for (n, d) in dates.iter().enumerate() {
            tx.execute(
                "INSERT INTO key_dates (person_id, position, label, date, yearly) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![person_id, n as i64, d.label, d.date, d.yearly],
            )?;
        }
        for i in &interests {
            tx.execute(
                "INSERT INTO person_interests (person_id, name) VALUES (?1, ?2)",
                params![person_id, i],
            )?;
        }
        fts::reindex_person(&tx, person_id)?;
        tx.commit()?;
        self.personal(person_id)
    }

    /// Existing interest spellings by folded name (most used wins).
    fn interest_names(&self) -> Result<HashMap<String, String>> {
        let mut st = self
            .conn()
            .prepare("SELECT name, count(*) FROM person_interests GROUP BY name")?;
        let rows: Vec<(String, i64)> = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut best: HashMap<String, (String, i64)> = HashMap::new();
        for (name, n) in rows {
            let e = best.entry(fold_name(&name)).or_insert((name.clone(), 0));
            if n > e.1 || (n == e.1 && name < e.0) {
                *e = (name, n);
            }
        }
        Ok(best.into_iter().map(|(k, (n, _))| (k, n)).collect())
    }

    /// All interests in use, with how many people have each.
    pub fn list_interests(&self) -> Result<Vec<RoleCount>> {
        let names = self.interest_names()?;
        let mut st = self
            .conn()
            .prepare("SELECT name, person_id FROM person_interests")?;
        let rows: Vec<(String, i64)> = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut people: HashMap<String, HashSet<i64>> = HashMap::new();
        for (name, p) in rows {
            people.entry(fold_name(&name)).or_default().insert(p);
        }
        let mut out: Vec<RoleCount> = names
            .into_iter()
            .map(|(k, name)| RoleCount {
                people: people.get(&k).map_or(0, |s| s.len() as i64),
                name,
            })
            .collect();
        out.sort_by_key(|r| fold_name(&r.name));
        Ok(out)
    }

    /// Everyone with an interest (ignoring case and accents), by name.
    pub fn people_with_interest(&self, interest: &str) -> Result<Vec<PersonRef>> {
        let key = fold_name(interest);
        let mut st = self.conn().prepare(
            "SELECT DISTINCT p.id, p.name, i.name FROM person_interests i JOIN people p ON p.id = i.person_id",
        )?;
        let rows: Vec<(i64, String, String)> = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut out: Vec<PersonRef> = rows
            .into_iter()
            .filter(|(_, _, i)| fold_name(i) == key)
            .map(|(id, name, _)| PersonRef { id, name })
            .collect();
        out.sort_by_key(|p| fold_name(&p.name));
        out.dedup_by_key(|p| p.id);
        Ok(out)
    }

    /// Renames an interest everywhere; renaming onto another merges them.
    pub fn rename_interest(&self, from: &str, to: &str) -> Result<String> {
        let to = clean(to);
        if to.is_empty() {
            return Err(Error::Invalid("an interest needs a name".into()));
        }
        let (fk, tk) = (fold_name(from), fold_name(&to));
        let names = self.interest_names()?;
        if !names.contains_key(&fk) {
            return Err(Error::NotFound(format!("interest \"{}\"", from.trim())));
        }
        let target = if tk == fk {
            to
        } else {
            names.get(&tk).cloned().unwrap_or(to)
        };
        let mut st = self
            .conn()
            .prepare("SELECT person_id, name FROM person_interests")?;
        let rows: Vec<(i64, String)> = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let tx = self.tx()?;
        let mut people = Vec::new();
        for (p, name) in rows {
            if fold_name(&name) == fk {
                tx.execute(
                    "DELETE FROM person_interests WHERE person_id = ?1 AND name = ?2",
                    params![p, name],
                )?;
                tx.execute(
                    "INSERT OR IGNORE INTO person_interests (person_id, name) VALUES (?1, ?2)",
                    params![p, target],
                )?;
                people.push(p);
            }
        }
        fts::reindex_many(&tx, &people)?;
        tx.commit()?;
        Ok(target)
    }

    /// Birthdays, family birthdays and other key dates between `from` and
    /// `to` (inclusive, `YYYY-MM-DD`), in date order.
    pub fn upcoming_dates(&self, from: &str, to: &str) -> Result<Vec<CalendarEvent>> {
        check_date(from).map_err(|_| Error::Invalid(format!("bad date {from:?}")))?;
        check_date(to).map_err(|_| Error::Invalid(format!("bad date {to:?}")))?;
        let (y0, y1) = (year_of(from), year_of(to).min(year_of(from) + 5));
        let in_range = |d: &str| d >= from && d <= to;
        let mut out = Vec::new();
        // Each yearly date, on every year in range.
        let push_yearly = |out: &mut Vec<CalendarEvent>,
                           person: &PersonRef,
                           md: &str,
                           born: Option<i64>,
                           title: String,
                           kind: &str,
                           birthday: bool| {
            for y in y0..=y1 {
                let d = on_year(y, md);
                if in_range(&d) {
                    let detail = born.filter(|b| y > *b).map(|b| {
                        let n = y - b;
                        if birthday {
                            format!("turns {n}")
                        } else if n == 1 {
                            "1 year".into()
                        } else {
                            format!("{n} years")
                        }
                    });
                    out.push(CalendarEvent {
                        date: d,
                        person: person.clone(),
                        title: title.clone(),
                        detail,
                        kind: kind.into(),
                    });
                }
            }
        };
        let c = self.conn();
        let mut st = c.prepare("SELECT p.id, p.name, k.label, k.date, k.yearly FROM key_dates k JOIN people p ON p.id = k.person_id")?;
        let rows: Vec<(i64, String, String, String, bool)> = st
            .query_map([], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        for (id, name, label, date, yearly) in rows {
            let person = PersonRef { id, name };
            let birthday =
                fold_name(&label).contains("birthday") || fold_name(&label).contains("aniversario");
            let kind = if birthday { "birthday" } else { "date" };
            if yearly {
                let (md, born) = if date.len() == 5 {
                    (date.clone(), None)
                } else {
                    (date[5..].to_string(), Some(year_of(&date)))
                };
                push_yearly(&mut out, &person, &md, born, label, kind, birthday);
            } else if in_range(&date) {
                out.push(CalendarEvent {
                    date,
                    person,
                    title: label,
                    detail: None,
                    kind: kind.into(),
                });
            }
        }
        let mut st = c.prepare(
            "SELECT p.id, p.name, f.name, f.relation, f.birth_year, f.birthday FROM family_members f JOIN people p ON p.id = f.person_id WHERE f.birthday IS NOT NULL",
        )?;
        let rows: Vec<(i64, String, String, String, Option<i64>, String)> = st
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })?
            .collect::<rusqlite::Result<_>>()?;
        for (id, name, who, relation, born, md) in rows {
            let title = if relation.is_empty() {
                format!("{who}'s birthday")
            } else {
                format!("{who}'s birthday ({relation})")
            };
            push_yearly(
                &mut out,
                &PersonRef { id, name },
                &md,
                born,
                title,
                "family",
                true,
            );
        }
        out.sort_by(|a, b| {
            a.date
                .cmp(&b.date)
                .then_with(|| fold_name(&a.person.name).cmp(&fold_name(&b.person.name)))
        });
        Ok(out)
    }
}
