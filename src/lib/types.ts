// Recent folder type matching the Rust backend
export interface RecentFolder {
  id: number;
  path: string;
  name: string;
  last_opened: number;
}

// Tree node types matching the Rust backend

export type NodeKind =
  | 'repository'
  | 'directory'
  | 'file'
  | 'module'
  | 'class'
  | 'struct'
  | 'enum'
  | 'interface'
  | 'function'
  | 'method'
  | 'constant'
  | 'variable'
  | 'import'
  | { other: string };

export interface NodeMetadata {
  path?: string;
  language?: string;
  line_range?: [number, number];
  extension?: string;
}

export interface TreeNode {
  id: string;
  name: string;
  kind: NodeKind;
  size: number;
  children: TreeNode[];
  metadata?: NodeMetadata;
}

export interface TreeStats {
  total_nodes: number;
  leaf_count: number;
  depth: number;
  total_size: number;
}

// GosperMap visualization types

export interface Point {
  x: number;
  y: number;
}

export interface GosperCell {
  index: number;
  center: Point;
  vertices: Point[];
}

export interface LayoutNode {
  id: string;
  name: string;
  kind: NodeKind;
  size: number;
  depth: number;
  cells: number[]; // indices into the Gosper curve
  boundary: Point[];
  center: Point;
  children: LayoutNode[];
  metadata?: NodeMetadata;
}
