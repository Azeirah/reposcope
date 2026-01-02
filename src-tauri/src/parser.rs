use crate::tree::{NodeKind, NodeMetadata, TreeNode};
use std::path::Path;
use tree_sitter::{Language, Parser, Query, QueryCursor};

/// Supported languages for AST parsing
#[derive(Debug, Clone, Copy)]
pub enum SupportedLanguage {
    Rust,
    JavaScript,
    TypeScript,
    Python,
    Go,
    C,
    Cpp,
}

impl SupportedLanguage {
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.to_lowercase().as_str() {
            "rs" => Some(Self::Rust),
            "js" | "mjs" | "cjs" | "jsx" => Some(Self::JavaScript),
            "ts" | "mts" | "cts" | "tsx" => Some(Self::TypeScript),
            "py" | "pyw" => Some(Self::Python),
            "go" => Some(Self::Go),
            "c" | "h" => Some(Self::C),
            "cpp" | "cc" | "cxx" | "hpp" | "hh" | "hxx" => Some(Self::Cpp),
            _ => None,
        }
    }

    fn language(&self) -> Language {
        match self {
            Self::Rust => tree_sitter_rust::LANGUAGE.into(),
            Self::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
            Self::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Self::Python => tree_sitter_python::LANGUAGE.into(),
            Self::Go => tree_sitter_go::LANGUAGE.into(),
            Self::C => tree_sitter_c::LANGUAGE.into(),
            Self::Cpp => tree_sitter_cpp::LANGUAGE.into(),
        }
    }

    /// Query pattern to extract top-level declarations
    fn query_pattern(&self) -> &'static str {
        match self {
            Self::Rust => {
                r#"
                (function_item name: (identifier) @name) @function
                (struct_item name: (type_identifier) @name) @struct
                (enum_item name: (type_identifier) @name) @enum
                (impl_item type: (type_identifier) @name) @impl
                (trait_item name: (type_identifier) @name) @trait
                (mod_item name: (identifier) @name) @module
                (const_item name: (identifier) @name) @constant
                (static_item name: (identifier) @name) @constant
                (type_item name: (type_identifier) @name) @type_alias
                "#
            }
            Self::JavaScript | Self::TypeScript => {
                r#"
                (function_declaration name: (identifier) @name) @function
                (class_declaration name: (identifier) @name) @class
                (method_definition name: (property_identifier) @name) @method
                (lexical_declaration (variable_declarator name: (identifier) @name)) @variable
                (variable_declaration (variable_declarator name: (identifier) @name)) @variable
                (export_statement declaration: (function_declaration name: (identifier) @name)) @function
                (export_statement declaration: (class_declaration name: (identifier) @name)) @class
                "#
            }
            Self::Python => {
                r#"
                (function_definition name: (identifier) @name) @function
                (class_definition name: (identifier) @name) @class
                (decorated_definition definition: (function_definition name: (identifier) @name)) @function
                (decorated_definition definition: (class_definition name: (identifier) @name)) @class
                "#
            }
            Self::Go => {
                r#"
                (function_declaration name: (identifier) @name) @function
                (method_declaration name: (field_identifier) @name) @method
                (type_declaration (type_spec name: (type_identifier) @name)) @struct
                (const_declaration (const_spec name: (identifier) @name)) @constant
                (var_declaration (var_spec name: (identifier) @name)) @variable
                "#
            }
            Self::C | Self::Cpp => {
                r#"
                (function_definition declarator: (function_declarator declarator: (identifier) @name)) @function
                (struct_specifier name: (type_identifier) @name) @struct
                (enum_specifier name: (type_identifier) @name) @enum
                (class_specifier name: (type_identifier) @name) @class
                "#
            }
        }
    }
}

/// Parse a source file and extract AST nodes
pub fn parse_file(path: &Path, source: &str) -> Option<Vec<TreeNode>> {
    let ext = path.extension()?.to_str()?;
    let lang = SupportedLanguage::from_extension(ext)?;

    let mut parser = Parser::new();
    parser.set_language(&lang.language()).ok()?;

    let tree = parser.parse(source, None)?;
    let root_node = tree.root_node();

    let query = Query::new(&lang.language(), lang.query_pattern()).ok()?;
    let mut cursor = QueryCursor::new();
    let matches = cursor.matches(&query, root_node, source.as_bytes());

    let mut nodes: Vec<TreeNode> = Vec::new();
    let path_str = path.to_str().unwrap_or("").to_string();

    for m in matches {
        let mut name = String::new();
        let mut kind = NodeKind::Other("unknown".to_string());
        let mut start_line = 0;
        let mut end_line = 0;

        for capture in m.captures {
            let capture_name = query.capture_names()[capture.index as usize];
            let node = capture.node;

            if capture_name == "name" {
                name = node.utf8_text(source.as_bytes()).unwrap_or("").to_string();
            } else {
                // This is the main node (function, class, etc.)
                start_line = node.start_position().row + 1;
                end_line = node.end_position().row + 1;

                kind = match capture_name {
                    "function" => NodeKind::Function,
                    "method" => NodeKind::Method,
                    "class" => NodeKind::Class,
                    "struct" => NodeKind::Struct,
                    "enum" => NodeKind::Enum,
                    "trait" | "interface" => NodeKind::Interface,
                    "module" | "impl" => NodeKind::Module,
                    "constant" => NodeKind::Constant,
                    "variable" => NodeKind::Variable,
                    "type_alias" => NodeKind::Other("type_alias".to_string()),
                    _ => NodeKind::Other(capture_name.to_string()),
                };
            }
        }

        if !name.is_empty() {
            let id = format!("{}:{}:{}", path_str, start_line, name);
            let size = (end_line - start_line + 1) as u64;

            let node = TreeNode::new(id, name, kind)
                .with_size(size)
                .with_metadata(NodeMetadata {
                    path: Some(path_str.clone()),
                    line_range: Some((start_line, end_line)),
                    language: Some(ext.to_string()),
                    ..Default::default()
                });

            nodes.push(node);
        }
    }

    Some(nodes)
}

/// Expand file nodes in a tree with their AST children
pub fn expand_file_with_ast(file_node: &mut TreeNode) {
    let path_str = file_node
        .metadata
        .as_ref()
        .and_then(|m| m.path.as_ref())
        .cloned();

    if let Some(path_str) = path_str {
        let path = Path::new(&path_str);
        if let Ok(source) = std::fs::read_to_string(path) {
            if let Some(ast_nodes) = parse_file(path, &source) {
                file_node.children = ast_nodes;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_rust() {
        let source = r#"
fn hello() {
    println!("Hello");
}

struct Point {
    x: i32,
    y: i32,
}

impl Point {
    fn new() -> Self {
        Self { x: 0, y: 0 }
    }
}
"#;
        let path = Path::new("test.rs");
        let nodes = parse_file(path, source).unwrap();
        assert!(!nodes.is_empty());
    }

    #[test]
    fn test_parse_javascript() {
        let source = r#"
function greet(name) {
    return `Hello, ${name}!`;
}

class Person {
    constructor(name) {
        this.name = name;
    }
}
"#;
        let path = Path::new("test.js");
        let nodes = parse_file(path, source).unwrap();
        assert!(!nodes.is_empty());
    }
}
