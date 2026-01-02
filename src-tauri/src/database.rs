use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Represents a recent folder entry
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RecentFolder {
    pub id: i64,
    pub path: String,
    pub name: String,
    pub last_opened: i64, // Unix timestamp
}

/// Database for storing application state
pub struct Database {
    conn: Connection,
}

impl Database {
    /// Open or create a database at the given path
    pub fn open(path: &PathBuf) -> Result<Self, String> {
        let conn = Connection::open(path).map_err(|e| e.to_string())?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    /// Open an in-memory database (useful for testing)
    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|e| e.to_string())?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    /// Initialize the database schema
    fn init_schema(&self) -> Result<(), String> {
        self.conn
            .execute(
                "CREATE TABLE IF NOT EXISTS recent_folders (
                    id INTEGER PRIMARY KEY AUTOINCREMENT,
                    path TEXT NOT NULL UNIQUE,
                    name TEXT NOT NULL,
                    last_opened INTEGER NOT NULL
                )",
                [],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Add or update a recent folder entry
    /// If the path already exists, updates the last_opened timestamp
    pub fn add_recent_folder(
        &self,
        path: &str,
        name: &str,
        timestamp: i64,
    ) -> Result<RecentFolder, String> {
        self.conn
            .execute(
                "INSERT INTO recent_folders (path, name, last_opened)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(path) DO UPDATE SET
                     name = excluded.name,
                     last_opened = excluded.last_opened",
                params![path, name, timestamp],
            )
            .map_err(|e| e.to_string())?;

        // Fetch the record (handles both insert and update cases)
        let folder = self
            .conn
            .query_row(
                "SELECT id, path, name, last_opened FROM recent_folders WHERE path = ?1",
                params![path],
                |row| {
                    Ok(RecentFolder {
                        id: row.get(0)?,
                        path: row.get(1)?,
                        name: row.get(2)?,
                        last_opened: row.get(3)?,
                    })
                },
            )
            .map_err(|e| e.to_string())?;

        Ok(folder)
    }

    /// Get all recent folders, ordered by last_opened (most recent first)
    pub fn get_recent_folders(&self, limit: Option<u32>) -> Result<Vec<RecentFolder>, String> {
        let query = match limit {
            Some(n) => format!(
                "SELECT id, path, name, last_opened FROM recent_folders ORDER BY last_opened DESC LIMIT {}",
                n
            ),
            None => "SELECT id, path, name, last_opened FROM recent_folders ORDER BY last_opened DESC".to_string(),
        };

        let mut stmt = self.conn.prepare(&query).map_err(|e| e.to_string())?;
        let folders = stmt
            .query_map([], |row| {
                Ok(RecentFolder {
                    id: row.get(0)?,
                    path: row.get(1)?,
                    name: row.get(2)?,
                    last_opened: row.get(3)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;

        Ok(folders)
    }

    /// Remove a recent folder by path
    pub fn remove_recent_folder(&self, path: &str) -> Result<bool, String> {
        let rows_affected = self
            .conn
            .execute("DELETE FROM recent_folders WHERE path = ?1", params![path])
            .map_err(|e| e.to_string())?;

        Ok(rows_affected > 0)
    }

    /// Clear all recent folders
    pub fn clear_recent_folders(&self) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM recent_folders", [])
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_open_in_memory_database() {
        let db = Database::open_in_memory();
        assert!(db.is_ok(), "Should be able to open in-memory database");
    }

    #[test]
    fn test_add_recent_folder() {
        let db = Database::open_in_memory().unwrap();

        let result = db.add_recent_folder("/home/user/projects/my-app", "my-app", 1000);
        assert!(result.is_ok(), "Should add recent folder successfully");

        let folder = result.unwrap();
        assert_eq!(folder.path, "/home/user/projects/my-app");
        assert_eq!(folder.name, "my-app");
        assert!(folder.id > 0, "Should have a valid ID");
        assert_eq!(folder.last_opened, 1000);
    }

    #[test]
    fn test_get_recent_folders_empty() {
        let db = Database::open_in_memory().unwrap();

        let folders = db.get_recent_folders(None).unwrap();
        assert!(folders.is_empty(), "Should return empty list initially");
    }

    #[test]
    fn test_get_recent_folders_returns_added_folders() {
        let db = Database::open_in_memory().unwrap();

        db.add_recent_folder("/path/to/project1", "project1", 1000).unwrap();
        db.add_recent_folder("/path/to/project2", "project2", 2000).unwrap();

        let folders = db.get_recent_folders(None).unwrap();
        assert_eq!(folders.len(), 2, "Should return all added folders");
    }

    #[test]
    fn test_get_recent_folders_ordered_by_last_opened() {
        let db = Database::open_in_memory().unwrap();

        db.add_recent_folder("/path/to/old", "old", 1000).unwrap();
        db.add_recent_folder("/path/to/new", "new", 2000).unwrap();

        let folders = db.get_recent_folders(None).unwrap();
        assert_eq!(folders.len(), 2);
        assert_eq!(folders[0].name, "new", "Most recent should be first");
        assert_eq!(folders[1].name, "old", "Older should be second");
    }

    #[test]
    fn test_get_recent_folders_with_limit() {
        let db = Database::open_in_memory().unwrap();

        for i in 0..5 {
            db.add_recent_folder(
                &format!("/path/to/project{}", i),
                &format!("project{}", i),
                (i + 1) as i64 * 1000,
            ).unwrap();
        }

        let folders = db.get_recent_folders(Some(3)).unwrap();
        assert_eq!(folders.len(), 3, "Should respect the limit");
        // Most recent (highest timestamp) should be first
        assert_eq!(folders[0].name, "project4");
    }

    #[test]
    fn test_add_existing_folder_updates_timestamp() {
        let db = Database::open_in_memory().unwrap();

        db.add_recent_folder("/path/to/project", "project", 1000).unwrap();
        db.add_recent_folder("/path/to/project", "project", 2000).unwrap();

        let folders = db.get_recent_folders(None).unwrap();
        assert_eq!(folders.len(), 1, "Should not create duplicate entries");
        assert_eq!(folders[0].last_opened, 2000, "Timestamp should be updated");
    }

    #[test]
    fn test_remove_recent_folder() {
        let db = Database::open_in_memory().unwrap();

        db.add_recent_folder("/path/to/project", "project", 1000).unwrap();

        let removed = db.remove_recent_folder("/path/to/project").unwrap();
        assert!(removed, "Should return true when folder was removed");

        let folders = db.get_recent_folders(None).unwrap();
        assert!(folders.is_empty(), "Folder should be removed");
    }

    #[test]
    fn test_remove_nonexistent_folder() {
        let db = Database::open_in_memory().unwrap();

        let removed = db.remove_recent_folder("/path/to/nonexistent").unwrap();
        assert!(!removed, "Should return false when folder doesn't exist");
    }

    #[test]
    fn test_clear_recent_folders() {
        let db = Database::open_in_memory().unwrap();

        db.add_recent_folder("/path/to/project1", "project1", 1000).unwrap();
        db.add_recent_folder("/path/to/project2", "project2", 2000).unwrap();

        db.clear_recent_folders().unwrap();

        let folders = db.get_recent_folders(None).unwrap();
        assert!(folders.is_empty(), "All folders should be cleared");
    }

    #[test]
    fn test_open_file_database() {
        let temp_dir = std::env::temp_dir();
        let db_path = temp_dir.join("test_repo_macroscope.db");

        // Clean up any existing test database
        let _ = std::fs::remove_file(&db_path);

        let db = Database::open(&db_path);
        assert!(db.is_ok(), "Should open file-based database");

        let db = db.unwrap();
        db.add_recent_folder("/test/path", "path", 1000).unwrap();

        // Re-open and verify persistence
        drop(db);
        let db2 = Database::open(&db_path).unwrap();
        let folders = db2.get_recent_folders(None).unwrap();
        assert_eq!(folders.len(), 1, "Data should persist across reopens");

        // Cleanup
        let _ = std::fs::remove_file(&db_path);
    }
}
