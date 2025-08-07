use anyhow::{Context, Result};
use chrono::{DateTime, Local, NaiveDate, Utc};
use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Worklog {
    pub id: String,
    pub issue_key: String,
    pub author: String,
    pub started: DateTime<Utc>,
    pub time_spent_seconds: i64,
    pub comment: Option<String>,
    pub updated: DateTime<Utc>,
}

impl Worklog {
    fn from_row(row: &Row) -> rusqlite::Result<Self> {
        Ok(Worklog {
            id: row.get(0)?,
            issue_key: row.get(1)?,
            author: row.get(2)?,
            started: DateTime::parse_from_rfc3339(&row.get::<_, String>(3)?)
                .map_err(|e| rusqlite::Error::FromSqlConversionFailure(3, rusqlite::types::Type::Text, Box::new(e)))?
                .with_timezone(&Utc),
            time_spent_seconds: row.get(4)?,
            comment: row.get(5)?,
            updated: DateTime::parse_from_rfc3339(&row.get::<_, String>(6)?)
                .map_err(|e| rusqlite::Error::FromSqlConversionFailure(6, rusqlite::types::Type::Text, Box::new(e)))?
                .with_timezone(&Utc),
        })
    }
}

pub struct Database {
    conn: Connection,
}

impl Database {
    pub async fn new() -> Result<Self> {
        let db_path = Self::database_file_path()?;
        
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)
                .context("Failed to create database directory")?;
        }
        
        let conn = Connection::open(&db_path)
            .context("Failed to open database")?;
        
        let mut db = Database { conn };
        db.create_tables().await?;
        
        Ok(db)
    }
    
    async fn create_tables(&mut self) -> Result<()> {
        self.conn.execute(
            r#"
            CREATE TABLE IF NOT EXISTS worklogs (
                id TEXT PRIMARY KEY,
                issue_key TEXT NOT NULL,
                author TEXT NOT NULL,
                started TEXT NOT NULL,
                time_spent_seconds INTEGER NOT NULL,
                comment TEXT,
                updated TEXT NOT NULL,
                UNIQUE(id)
            )
            "#,
            [],
        ).context("Failed to create worklogs table")?;
        
        Ok(())
    }
    
    pub async fn insert_or_update_worklog(&mut self, worklog: &Worklog) -> Result<()> {
        self.conn.execute(
            r#"
            INSERT OR REPLACE INTO worklogs 
            (id, issue_key, author, started, time_spent_seconds, comment, updated)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            "#,
            params![
                worklog.id,
                worklog.issue_key,
                worklog.author,
                worklog.started.to_rfc3339(),
                worklog.time_spent_seconds,
                worklog.comment,
                worklog.updated.to_rfc3339(),
            ],
        ).context("Failed to insert worklog")?;
        
        Ok(())
    }
    
    pub async fn get_worklogs_for_date_range(
        &self, 
        author: &str,
        start_date: NaiveDate, 
        end_date: NaiveDate
    ) -> Result<Vec<Worklog>> {
        let start_datetime = start_date.and_hms_opt(0, 0, 0).unwrap()
            .and_local_timezone(Local).single().unwrap()
            .with_timezone(&Utc);
        let end_datetime = end_date.and_hms_opt(23, 59, 59).unwrap()
            .and_local_timezone(Local).single().unwrap()
            .with_timezone(&Utc);
        
        let mut stmt = self.conn.prepare(
            "SELECT id, issue_key, author, started, time_spent_seconds, comment, updated 
             FROM worklogs 
             WHERE author = ?1 AND started >= ?2 AND started <= ?3
             ORDER BY started"
        )?;
        
        let worklog_iter = stmt.query_map(
            params![
                author,
                start_datetime.to_rfc3339(),
                end_datetime.to_rfc3339(),
            ],
            Worklog::from_row,
        )?;
        
        let mut worklogs = Vec::new();
        for worklog in worklog_iter {
            worklogs.push(worklog?);
        }
        
        Ok(worklogs)
    }
    
    pub async fn get_total_seconds_for_date(&self, author: &str, date: NaiveDate) -> Result<i64> {
        let start_datetime = date.and_hms_opt(0, 0, 0).unwrap()
            .and_local_timezone(Local).single().unwrap()
            .with_timezone(&Utc);
        let end_datetime = date.and_hms_opt(23, 59, 59).unwrap()
            .and_local_timezone(Local).single().unwrap()
            .with_timezone(&Utc);
        
        let total: Option<i64> = self.conn.query_row(
            "SELECT SUM(time_spent_seconds) FROM worklogs 
             WHERE author = ?1 AND started >= ?2 AND started <= ?3",
            params![
                author,
                start_datetime.to_rfc3339(),
                end_datetime.to_rfc3339(),
            ],
            |row| row.get(0),
        ).unwrap_or(None);
        
        Ok(total.unwrap_or(0))
    }
    
    fn database_file_path() -> Result<PathBuf> {
        let data_dir = dirs::data_dir()
            .context("Could not find data directory")?;
        Ok(data_dir.join("time-logger").join("worklogs.db"))
    }
}