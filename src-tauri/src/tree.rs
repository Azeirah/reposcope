use serde::{Deserialize, Serialize};

/// A node in the unified code tree (filesystem + AST combined)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TreeNode {
    /// Unique identifier for this node
    pub id: String,
    /// Display name (filename, function name, etc.)
    pub name: String,
    /// Type of node
    pub kind: NodeKind,
    /// Size metric (file size for files, line count for AST nodes)
    pub size: u64,
    /// Children nodes
    pub children: Vec<TreeNode>,
    /// Additional metadata
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<NodeMetadata>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    // Filesystem nodes
    Repository,
    Directory,
    File,
    // AST nodes
    Module,
    Class,
    Struct,
    Enum,
    Interface,
    Function,
    Method,
    Constant,
    Variable,
    Import,
    // Generic
    Other(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NodeMetadata {
    /// Full path for filesystem nodes
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Programming language
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Line number range for AST nodes (start, end)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_range: Option<(usize, usize)>,
    /// File extension
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extension: Option<String>,
}

impl TreeNode {
    pub fn new(id: String, name: String, kind: NodeKind) -> Self {
        Self {
            id,
            name,
            kind,
            size: 0,
            children: Vec::new(),
            metadata: None,
        }
    }

    pub fn with_size(mut self, size: u64) -> Self {
        self.size = size;
        self
    }

    pub fn with_metadata(mut self, metadata: NodeMetadata) -> Self {
        self.metadata = Some(metadata);
        self
    }

    pub fn with_children(mut self, children: Vec<TreeNode>) -> Self {
        self.children = children;
        self
    }

    /// Calculate total size including all descendants
    pub fn total_size(&self) -> u64 {
        if self.children.is_empty() {
            self.size
        } else {
            self.children.iter().map(|c| c.total_size()).sum()
        }
    }

    /// Count total number of leaf nodes
    pub fn leaf_count(&self) -> usize {
        if self.children.is_empty() {
            1
        } else {
            self.children.iter().map(|c| c.leaf_count()).sum()
        }
    }

    /// Get depth of the tree
    pub fn depth(&self) -> usize {
        if self.children.is_empty() {
            0
        } else {
            1 + self.children.iter().map(|c| c.depth()).max().unwrap_or(0)
        }
    }
}
