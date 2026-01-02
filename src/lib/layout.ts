/**
 * GosperMap Layout Algorithm
 *
 * Implements the layout algorithm from the GosperMap paper:
 * 1. Extract leaf ordering via depth-first traversal
 * 2. Position leaves along the Gosper curve
 * 3. Create hexagonal cells for each leaf
 * 4. Merge cells to form parent boundaries
 */

import type { TreeNode, LayoutNode, Point, GosperCell } from './types';
import {
  generateGosperCurve,
  generateHexagonVertices,
  normalizeCurve,
  calculateRequiredOrder,
  getBoundingBox,
} from './gosper';

/**
 * Compute the total size of a tree (sum of all leaf sizes)
 */
function computeTotalSize(node: TreeNode): number {
  if (node.children.length === 0) {
    return Math.max(node.size, 1); // Minimum size of 1 for visibility
  }
  return node.children.reduce((sum, child) => sum + computeTotalSize(child), 0);
}

/**
 * Count leaves in a tree
 */
function countLeaves(node: TreeNode): number {
  if (node.children.length === 0) {
    return 1;
  }
  return node.children.reduce((sum, child) => sum + countLeaves(child), 0);
}

/**
 * Extract leaves in depth-first order
 */
function extractLeaves(node: TreeNode): TreeNode[] {
  if (node.children.length === 0) {
    return [node];
  }
  return node.children.flatMap(extractLeaves);
}

/**
 * Calculate cell allocation for each node based on size
 * Returns the number of cells allocated to each leaf
 */
function allocateCells(
  node: TreeNode,
  totalCells: number,
  totalSize: number
): Map<string, number> {
  const allocation = new Map<string, number>();
  const leaves = extractLeaves(node);

  // Allocate cells proportionally to size
  let remainingCells = totalCells;
  let remainingSize = totalSize;

  for (let i = 0; i < leaves.length; i++) {
    const leaf = leaves[i];
    const leafSize = Math.max(leaf.size, 1);

    if (i === leaves.length - 1) {
      // Last leaf gets all remaining cells
      allocation.set(leaf.id, Math.max(remainingCells, 1));
    } else {
      // Proportional allocation
      const cellCount = Math.max(1, Math.round((leafSize / remainingSize) * remainingCells));
      allocation.set(leaf.id, cellCount);
      remainingCells -= cellCount;
      remainingSize -= leafSize;
    }
  }

  return allocation;
}

/**
 * Merge hexagon vertices to form a polygon boundary
 * Uses a simple approach: collect all vertices and compute convex hull
 * For a more accurate boundary, we'd need to merge adjacent hexagons properly
 */
function computeBoundary(cells: GosperCell[]): Point[] {
  if (cells.length === 0) {
    return [];
  }

  if (cells.length === 1) {
    return cells[0].vertices;
  }

  // Collect all vertices from all cells
  const allVertices: Point[] = cells.flatMap((cell) => cell.vertices);

  // Compute convex hull using Graham scan
  return convexHull(allVertices);
}

/**
 * Graham scan algorithm for convex hull
 */
function convexHull(points: Point[]): Point[] {
  if (points.length < 3) {
    return points;
  }

  // Find the bottom-most point (or left-most in case of tie)
  let start = 0;
  for (let i = 1; i < points.length; i++) {
    if (
      points[i].y < points[start].y ||
      (points[i].y === points[start].y && points[i].x < points[start].x)
    ) {
      start = i;
    }
  }

  // Swap start point to beginning
  [points[0], points[start]] = [points[start], points[0]];
  const pivot = points[0];

  // Sort points by polar angle with respect to pivot
  const sorted = points.slice(1).sort((a, b) => {
    const angleA = Math.atan2(a.y - pivot.y, a.x - pivot.x);
    const angleB = Math.atan2(b.y - pivot.y, b.x - pivot.x);
    if (angleA !== angleB) {
      return angleA - angleB;
    }
    // If same angle, closer point first
    const distA = (a.x - pivot.x) ** 2 + (a.y - pivot.y) ** 2;
    const distB = (b.x - pivot.x) ** 2 + (b.y - pivot.y) ** 2;
    return distA - distB;
  });

  // Build hull
  const hull: Point[] = [pivot];

  for (const point of sorted) {
    while (hull.length > 1 && crossProduct(hull[hull.length - 2], hull[hull.length - 1], point) <= 0) {
      hull.pop();
    }
    hull.push(point);
  }

  return hull;
}

function crossProduct(o: Point, a: Point, b: Point): number {
  return (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x);
}

/**
 * Compute the centroid of a polygon
 */
function computeCentroid(points: Point[]): Point {
  if (points.length === 0) {
    return { x: 0, y: 0 };
  }

  let sumX = 0;
  let sumY = 0;
  for (const p of points) {
    sumX += p.x;
    sumY += p.y;
  }
  return {
    x: sumX / points.length,
    y: sumY / points.length,
  };
}

/**
 * Main layout function: converts a TreeNode into a LayoutNode with positions
 */
export function computeLayout(
  tree: TreeNode,
  width: number,
  height: number,
  padding = 20
): LayoutNode {
  // Count total leaves and size
  const leafCount = countLeaves(tree);
  const totalSize = computeTotalSize(tree);

  // Calculate required Gosper curve order
  const order = calculateRequiredOrder(leafCount);
  const totalCells = Math.pow(7, order);

  // Generate Gosper curve points
  const curvePoints = generateGosperCurve(order);
  const normalizedPoints = normalizeCurve(curvePoints, width, height, padding);

  // Generate hexagonal cells
  const hexRadius = Math.min(width, height) / (Math.sqrt(totalCells) * 2.5);
  const cells: GosperCell[] = normalizedPoints.map((center, index) => ({
    index,
    center,
    vertices: generateHexagonVertices(center, hexRadius),
  }));

  // Allocate cells to leaves
  const cellAllocation = allocateCells(tree, totalCells, totalSize);

  // Assign cell indices to leaves
  let currentCellIndex = 0;
  const leafCellAssignment = new Map<string, number[]>();

  const leaves = extractLeaves(tree);
  for (const leaf of leaves) {
    const cellCount = cellAllocation.get(leaf.id) || 1;
    const assignedCells: number[] = [];
    for (let i = 0; i < cellCount && currentCellIndex < cells.length; i++) {
      assignedCells.push(currentCellIndex++);
    }
    leafCellAssignment.set(leaf.id, assignedCells);
  }

  // Build layout tree recursively
  function buildLayoutNode(node: TreeNode, depth: number): LayoutNode {
    if (node.children.length === 0) {
      // Leaf node
      const assignedCellIndices = leafCellAssignment.get(node.id) || [];
      const assignedCells = assignedCellIndices.map((i) => cells[i]);
      const boundary = computeBoundary(assignedCells);
      const center = computeCentroid(boundary);

      return {
        id: node.id,
        name: node.name,
        kind: node.kind,
        size: node.size,
        depth,
        cells: assignedCellIndices,
        boundary,
        center,
        children: [],
        metadata: node.metadata,
      };
    }

    // Internal node: recursively build children
    const layoutChildren = node.children.map((child) => buildLayoutNode(child, depth + 1));

    // Collect all cells from children
    const allCellIndices = layoutChildren.flatMap((child) => child.cells);
    const allCells = allCellIndices.map((i) => cells[i]);
    const boundary = computeBoundary(allCells);
    const center = computeCentroid(boundary);

    return {
      id: node.id,
      name: node.name,
      kind: node.kind,
      size: node.size,
      depth,
      cells: allCellIndices,
      boundary,
      center,
      children: layoutChildren,
      metadata: node.metadata,
    };
  }

  return buildLayoutNode(tree, 0);
}

/**
 * Get all nodes at a specific depth level
 */
export function getNodesAtDepth(layout: LayoutNode, targetDepth: number): LayoutNode[] {
  const result: LayoutNode[] = [];

  function traverse(node: LayoutNode) {
    if (node.depth === targetDepth) {
      result.push(node);
    } else if (node.depth < targetDepth) {
      node.children.forEach(traverse);
    }
  }

  traverse(layout);
  return result;
}

/**
 * Get maximum depth of the layout tree
 */
export function getMaxDepth(layout: LayoutNode): number {
  if (layout.children.length === 0) {
    return layout.depth;
  }
  return Math.max(...layout.children.map(getMaxDepth));
}

/**
 * Find a node by ID
 */
export function findNodeById(layout: LayoutNode, id: string): LayoutNode | null {
  if (layout.id === id) {
    return layout;
  }
  for (const child of layout.children) {
    const found = findNodeById(child, id);
    if (found) {
      return found;
    }
  }
  return null;
}

/**
 * Get ancestors of a node (path from root to node)
 */
export function getAncestors(layout: LayoutNode, targetId: string): LayoutNode[] {
  const path: LayoutNode[] = [];

  function traverse(node: LayoutNode): boolean {
    if (node.id === targetId) {
      path.push(node);
      return true;
    }
    for (const child of node.children) {
      if (traverse(child)) {
        path.unshift(node);
        return true;
      }
    }
    return false;
  }

  traverse(layout);
  return path;
}
