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
        .to_str()
        .ok_or("Invalid root path")?
        .to_string();

    // Use ignore crate to respect .gitignore
    let walker = WalkBuilder::new(root_path)
        .hidden(false)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .build();

    // Collect all entries first
    let mut entries: Vec<(String, bool, u64)> = Vec::new();

    for entry in walker.flatten() {
        let path = entry.path();
        if path == root_path {
            continue;
        }

        let path_str = path.to_str().unwrap_or("").to_string();
        let is_dir = path.is_dir();
        let size = if is_dir {
            0
        } else {
            std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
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

    // Sort entries by path to ensure parents are processed before children
    let mut sorted_entries = entries;
    sorted_entries.sort_by(|a, b| a.0.cmp(&b.0));

    // Create nodes for all entries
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
    }

    // Build parent-child relationships
    for (path_str, _, _) in &sorted_entries {
        let path = Path::new(path_str);
        if let Some(parent_path) = path.parent() {
            let parent_str = parent_path.to_str().unwrap_or("").to_string();
            if let Some(node) = nodes.remove(path_str) {
                if let Some(parent) = nodes.get_mut(&parent_str) {
                    parent.children.push(node);
                } else {
                    // Parent doesn't exist, put node back
                    nodes.insert(path_str.clone(), node);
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn test_detect_language() {
        assert_eq!(detect_language("rs"), Some("rust".to_string()));
        assert_eq!(detect_language("ts"), Some("typescript".to_string()));
        assert_eq!(detect_language("unknown"), None);
    }
}
