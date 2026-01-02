use crate::tree::{NodeKind, NodeMetadata, TreeNode};
use ignore::WalkBuilder;
use std::collections::HashMap;
use std::path::Path;

/// Walk a directory tree and build a TreeNode structure
pub fn walk_directory(root_path: &Path) -> Result<TreeNode, String> {
    let root_name = root_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("root")
        .to_string();

    let root_path_str = root_path
        .canonicalize()
        .map_err(|e| format!("Failed to canonicalize path: {}", e))?
        .to_str()
        .ok_or("Invalid root path")?
        .to_string();

    // Use ignore crate to respect .gitignore
    let walker = WalkBuilder::new(root_path)
        .hidden(false)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .filter_entry(|entry| {
            // Skip .git directories
            entry.file_name() != ".git"
        })
        .build();

    // Collect all entries first
    let mut entries: Vec<(String, bool, u64)> = Vec::new();

    for entry in walker.flatten() {
        let path = entry.path();

        // Canonicalize to ensure consistent path comparison
        let canonical = match path.canonicalize() {
            Ok(p) => p,
            Err(_) => continue,
        };

        if canonical.to_str() == Some(&root_path_str) {
            continue;
        }

        let path_str = canonical.to_str().unwrap_or("").to_string();
        let is_dir = canonical.is_dir();
        let size = if is_dir {
            0
        } else {
            std::fs::metadata(&canonical).map(|m| m.len()).unwrap_or(0)
        };

        entries.push((path_str, is_dir, size));
    }

    // Build tree structure
    let mut nodes: HashMap<String, TreeNode> = HashMap::new();

    // Create root node
    let root_node = TreeNode::new(
        root_path_str.clone(),
        root_name,
        NodeKind::Repository,
    )
    .with_metadata(NodeMetadata {
        path: Some(root_path_str.clone()),
        ..Default::default()
    });
    nodes.insert(root_path_str.clone(), root_node);

    // Sort entries by path length then alphabetically to ensure parents are processed before children
    let mut sorted_entries = entries;
    sorted_entries.sort_by(|a, b| {
        let depth_a = a.0.matches('/').count();
        let depth_b = b.0.matches('/').count();
        depth_a.cmp(&depth_b).then_with(|| a.0.cmp(&b.0))
    });

    // Create nodes for all entries, ensuring intermediate directories exist
    for (path_str, is_dir, size) in &sorted_entries {
        let path = Path::new(path_str);
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();

        let extension = if *is_dir {
            None
        } else {
            path.extension().and_then(|e| e.to_str()).map(String::from)
        };

        let kind = if *is_dir {
            NodeKind::Directory
        } else {
            NodeKind::File
        };

        let language = extension.as_ref().and_then(|ext| detect_language(ext));

        let node = TreeNode::new(path_str.clone(), name, kind)
            .with_size(*size)
            .with_metadata(NodeMetadata {
                path: Some(path_str.clone()),
                extension,
                language,
                ..Default::default()
            });

        nodes.insert(path_str.clone(), node);

        // Ensure all ancestor directories exist
        let mut ancestor = path.parent();
        while let Some(ancestor_path) = ancestor {
            let ancestor_str = ancestor_path.to_str().unwrap_or("").to_string();

            // Stop if we've reached the root or beyond
            if ancestor_str == root_path_str || ancestor_str.is_empty() || !ancestor_str.starts_with(&root_path_str) {
                break;
            }

            // Create directory node if it doesn't exist
            if !nodes.contains_key(&ancestor_str) {
                let dir_name = ancestor_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_string();

                let dir_node = TreeNode::new(ancestor_str.clone(), dir_name, NodeKind::Directory)
                    .with_metadata(NodeMetadata {
                        path: Some(ancestor_str.clone()),
                        ..Default::default()
                    });

                nodes.insert(ancestor_str, dir_node);
            }

            ancestor = ancestor_path.parent();
        }
    }

    // Build parent-child relationships
    // We need to iterate in reverse depth order so children are attached before their parents are moved
    let mut paths: Vec<String> = nodes.keys().cloned().collect();
    paths.sort_by(|a, b| {
        let depth_a = a.matches('/').count();
        let depth_b = b.matches('/').count();
        depth_b.cmp(&depth_a) // Deepest first
    });

    for path_str in paths {
        if path_str == root_path_str {
            continue;
        }

        let path = Path::new(&path_str);
        if let Some(parent_path) = path.parent() {
            let parent_str = parent_path.to_str().unwrap_or("").to_string();

            if let Some(node) = nodes.remove(&path_str) {
                if let Some(parent) = nodes.get_mut(&parent_str) {
                    parent.children.push(node);
                } else {
                    // This shouldn't happen now that we create intermediate directories
                    nodes.insert(path_str, node);
                }
            }
        }
    }

    // Sort children by name
    fn sort_children(node: &mut TreeNode) {
        node.children.sort_by(|a, b| {
            // Directories first, then files
            match (&a.kind, &b.kind) {
                (NodeKind::Directory, NodeKind::File) => std::cmp::Ordering::Less,
                (NodeKind::File, NodeKind::Directory) => std::cmp::Ordering::Greater,
                _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            }
        });
        for child in &mut node.children {
            sort_children(child);
        }
    }

    let mut root = nodes
        .remove(&root_path_str)
        .ok_or("Failed to build tree")?;
    sort_children(&mut root);

    Ok(root)
}

fn detect_language(extension: &str) -> Option<String> {
    match extension.to_lowercase().as_str() {
        "rs" => Some("rust".to_string()),
        "js" | "mjs" | "cjs" => Some("javascript".to_string()),
        "ts" | "mts" | "cts" => Some("typescript".to_string()),
        "tsx" => Some("tsx".to_string()),
        "jsx" => Some("jsx".to_string()),
        "py" | "pyw" => Some("python".to_string()),
        "go" => Some("go".to_string()),
        "c" | "h" => Some("c".to_string()),
        "cpp" | "cc" | "cxx" | "hpp" | "hh" | "hxx" => Some("cpp".to_string()),
        "java" => Some("java".to_string()),
        "rb" => Some("ruby".to_string()),
        "php" => Some("php".to_string()),
        "swift" => Some("swift".to_string()),
        "kt" | "kts" => Some("kotlin".to_string()),
        "cs" => Some("csharp".to_string()),
        "fs" | "fsx" => Some("fsharp".to_string()),
        "scala" => Some("scala".to_string()),
        "hs" => Some("haskell".to_string()),
        "ml" | "mli" => Some("ocaml".to_string()),
        "ex" | "exs" => Some("elixir".to_string()),
        "erl" | "hrl" => Some("erlang".to_string()),
        "clj" | "cljs" | "cljc" => Some("clojure".to_string()),
        "lua" => Some("lua".to_string()),
        "r" => Some("r".to_string()),
        "jl" => Some("julia".to_string()),
        "zig" => Some("zig".to_string()),
        "nim" => Some("nim".to_string()),
        "v" => Some("v".to_string()),
        "svelte" => Some("svelte".to_string()),
        "vue" => Some("vue".to_string()),
        "html" | "htm" => Some("html".to_string()),
        "css" => Some("css".to_string()),
        "scss" | "sass" => Some("scss".to_string()),
        "json" => Some("json".to_string()),
        "yaml" | "yml" => Some("yaml".to_string()),
        "toml" => Some("toml".to_string()),
        "xml" => Some("xml".to_string()),
        "md" | "markdown" => Some("markdown".to_string()),
        "sh" | "bash" | "zsh" => Some("shell".to_string()),
        "nix" => Some("nix".to_string()),
        _ => None,
    }
}

/// Build a tree from a list of entries (path, is_dir, size).
/// Separated from walk_directory to allow testing without filesystem access.
pub fn build_tree_from_entries(
    root_path_str: String,
    root_name: String,
    entries: Vec<(String, bool, u64)>,
) -> Result<TreeNode, String> {
    let mut nodes: HashMap<String, TreeNode> = HashMap::new();

    // Create root node
    let root_node = TreeNode::new(root_path_str.clone(), root_name, NodeKind::Repository)
        .with_metadata(NodeMetadata {
            path: Some(root_path_str.clone()),
            ..Default::default()
        });
    nodes.insert(root_path_str.clone(), root_node);

    // Sort entries by path length then alphabetically
    let mut sorted_entries = entries;
    sorted_entries.sort_by(|a, b| {
        let depth_a = a.0.matches('/').count();
        let depth_b = b.0.matches('/').count();
        depth_a.cmp(&depth_b).then_with(|| a.0.cmp(&b.0))
    });

    // Create nodes for all entries, ensuring intermediate directories exist
    for (path_str, is_dir, size) in &sorted_entries {
        let path = Path::new(path_str);
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();

        let extension = if *is_dir {
            None
        } else {
            path.extension().and_then(|e| e.to_str()).map(String::from)
        };

        let kind = if *is_dir {
            NodeKind::Directory
        } else {
            NodeKind::File
        };

        let language = extension.as_ref().and_then(|ext| detect_language(ext));

        let node = TreeNode::new(path_str.clone(), name, kind)
            .with_size(*size)
            .with_metadata(NodeMetadata {
                path: Some(path_str.clone()),
                extension,
                language,
                ..Default::default()
            });

        nodes.insert(path_str.clone(), node);

        // Ensure all ancestor directories exist
        let mut ancestor = path.parent();
        while let Some(ancestor_path) = ancestor {
            let ancestor_str = ancestor_path.to_str().unwrap_or("").to_string();

            if ancestor_str == root_path_str
                || ancestor_str.is_empty()
                || !ancestor_str.starts_with(&root_path_str)
            {
                break;
            }

            if !nodes.contains_key(&ancestor_str) {
                let dir_name = ancestor_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_string();

                let dir_node = TreeNode::new(ancestor_str.clone(), dir_name, NodeKind::Directory)
                    .with_metadata(NodeMetadata {
                        path: Some(ancestor_str.clone()),
                        ..Default::default()
                    });

                nodes.insert(ancestor_str, dir_node);
            }

            ancestor = ancestor_path.parent();
        }
    }

    // Build parent-child relationships (deepest first)
    let mut paths: Vec<String> = nodes.keys().cloned().collect();
    paths.sort_by(|a, b| {
        let depth_a = a.matches('/').count();
        let depth_b = b.matches('/').count();
        depth_b.cmp(&depth_a)
    });

    for path_str in paths {
        if path_str == root_path_str {
            continue;
        }

        let path = Path::new(&path_str);
        if let Some(parent_path) = path.parent() {
            let parent_str = parent_path.to_str().unwrap_or("").to_string();

            if let Some(node) = nodes.remove(&path_str) {
                if let Some(parent) = nodes.get_mut(&parent_str) {
                    parent.children.push(node);
                } else {
                    nodes.insert(path_str, node);
                }
            }
        }
    }

    // Sort children
    fn sort_children(node: &mut TreeNode) {
        node.children.sort_by(|a, b| {
            match (&a.kind, &b.kind) {
                (NodeKind::Directory, NodeKind::File) => std::cmp::Ordering::Less,
                (NodeKind::File, NodeKind::Directory) => std::cmp::Ordering::Greater,
                _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            }
        });
        for child in &mut node.children {
            sort_children(child);
        }
    }

    let mut root = nodes
        .remove(&root_path_str)
        .ok_or("Failed to build tree")?;
    sort_children(&mut root);

    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_language() {
        assert_eq!(detect_language("rs"), Some("rust".to_string()));
        assert_eq!(detect_language("ts"), Some("typescript".to_string()));
        assert_eq!(detect_language("unknown"), None);
    }

    #[test]
    fn test_intermediate_directories_created() {
        let entries = vec![
            ("/repo/a/b/c/file.rs".to_string(), false, 100),
        ];

        let tree = build_tree_from_entries(
            "/repo".to_string(),
            "repo".to_string(),
            entries,
        ).unwrap();

        fn collect_names(node: &TreeNode) -> Vec<String> {
            let mut names = vec![node.name.clone()];
            for child in &node.children {
                names.extend(collect_names(child));
            }
            names
        }

        let names = collect_names(&tree);

        assert!(names.contains(&"a".to_string()));
        assert!(names.contains(&"b".to_string()));
        assert!(names.contains(&"c".to_string()));
        assert!(names.contains(&"file.rs".to_string()));
        assert_eq!(tree.depth(), 4);
    }
}
