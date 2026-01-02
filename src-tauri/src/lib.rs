mod database;
mod fs_walker;
mod parser;
mod recent_folders;
mod tree;

use database::RecentFolder;
use recent_folders::RecentFoldersManager;
use std::path::Path;
use std::sync::Mutex;
use tauri::Manager;
use tree::TreeNode;

/// Scan a repository directory and return the tree structure
#[tauri::command]
fn scan_repository(path: String, include_ast: bool) -> Result<TreeNode, String> {
    let root_path = Path::new(&path);

    if !root_path.exists() {
        return Err(format!("Path does not exist: {}", path));
    }

    if !root_path.is_dir() {
        return Err(format!("Path is not a directory: {}", path));
    }

    let mut tree = fs_walker::walk_directory(root_path)?;

    if include_ast {
        expand_ast_recursive(&mut tree);
    }

    Ok(tree)
}

fn expand_ast_recursive(node: &mut TreeNode) {
    match node.kind {
        tree::NodeKind::File => {
            // Check if this is a parseable file
            if let Some(metadata) = &node.metadata {
                if metadata.language.is_some() {
                    parser::expand_file_with_ast(node);
                }
            }
        }
        _ => {
            for child in &mut node.children {
                expand_ast_recursive(child);
            }
        }
    }
}

/// Get tree statistics
#[tauri::command]
fn get_tree_stats(tree: TreeNode) -> TreeStats {
    TreeStats {
        total_nodes: count_nodes(&tree),
        leaf_count: tree.leaf_count(),
        depth: tree.depth(),
        total_size: tree.total_size(),
    }
}

fn count_nodes(node: &TreeNode) -> usize {
    1 + node.children.iter().map(count_nodes).sum::<usize>()
}

#[derive(serde::Serialize)]
struct TreeStats {
    total_nodes: usize,
    leaf_count: usize,
    depth: usize,
    total_size: u64,
}

/// State wrapper for the recent folders manager
struct RecentFoldersState(Mutex<RecentFoldersManager>);

/// Get recent folders
#[tauri::command]
fn get_recent_folders(
    state: tauri::State<RecentFoldersState>,
    limit: Option<u32>,
) -> Result<Vec<RecentFolder>, String> {
    let manager = state.0.lock().map_err(|e| e.to_string())?;
    manager.list(limit)
}

/// Add a folder to recent folders
#[tauri::command]
fn add_recent_folder(
    state: tauri::State<RecentFoldersState>,
    path: String,
) -> Result<RecentFolder, String> {
    let manager = state.0.lock().map_err(|e| e.to_string())?;
    manager.add(&path)
}

/// Remove a folder from recent folders
#[tauri::command]
fn remove_recent_folder(
    state: tauri::State<RecentFoldersState>,
    path: String,
) -> Result<bool, String> {
    let manager = state.0.lock().map_err(|e| e.to_string())?;
    manager.remove(&path)
}

/// Clear all recent folders
#[tauri::command]
fn clear_recent_folders(state: tauri::State<RecentFoldersState>) -> Result<(), String> {
    let manager = state.0.lock().map_err(|e| e.to_string())?;
    manager.clear()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Get the app data directory for storing the database
            let app_data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
            std::fs::create_dir_all(&app_data_dir).map_err(|e| e.to_string())?;
            let db_path = app_data_dir.join("recent_folders.db");

            let manager =
                RecentFoldersManager::new(&db_path).expect("Failed to initialize database");
            app.manage(RecentFoldersState(Mutex::new(manager)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            scan_repository,
            get_tree_stats,
            get_recent_folders,
            add_recent_folder,
            remove_recent_folder,
            clear_recent_folders
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
