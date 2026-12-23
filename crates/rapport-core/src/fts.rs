use rusqlite::Connection;

use crate::Result;

/// Rebuilds the full-text row for one person (or removes it if they are gone).
pub(crate) fn reindex_person(conn: &Connection, id: i64) -> Result<()> {
    conn.execute("DELETE FROM people_fts WHERE rowid = ?1", [id])?;
    conn.execute(
        "INSERT INTO people_fts (rowid, name, title, notes, orgs, projects, topics, extra)
         SELECT p.id, p.name, coalesce(p.title, ''), p.notes,
           coalesce((SELECT group_concat(o.name || ' ' || o.alias || ' ' || coalesce(m.role, ''), ' ')
                       FROM memberships m JOIN org_units o ON o.id = m.org_unit_id
                      WHERE m.person_id = p.id), ''),
           coalesce((SELECT group_concat(pr.name || ' ' || coalesce(pm.role, ''), ' ')
                       FROM project_members pm JOIN projects pr ON pr.id = pm.project_id
                      WHERE pm.person_id = p.id), ''),
           coalesce((SELECT group_concat(t.name || ' ' || pt.note, ' ')
                       FROM person_topics pt JOIN topics t ON t.id = pt.topic_id
                      WHERE pt.person_id = p.id), ''),
           coalesce(p.email, '') || ' ' || coalesce(p.location, '') || ' ' ||
           coalesce((SELECT group_concat(f.name || ' ' || f.relation || ' ' || f.notes, ' ')
                       FROM family_members f WHERE f.person_id = p.id), '') || ' ' ||
           coalesce((SELECT group_concat(k.label, ' ') FROM key_dates k WHERE k.person_id = p.id), '') || ' ' ||
           coalesce((SELECT group_concat(i.name, ' ') FROM person_interests i WHERE i.person_id = p.id), '') || ' ' ||
           coalesce((SELECT group_concat(i.kind || ' ' || i.summary, ' ')
                       FROM interactions i WHERE i.person_id = p.id), '')
         FROM people p WHERE p.id = ?1",
        [id],
    )?;
    Ok(())
}

pub(crate) fn reindex_many(conn: &Connection, ids: &[i64]) -> Result<()> {
    for &id in ids {
        reindex_person(conn, id)?;
    }
    Ok(())
}

/// Ids returned by a single-parameter query, e.g. the members of a team.
pub(crate) fn ids(conn: &Connection, sql: &str, param: i64) -> Result<Vec<i64>> {
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map([param], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Ids returned by a single-text-parameter query.
pub(crate) fn ids_by_text(conn: &Connection, sql: &str, param: &str) -> Result<Vec<i64>> {
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map([param], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}
