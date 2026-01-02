mod fs_walker;
mod parser;
mod tree;

use std::path::Path;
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![scan_repository, get_tree_stats])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
