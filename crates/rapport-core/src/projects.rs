use rusqlite::{params, OptionalExtension, Row};

use crate::error::required;
use crate::error::{check_period, opt_month};
use crate::{fts, Error, Member, PersonRef, Project, ProjectInput, ProjectRole, Result, Vault};

/// Columns: id, name, ongoing, description. `unit_ids` is filled in separately.
fn project_from_row(r: &Row<'_>) -> rusqlite::Result<Project> {
    Ok(Project {
        id: r.get(0)?,
        name: r.get(1)?,
        ongoing: r.get(2)?,
        description: r.get(3)?,
        unit_ids: Vec::new(),
    })
}

const MEMBERS_OF: &str = "SELECT person_id FROM project_members WHERE project_id = ?1";

impl Vault {
    pub fn create_project(&self, input: &ProjectInput) -> Result<Project> {
        let name = required("name", &input.name)?;
        let tx = self.tx()?;
        tx.execute(
            "INSERT INTO projects (name, kind, ongoing, description) VALUES (?1, 'project', ?2, ?3)",
            params![name, input.ongoing, input.description],
        )?;
        let id = tx.last_insert_rowid();
        if let Some(units) = &input.unit_ids {
            set_units(&tx, id, units)?;
        }
        tx.commit()?;
        self.get_project(id)
    }

    /// Replaces the units (teams) that work on a project.
    pub fn set_project_units(&self, project_id: i64, unit_ids: &[i64]) -> Result<Project> {
        self.get_project(project_id)?;
        let tx = self.tx()?;
        set_units(&tx, project_id, unit_ids)?;
        tx.commit()?;
        self.get_project(project_id)
    }

    /// Links one more unit to a project (no-op if already linked).
    pub fn add_project_unit(&self, project_id: i64, unit_id: i64) -> Result<()> {
        self.get_project(project_id)?;
        self.get_org_unit(unit_id)?;
        self.conn().execute(
            "INSERT OR IGNORE INTO project_units (project_id, org_unit_id) VALUES (?1, ?2)",
            [project_id, unit_id],
        )?;
        Ok(())
    }

    /// Projects a unit works on, by name.
    pub fn unit_projects(&self, unit_id: i64) -> Result<Vec<Project>> {
        let mut stmt = self.conn().prepare(
            "SELECT pr.id, pr.name, pr.ongoing, pr.description
               FROM project_units pu JOIN projects pr ON pr.id = pu.project_id
              WHERE pu.org_unit_id = ?1 ORDER BY pr.name COLLATE NOCASE, pr.id",
        )?;
        let rows = stmt.query_map([unit_id], project_from_row)?;
        let mut out: Vec<Project> = rows.collect::<rusqlite::Result<_>>()?;
        for p in &mut out {
            p.unit_ids = self.project_unit_ids(p.id)?;
        }
        Ok(out)
    }

    fn project_unit_ids(&self, project_id: i64) -> Result<Vec<i64>> {
        let mut stmt = self.conn().prepare_cached(
            "SELECT pu.org_unit_id FROM project_units pu JOIN org_units o ON o.id = pu.org_unit_id
              WHERE pu.project_id = ?1 ORDER BY o.name COLLATE NOCASE, o.id",
        )?;
        let rows = stmt.query_map([project_id], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn update_project(&self, id: i64, input: &ProjectInput) -> Result<Project> {
        let name = required("name", &input.name)?;
        let tx = self.tx()?;
        let n = tx.execute(
            "UPDATE projects SET name = ?2, ongoing = ?3, description = ?4 WHERE id = ?1",
            params![id, name, input.ongoing, input.description],
        )?;
        if n == 0 {
            return Err(Error::NotFound(format!("project {id}")));
        }
        if let Some(units) = &input.unit_ids {
            set_units(&tx, id, units)?;
        }
        fts::reindex_many(&tx, &fts::ids(&tx, MEMBERS_OF, id)?)?;
        tx.commit()?;
        self.get_project(id)
    }

    pub fn delete_project(&self, id: i64) -> Result<()> {
        let tx = self.tx()?;
        let members = fts::ids(&tx, MEMBERS_OF, id)?;
        if tx.execute("DELETE FROM projects WHERE id = ?1", [id])? == 0 {
            return Err(Error::NotFound(format!("project {id}")));
        }
        fts::reindex_many(&tx, &members)?;
        tx.commit()?;
        Ok(())
    }

    pub fn get_project(&self, id: i64) -> Result<Project> {
        let mut p = self
            .conn()
            .query_row(
                "SELECT id, name, ongoing, description FROM projects WHERE id = ?1",
                [id],
                project_from_row,
            )
            .optional()?
            .ok_or_else(|| Error::NotFound(format!("project {id}")))?;
        p.unit_ids = self.project_unit_ids(id)?;
        Ok(p)
    }

    pub fn list_projects(&self) -> Result<Vec<Project>> {
        let mut stmt = self.conn().prepare(
            "SELECT id, name, ongoing, description FROM projects ORDER BY name COLLATE NOCASE, id",
        )?;
        let rows = stmt.query_map([], project_from_row)?;
        let mut out: Vec<Project> = rows.collect::<rusqlite::Result<_>>()?;
        for p in &mut out {
            p.unit_ids = self.project_unit_ids(p.id)?;
        }
        Ok(out)
    }

    /// Adds someone to a project, or updates their role.
    pub fn add_project_member(
        &self,
        project_id: i64,
        person_id: i64,
        role: Option<String>,
    ) -> Result<()> {
        self.get_project(project_id)?;
        self.get_person(person_id)?;
        let role = self.canonical_role(&role)?;
        let tx = self.tx()?;
        if let Some(prev) = crate::history::current_role(
            &tx,
            "SELECT role FROM project_members WHERE project_id = ?1 AND person_id = ?2 AND until IS NULL",
            project_id,
            person_id,
        )? {
            crate::history::note_role_change(&tx, person_id, None, Some(project_id), prev.as_deref(), role.as_deref())?;
        }
        tx.execute(
            "INSERT INTO project_members (project_id, person_id, role) VALUES (?1, ?2, ?3)
             ON CONFLICT (project_id, person_id) DO UPDATE SET role = excluded.role, until = NULL",
            params![project_id, person_id, role],
        )?;
        fts::reindex_person(&tx, person_id)?;
        tx.commit()?;
        Ok(())
    }

    /// Sets when someone joined and left a project. `until` set = past member.
    pub fn set_project_member_period(
        &self,
        project_id: i64,
        person_id: i64,
        since: Option<&str>,
        until: Option<&str>,
    ) -> Result<()> {
        let since = opt_month("joined", since)?;
        let until = opt_month("left", until)?;
        check_period(&since, &until)?;
        let n = self.conn().execute(
            "UPDATE project_members SET since = ?3, until = ?4 WHERE project_id = ?1 AND person_id = ?2",
            params![project_id, person_id, since, until],
        )?;
        if n == 0 {
            return Err(Error::NotFound(format!(
                "person {person_id} on project {project_id}"
            )));
        }
        Ok(())
    }

    /// Marks someone as no longer on a project, keeping it as history.
    pub fn end_project_membership(
        &self,
        project_id: i64,
        person_id: i64,
        until: &str,
    ) -> Result<()> {
        let since: Option<String> = self
            .conn()
            .query_row(
                "SELECT since FROM project_members WHERE project_id = ?1 AND person_id = ?2",
                [project_id, person_id],
                |r| r.get(0),
            )
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => {
                    Error::NotFound(format!("person {person_id} on project {project_id}"))
                }
                e => e.into(),
            })?;
        self.set_project_member_period(project_id, person_id, since.as_deref(), Some(until))
    }

    /// Deletes a project membership entirely. To record that someone left,
    /// use [`Vault::end_project_membership`].
    pub fn remove_project_member(&self, project_id: i64, person_id: i64) -> Result<()> {
        let tx = self.tx()?;
        tx.execute(
            "DELETE FROM project_members WHERE project_id = ?1 AND person_id = ?2",
            [project_id, person_id],
        )?;
        fts::reindex_person(&tx, person_id)?;
        tx.commit()?;
        Ok(())
    }

    pub fn project_members(&self, project_id: i64) -> Result<Vec<Member>> {
        let mut stmt = self.conn().prepare(
            "SELECT p.id, p.name, pm.role, pm.since, pm.until FROM project_members pm JOIN people p ON p.id = pm.person_id
              WHERE pm.project_id = ?1
              ORDER BY pm.until IS NOT NULL, pm.until DESC, p.name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([project_id], |r| {
            Ok(Member {
                person: PersonRef {
                    id: r.get(0)?,
                    name: r.get(1)?,
                },
                role: r.get(2)?,
                since: r.get(3)?,
                until: r.get(4)?,
                kind: Default::default(),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn person_projects(&self, person_id: i64) -> Result<Vec<ProjectRole>> {
        let mut stmt = self.conn().prepare(
            "SELECT pr.id, pr.name, pr.ongoing, pr.description, pm.role, pm.since, pm.until
               FROM project_members pm JOIN projects pr ON pr.id = pm.project_id
              WHERE pm.person_id = ?1
              ORDER BY pm.until IS NOT NULL, pm.until DESC, pr.name COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([person_id], |r| {
            Ok(ProjectRole {
                project: project_from_row(r)?,
                role: r.get(4)?,
                since: r.get(5)?,
                until: r.get(6)?,
            })
        })?;
        let mut out: Vec<ProjectRole> = rows.collect::<rusqlite::Result<_>>()?;
        for r in &mut out {
            r.project.unit_ids = self.project_unit_ids(r.project.id)?;
        }
        Ok(out)
    }
}

fn set_units(tx: &rusqlite::Connection, project_id: i64, unit_ids: &[i64]) -> Result<()> {
    tx.execute(
        "DELETE FROM project_units WHERE project_id = ?1",
        [project_id],
    )?;
    for &u in unit_ids {
        let exists: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM org_units WHERE id = ?1)",
            [u],
            |r| r.get(0),
        )?;
        if !exists {
            return Err(Error::NotFound(format!("unit {u}")));
        }
        tx.execute(
            "INSERT OR IGNORE INTO project_units (project_id, org_unit_id) VALUES (?1, ?2)",
            [project_id, u],
        )?;
    }
    Ok(())
}
