# Repo Macroscope

A visualization tool for exploring code repositories using GosperMap, a space-filling curve technique for hierarchical data.

Based on the paper "GosperMap: Using a Gosper Curve for Laying Out Hierarchical Data" by Auber et al. (2013).

## Features

- Visualizes repository structure as nested hexagonal regions
- Parses source files to show functions, classes, and other AST nodes
- Supports multiple languages via tree-sitter (Rust, JavaScript, TypeScript, Python, Go, C, C++)
- Respects .gitignore rules
- Pan and zoom navigation

## Requirements

- Nix (for development environment)

## Development

```sh
nix develop
pnpm install
pnpm tauri dev
```

## Build

```sh
nix develop
pnpm tauri build
```

## Tech Stack

- Tauri 2.0 (Rust backend)
- Svelte 5 + TypeScript (frontend)
- D3.js (visualization)
- tree-sitter (AST parsing)
