//! SQLite persistence for provider metadata, projects, sessions and chat history.
//! Secret material is deliberately excluded: only opaque credential references
//! from ProviderConfig are persisted.

use crate::provider::{ModelInfo, ProviderConfig};
use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{path::Path, sync::Mutex};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("database operation failed: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("stored data could not be decoded")]
    Decode(#[from] serde_json::Error),
    #[error("database mutex was poisoned")]
    Poisoned,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectRecord {
    pub id: String,
    pub name: String,
    pub root_path: String,
    pub created_at: DateTime<Utc>,
}

impl ProjectRecord {
    pub fn new(name: impl Into<String>, root_path: impl Into<String>) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.into(),
            root_path: root_path.into(),
            created_at: Utc::now(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionRecord {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl SessionRecord {
    pub fn new(project_id: impl Into<String>, title: impl Into<String>) -> Self {
        let now = Utc::now();
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            project_id: project_id.into(),
            title: title.into(),
            created_at: now,
            updated_at: now,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredChatMessage {
    pub id: String,
    pub session_id: String,
    pub role: String,
    pub content: String,
    pub created_at: DateTime<Utc>,
}

impl StoredChatMessage {
    pub fn new(session_id: impl Into<String>, role: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            session_id: session_id.into(),
            role: role.into(),
            content: content.into(),
            created_at: Utc::now(),
        }
    }
}

pub struct AppDatabase {
    connection: Mutex<Connection>,
}

impl AppDatabase {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let connection = Connection::open(path)?;
        Self::from_connection(connection)
    }

    pub fn open_in_memory() -> Result<Self, StorageError> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    fn from_connection(connection: Connection) -> Result<Self, StorageError> {
        connection.pragma_update(None, "foreign_keys", "ON")?;
        connection.busy_timeout(std::time::Duration::from_secs(5))?;
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS providers (
                id TEXT PRIMARY KEY NOT NULL,
                config_json TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS models (
                provider_id TEXT NOT NULL,
                model_id TEXT NOT NULL,
                model_json TEXT NOT NULL,
                PRIMARY KEY(provider_id, model_id),
                FOREIGN KEY(provider_id) REFERENCES providers(id) ON DELETE CASCADE
             );
             CREATE TABLE IF NOT EXISTS projects (
                id TEXT PRIMARY KEY NOT NULL,
                name TEXT NOT NULL,
                root_path TEXT NOT NULL,
                created_at TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS sessions (
                id TEXT PRIMARY KEY NOT NULL,
                project_id TEXT NOT NULL,
                title TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                FOREIGN KEY(project_id) REFERENCES projects(id) ON DELETE CASCADE
             );
             CREATE INDEX IF NOT EXISTS sessions_project_updated
                ON sessions(project_id, updated_at DESC);
             CREATE TABLE IF NOT EXISTS chat_messages (
                id TEXT PRIMARY KEY NOT NULL,
                session_id TEXT NOT NULL,
                role TEXT NOT NULL,
                content TEXT NOT NULL,
                created_at TEXT NOT NULL,
                FOREIGN KEY(session_id) REFERENCES sessions(id) ON DELETE CASCADE
             );
             CREATE INDEX IF NOT EXISTS messages_session_created
                ON chat_messages(session_id, created_at);"
        )?;
        Ok(Self { connection: Mutex::new(connection) })
    }

    pub fn save_provider(&self, provider: &ProviderConfig) -> Result<(), StorageError> {
        let json = serde_json::to_string(provider)?;
        self.connection.lock().map_err(|_| StorageError::Poisoned)?
            .execute("INSERT INTO providers(id, config_json) VALUES(?1, ?2)
                      ON CONFLICT(id) DO UPDATE SET config_json=excluded.config_json",
                params![provider.id, json])?;
        Ok(())
    }

    pub fn providers(&self) -> Result<Vec<ProviderConfig>, StorageError> {
        let connection = self.connection.lock().map_err(|_| StorageError::Poisoned)?;
        let mut statement = connection.prepare("SELECT config_json FROM providers ORDER BY id")?;
        let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
        rows.map(|row| Ok(serde_json::from_str(&row?)?)).collect()
    }

    pub fn delete_provider(&self, id: &str) -> Result<bool, StorageError> {
        let changed = self.connection.lock().map_err(|_| StorageError::Poisoned)?
            .execute("DELETE FROM providers WHERE id=?1", [id])?;
        Ok(changed > 0)
    }

    pub fn save_model(&self, model: &ModelInfo) -> Result<(), StorageError> {
        let json = serde_json::to_string(model)?;
        self.connection.lock().map_err(|_| StorageError::Poisoned)?
            .execute("INSERT INTO models(provider_id, model_id, model_json) VALUES(?1, ?2, ?3)
                      ON CONFLICT(provider_id, model_id) DO UPDATE SET model_json=excluded.model_json",
                params![model.provider_id, model.id, json])?;
        Ok(())
    }

    pub fn models(&self, provider_id: &str) -> Result<Vec<ModelInfo>, StorageError> {
        let connection = self.connection.lock().map_err(|_| StorageError::Poisoned)?;
        let mut statement = connection.prepare("SELECT model_json FROM models WHERE provider_id=?1 ORDER BY model_id")?;
        let rows = statement.query_map([provider_id], |row| row.get::<_, String>(0))?;
        rows.map(|row| Ok(serde_json::from_str(&row?)?)).collect()
    }

    pub fn save_project(&self, project: &ProjectRecord) -> Result<(), StorageError> {
        self.connection.lock().map_err(|_| StorageError::Poisoned)?
            .execute("INSERT INTO projects(id,name,root_path,created_at) VALUES(?1,?2,?3,?4)
                      ON CONFLICT(id) DO UPDATE SET name=excluded.name, root_path=excluded.root_path",
                params![project.id, project.name, project.root_path, project.created_at.to_rfc3339()])?;
        Ok(())
    }

    pub fn projects(&self) -> Result<Vec<ProjectRecord>, StorageError> {
        let connection = self.connection.lock().map_err(|_| StorageError::Poisoned)?;
        let mut statement = connection.prepare("SELECT id,name,root_path,created_at FROM projects ORDER BY name")?;
        let rows = statement.query_map([], |row| {
            let created: String = row.get(3)?;
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?, created))
        })?;
        rows.map(|row| {
            let (id, name, root_path, created) = row?;
            let created_at = DateTime::parse_from_rfc3339(&created)
                .map_err(|_| rusqlite::Error::InvalidQuery)?.with_timezone(&Utc);
            Ok(ProjectRecord { id, name, root_path, created_at })
        }).collect::<Result<Vec<_>, _>>().map_err(StorageError::Sql)
    }

    pub fn save_session(&self, session: &SessionRecord) -> Result<(), StorageError> {
        self.connection.lock().map_err(|_| StorageError::Poisoned)?
            .execute("INSERT INTO sessions(id,project_id,title,created_at,updated_at)
                      VALUES(?1,?2,?3,?4,?5)
                      ON CONFLICT(id) DO UPDATE SET title=excluded.title, updated_at=excluded.updated_at",
                params![session.id, session.project_id, session.title,
                    session.created_at.to_rfc3339(), session.updated_at.to_rfc3339()])?;
        Ok(())
    }

    pub fn sessions(&self, project_id: &str) -> Result<Vec<SessionRecord>, StorageError> {
        let connection = self.connection.lock().map_err(|_| StorageError::Poisoned)?;
        let mut statement = connection.prepare("SELECT id,project_id,title,created_at,updated_at
            FROM sessions WHERE project_id=?1 ORDER BY updated_at DESC")?;
        let rows = statement.query_map([project_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?,
                row.get::<_, String>(3)?, row.get::<_, String>(4)?))
        })?;
        rows.map(|row| {
            let (id, project_id, title, created, updated) = row?;
            let parse = |s: &str| DateTime::parse_from_rfc3339(s)
                .map(|d| d.with_timezone(&Utc)).map_err(|_| rusqlite::Error::InvalidQuery);
            Ok(SessionRecord { id, project_id, title, created_at: parse(&created)?, updated_at: parse(&updated)? })
        }).collect::<Result<Vec<_>, _>>().map_err(StorageError::Sql)
    }

    pub fn append_message(&self, message: &StoredChatMessage) -> Result<(), StorageError> {
        self.connection.lock().map_err(|_| StorageError::Poisoned)?
            .execute("INSERT INTO chat_messages(id,session_id,role,content,created_at)
                      VALUES(?1,?2,?3,?4,?5)",
                params![message.id, message.session_id, message.role, message.content, message.created_at.to_rfc3339()])?;
        Ok(())
    }

    pub fn messages(&self, session_id: &str) -> Result<Vec<StoredChatMessage>, StorageError> {
        let connection = self.connection.lock().map_err(|_| StorageError::Poisoned)?;
        let mut statement = connection.prepare("SELECT id,session_id,role,content,created_at
            FROM chat_messages WHERE session_id=?1 ORDER BY created_at")?;
        let rows = statement.query_map([session_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?,
                row.get::<_, String>(3)?, row.get::<_, String>(4)?))
        })?;
        rows.map(|row| {
            let (id, session_id, role, content, created) = row?;
            let created_at = DateTime::parse_from_rfc3339(&created)
                .map_err(|_| rusqlite::Error::InvalidQuery)?.with_timezone(&Utc);
            Ok(StoredChatMessage { id, session_id, role, content, created_at })
        }).collect::<Result<Vec<_>, _>>().map_err(StorageError::Sql)
    }

    pub fn session_exists(&self, id: &str) -> Result<bool, StorageError> {
        let connection = self.connection.lock().map_err(|_| StorageError::Poisoned)?;
        let exists = connection.query_row("SELECT 1 FROM sessions WHERE id=?1", [id], |_| Ok(()))
            .optional()?.is_some();
        Ok(exists)
    }

    pub fn project_exists(&self, id: &str) -> Result<bool, StorageError> {
        let connection = self.connection.lock().map_err(|_| StorageError::Poisoned)?;
        let exists = connection.query_row("SELECT 1 FROM projects WHERE id=?1", [id], |_| Ok(()))
            .optional()?.is_some();
        Ok(exists)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::{ProviderKind};

    #[test]
    fn persists_project_session_and_messages() {
        let db = AppDatabase::open_in_memory().unwrap();
        let project = ProjectRecord::new("demo", "C:/work/demo");
        db.save_project(&project).unwrap();
        let session = SessionRecord::new(&project.id, "First session");
        db.save_session(&session).unwrap();
        db.append_message(&StoredChatMessage::new(&session.id, "user", "Build a small app")).unwrap();

        assert!(db.project_exists(&project.id).unwrap());
        assert_eq!(db.projects().unwrap().len(), 1);
        assert_eq!(db.sessions(&project.id).unwrap().len(), 1);
        assert_eq!(db.messages(&session.id).unwrap()[0].content, "Build a small app");
    }

    #[test]
    fn provider_records_store_only_opaque_credential_reference() {
        let db = AppDatabase::open_in_memory().unwrap();
        let provider = ProviderConfig {
            id: "openai-main".into(), name: "OpenAI".into(), kind: ProviderKind::OpenAi,
            base_url: "https://api.openai.com/v1".into(),
            credential_ref: "credential://openai-main".into(), enabled: true,
        };
        db.save_provider(&provider).unwrap();
        let loaded = db.providers().unwrap();
        assert_eq!(loaded[0].credential_ref, "credential://openai-main");
        assert!(!serde_json::to_string(&loaded[0]).unwrap().contains("sk-"));
    }
}
