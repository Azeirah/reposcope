/**
 * GosperMap Layout Algorithm
 *
 * Implements the layout algorithm from the GosperMap paper:
 * 1. Extract leaf ordering via depth-first traversal
 * 2. Position leaves along the Gosper curve (adjacent hexagons)
 * 3. Merge adjacent hexagons to form region boundaries
 * 4. All hierarchy levels visible simultaneously with nested boundaries
 */

import type { TreeNode, LayoutNode, Point } from './types';
import {
  generateGosperCenters,
  normalizePoints,
  calculateRequiredOrder,
  hexagonVertices,
} from './gosper';

interface HexCell {
  index: number;
  center: Point;
  vertices: Point[];
}

/**
 * Extract leaves in depth-first order (this ordering is preserved on the curve)
 */
function extractLeaves(node: TreeNode): TreeNode[] {
  if (node.children.length === 0) {
    return [node];
  }
  return node.children.flatMap(extractLeaves);
}

/**
 * Compute boundary by finding outer edges of merged hexagons
 */
function computeMergedBoundary(cells: HexCell[]): Point[] {
  if (cells.length === 0) return [];
  if (cells.length === 1) return cells[0].vertices;

  const epsilon = 0.001;
  const round = (n: number) => Math.round(n / epsilon) * epsilon;
  const pointKey = (p: Point) => `${round(p.x)},${round(p.y)}`;
  const edgeKey = (p1: Point, p2: Point) => {
    const k1 = pointKey(p1), k2 = pointKey(p2);
    return k1 < k2 ? `${k1}|${k2}` : `${k2}|${k1}`;
  };

  // Count edge occurrences
  const edgeCount = new Map<string, { p1: Point; p2: Point; count: number }>();

  for (const cell of cells) {
    const v = cell.vertices;
    for (let i = 0; i < v.length; i++) {
      const p1 = v[i], p2 = v[(i + 1) % v.length];
      const key = edgeKey(p1, p2);
      const existing = edgeCount.get(key);
      if (existing) {
        existing.count++;
      } else {
        edgeCount.set(key, { p1, p2, count: 1 });
      }
    }
  }

  // Outer edges appear only once
  const outerEdges: Array<{ p1: Point; p2: Point }> = [];
  for (const e of edgeCount.values()) {
    if (e.count === 1) outerEdges.push({ p1: e.p1, p2: e.p2 });
  }

  if (outerEdges.length === 0) {
    // Fallback: return first cell
    return cells[0].vertices;
  }

  // Chain edges into polygon
  const adj = new Map<string, Point[]>();
  for (const e of outerEdges) {
    const k1 = pointKey(e.p1), k2 = pointKey(e.p2);
    if (!adj.has(k1)) adj.set(k1, []);
    if (!adj.has(k2)) adj.set(k2, []);
    adj.get(k1)!.push(e.p2);
    adj.get(k2)!.push(e.p1);
  }

  const result: Point[] = [];
  const visited = new Set<string>();
  let current = outerEdges[0].p1;
  const startKey = pointKey(current);

  for (let i = 0; i < outerEdges.length + 1; i++) {
    result.push(current);
    const key = pointKey(current);
    visited.add(key);

    const neighbors = adj.get(key) || [];
    let next: Point | null = null;
    for (const n of neighbors) {
      const nk = pointKey(n);
      if (!visited.has(nk)) {
        next = n;
        break;
      }
    }

    if (!next) {
      // Check if we can close the loop
      for (const n of neighbors) {
        if (pointKey(n) === startKey && result.length > 2) {
          break;
        }
      }
      break;
    }
    current = next;
  }

  return result;
}

/**
 * Compute centroid of polygon
 */
function computeCentroid(points: Point[]): Point {
  if (points.length === 0) return { x: 0, y: 0 };
  const sum = points.reduce((acc, p) => ({ x: acc.x + p.x, y: acc.y + p.y }), { x: 0, y: 0 });
  return { x: sum.x / points.length, y: sum.y / points.length };
}

/**
 * Main layout function
 */
export function computeLayout(
  tree: TreeNode,
  width: number,
  height: number,
  padding = 20
): LayoutNode {
  const leaves = extractLeaves(tree);
  const leafCount = leaves.length;

  // Generate exactly enough cells for leaves (one cell per leaf)
  const order = calculateRequiredOrder(leafCount);
  const rawCenters = generateGosperCenters(order);

  // Use only as many centers as we have leaves
  const trimmedCenters = rawCenters.slice(0, leafCount);

  // Normalize to fit viewport
  const { points: centers, hexRadius } = normalizePoints(trimmedCenters, width, height, padding);

  // Create hex cells - exactly one per leaf
  const cells: HexCell[] = centers.map((center, index) => ({
    index,
    center,
    vertices: hexagonVertices(center, hexRadius),
  }));

  // Each leaf gets exactly one cell
  const leafCells = new Map<string, number[]>();
  for (let i = 0; i < leaves.length; i++) {
    leafCells.set(leaves[i].id, [i]);
  }

  // Build layout tree with all cells assigned
  function buildLayout(node: TreeNode, depth: number): LayoutNode {
    if (node.children.length === 0) {
      // Leaf
      const cellIndices = leafCells.get(node.id) || [];
      const nodeCells = cellIndices.map((i) => cells[i]);
      const boundary = computeMergedBoundary(nodeCells);

      return {
        id: node.id,
        name: node.name,
        kind: node.kind,
        size: node.size,
        depth,
        cells: cellIndices,
        boundary,
        center: computeCentroid(boundary),
        children: [],
        metadata: node.metadata,
      };
    }

    // Internal node
    const layoutChildren = node.children.map((c) => buildLayout(c, depth + 1));
    const allCellIndices = layoutChildren.flatMap((c) => c.cells);
    const allCells = allCellIndices.map((i) => cells[i]);
    const boundary = computeMergedBoundary(allCells);

    return {
      id: node.id,
      name: node.name,
      kind: node.kind,
      size: node.size,
      depth,
      cells: allCellIndices,
      boundary,
      center: computeCentroid(boundary),
      children: layoutChildren,
      metadata: node.metadata,
    };
  }

  return buildLayout(tree, 0);
}

/**
 * Get max depth
 */
export function getMaxDepth(layout: LayoutNode): number {
  if (layout.children.length === 0) return layout.depth;
  return Math.max(...layout.children.map(getMaxDepth));
}

/**
 * Flatten all nodes for rendering (all levels visible)
 */
export function flattenNodes(layout: LayoutNode): LayoutNode[] {
  const result: LayoutNode[] = [layout];
  for (const child of layout.children) {
    result.push(...flattenNodes(child));
  }
  return result;
}

/**
 * Get nodes grouped by depth
 */
export function getNodesByDepth(layout: LayoutNode): Map<number, LayoutNode[]> {
  const byDepth = new Map<number, LayoutNode[]>();

  function collect(node: LayoutNode) {
    if (!byDepth.has(node.depth)) byDepth.set(node.depth, []);
    byDepth.get(node.depth)!.push(node);
    node.children.forEach(collect);
  }

  collect(layout);
  return byDepth;
}

/**
 * Find node by ID
 */
export function findNodeById(layout: LayoutNode, id: string): LayoutNode | null {
  if (layout.id === id) return layout;
  for (const child of layout.children) {
    const found = findNodeById(child, id);
    if (found) return found;
  }
  return null;
}

/**
 * Get ancestors path
 */
export function getAncestors(layout: LayoutNode, targetId: string): LayoutNode[] {
  const path: LayoutNode[] = [];

  function find(node: LayoutNode): boolean {
    if (node.id === targetId) {
      path.push(node);
      return true;
    }
    for (const child of node.children) {
      if (find(child)) {
        path.unshift(node);
        return true;
      }
    }
    return false;
  }

  find(layout);
  return path;
}
