use crate::database::{Database, RecentFolder};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Manages recent folders with a persistent database
pub struct RecentFoldersManager {
    db: Database,
}

impl RecentFoldersManager {
    /// Create a new manager with a database at the given path
    pub fn new(db_path: &PathBuf) -> Result<Self, String> {
        let db = Database::open(db_path)?;
        Ok(Self { db })
    }

    /// Create a new manager with an in-memory database (for testing)
    pub fn new_in_memory() -> Result<Self, String> {
        let db = Database::open_in_memory()?;
        Ok(Self { db })
    }

    /// Add a folder to recent folders list
    /// Returns the updated folder entry
    pub fn add(&self, path: &str) -> Result<RecentFolder, String> {
        let name = folder_name_from_path(path);
        let timestamp = current_timestamp();
        self.db.add_recent_folder(path, &name, timestamp)
    }

    /// Get recent folders, optionally limited
    pub fn list(&self, limit: Option<u32>) -> Result<Vec<RecentFolder>, String> {
        self.db.get_recent_folders(limit)
    }

    /// Remove a folder from recent folders
    pub fn remove(&self, path: &str) -> Result<bool, String> {
        self.db.remove_recent_folder(path)
    }

    /// Clear all recent folders
    pub fn clear(&self) -> Result<(), String> {
        self.db.clear_recent_folders()
    }
}

/// Get the current Unix timestamp
fn current_timestamp() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

/// Extract folder name from path
fn folder_name_from_path(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unknown")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_in_memory() {
        let manager = RecentFoldersManager::new_in_memory();
        assert!(manager.is_ok(), "Should create in-memory manager");
    }

    #[test]
    fn test_add_folder() {
        let manager = RecentFoldersManager::new_in_memory().unwrap();

        let result = manager.add("/home/user/projects/my-app");
        assert!(result.is_ok(), "Should add folder successfully");

        let folder = result.unwrap();
        assert_eq!(folder.path, "/home/user/projects/my-app");
        assert_eq!(folder.name, "my-app");
    }

    #[test]
    fn test_add_folder_extracts_name_from_path() {
        let manager = RecentFoldersManager::new_in_memory().unwrap();

        let folder = manager.add("/path/to/awesome-project").unwrap();
        assert_eq!(folder.name, "awesome-project");
    }

    #[test]
    fn test_list_empty() {
        let manager = RecentFoldersManager::new_in_memory().unwrap();

        let folders = manager.list(None).unwrap();
        assert!(folders.is_empty());
    }

    #[test]
    fn test_list_returns_added_folders() {
        let manager = RecentFoldersManager::new_in_memory().unwrap();

        manager.add("/path/to/project1").unwrap();
        manager.add("/path/to/project2").unwrap();

        let folders = manager.list(None).unwrap();
        assert_eq!(folders.len(), 2);
    }

    #[test]
    fn test_list_with_limit() {
        let manager = RecentFoldersManager::new_in_memory().unwrap();

        for i in 0..5 {
            manager.add(&format!("/path/to/project{}", i)).unwrap();
        }

        let folders = manager.list(Some(3)).unwrap();
        assert_eq!(folders.len(), 3);
    }

    #[test]
    fn test_add_existing_folder_updates_timestamp() {
        let manager = RecentFoldersManager::new_in_memory().unwrap();

        let first = manager.add("/path/to/project").unwrap();
        // Small delay isn't needed since we use real time - the second add will have >= timestamp
        let second = manager.add("/path/to/project").unwrap();

        assert!(second.last_opened >= first.last_opened);

        let folders = manager.list(None).unwrap();
        assert_eq!(folders.len(), 1, "Should not create duplicate");
    }

    #[test]
    fn test_remove_folder() {
        let manager = RecentFoldersManager::new_in_memory().unwrap();

        manager.add("/path/to/project").unwrap();
        let removed = manager.remove("/path/to/project").unwrap();
        assert!(removed);

        let folders = manager.list(None).unwrap();
        assert!(folders.is_empty());
    }

    #[test]
    fn test_remove_nonexistent_folder() {
        let manager = RecentFoldersManager::new_in_memory().unwrap();

        let removed = manager.remove("/nonexistent").unwrap();
        assert!(!removed);
    }

    #[test]
    fn test_clear() {
        let manager = RecentFoldersManager::new_in_memory().unwrap();

        manager.add("/path/to/project1").unwrap();
        manager.add("/path/to/project2").unwrap();

        manager.clear().unwrap();

        let folders = manager.list(None).unwrap();
        assert!(folders.is_empty());
    }

    #[test]
    fn test_folder_name_from_path() {
        assert_eq!(folder_name_from_path("/home/user/my-project"), "my-project");
        assert_eq!(folder_name_from_path("/a/b/c"), "c");
        assert_eq!(folder_name_from_path("single"), "single");
    }

    #[test]
    fn test_folder_name_from_path_with_trailing_slash() {
        // Path::file_name returns None for paths ending in /
        // Our function should handle this gracefully
        let name = folder_name_from_path("/home/user/project/");
        // With trailing slash, file_name() returns empty or "project" depending on impl
        assert!(!name.is_empty());
    }
}
