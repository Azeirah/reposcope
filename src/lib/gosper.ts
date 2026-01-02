/**
 * Gosper Curve (Flowsnake) Generator
 *
 * The Gosper curve is a space-filling curve that tiles the plane with hexagons.
 * At each iteration, a hexagon is replaced by 7 smaller hexagons arranged
 * in the Gosper island pattern.
 *
 * Based on the paper: "GosperMap: Using a Gosper Curve for Laying Out Hierarchical Data"
 * by Auber et al. (2013)
 */

import type { Point } from './types';

// Hexagon geometry: flat-top hexagons
// Distance between adjacent hexagon centers (edge-to-edge touching)
const HEX_SIZE = 1.0;
const HEX_WIDTH = HEX_SIZE * 2;
const HEX_HEIGHT = HEX_SIZE * Math.sqrt(3);

// The 6 directions for flat-top hexagon neighbors (in axial coordinates)
// Direction 0 is East, then counter-clockwise
const HEX_DIRECTIONS: Array<{ q: number; r: number }> = [
  { q: 1, r: 0 },   // E
  { q: 0, r: 1 },   // SE
  { q: -1, r: 1 },  // SW
  { q: -1, r: 0 },  // W
  { q: 0, r: -1 },  // NW
  { q: 1, r: -1 },  // NE
];

/**
 * Convert axial coordinates to pixel coordinates (flat-top hexagons)
 */
function axialToPixel(q: number, r: number): Point {
  const x = HEX_SIZE * (3 / 2) * q;
  const y = HEX_SIZE * (Math.sqrt(3) / 2 * q + Math.sqrt(3) * r);
  return { x, y };
}

/**
 * Generate hexagon vertices for a given center (flat-top orientation)
 */
export function hexagonVertices(center: Point, radius: number): Point[] {
  const vertices: Point[] = [];
  for (let i = 0; i < 6; i++) {
    const angle = (Math.PI / 3) * i; // flat-top: start at 0°
    vertices.push({
      x: center.x + radius * Math.cos(angle),
      y: center.y + radius * Math.sin(angle),
    });
  }
  return vertices;
}

/**
 * Generate hexagon centers along a Gosper curve using L-system
 * The L-system produces a path visiting adjacent hexagons
 */
export function generateGosperCenters(order: number): Point[] {
  if (order === 0) {
    return [{ x: 0, y: 0 }];
  }

  // Generate the L-system sequence
  let sequence = 'A';
  for (let i = 0; i < order; i++) {
    sequence = applyLSystemRules(sequence);
  }

  // Walk the path in axial coordinates
  // This ensures hexagons are always adjacent
  const centers: Point[] = [];
  let q = 0;
  let r = 0;
  let direction = 0; // 0-5, index into HEX_DIRECTIONS

  centers.push(axialToPixel(q, r));

  for (const char of sequence) {
    switch (char) {
      case 'A':
      case 'B':
        // Move forward in current direction
        const dir = HEX_DIRECTIONS[((direction % 6) + 6) % 6];
        q += dir.q;
        r += dir.r;
        centers.push(axialToPixel(q, r));
        break;
      case '+':
        // Turn left (counter-clockwise)
        direction = (direction + 1) % 6;
        break;
      case '-':
        // Turn right (clockwise)
        direction = (direction - 1 + 6) % 6;
        break;
    }
  }

  return centers;
}

/**
 * L-system rules for Gosper curve
 * A -> A-B--B+A++AA+B-
 * B -> +A-BB--B-A++A+B
 */
function applyLSystemRules(input: string): string {
  let result = '';
  for (const char of input) {
    switch (char) {
      case 'A':
        result += 'A-B--B+A++AA+B-';
        break;
      case 'B':
        result += '+A-BB--B-A++A+B';
        break;
      default:
        result += char;
    }
  }
  return result;
}

/**
 * Calculate the bounding box of points
 */
export function getBoundingBox(points: Point[]): {
  minX: number;
  minY: number;
  maxX: number;
  maxY: number;
  width: number;
  height: number;
} {
  if (points.length === 0) {
    return { minX: 0, minY: 0, maxX: 0, maxY: 0, width: 0, height: 0 };
  }

  let minX = Infinity, minY = Infinity;
  let maxX = -Infinity, maxY = -Infinity;

  for (const p of points) {
    minX = Math.min(minX, p.x);
    minY = Math.min(minY, p.y);
    maxX = Math.max(maxX, p.x);
    maxY = Math.max(maxY, p.y);
  }

  return { minX, minY, maxX, maxY, width: maxX - minX, height: maxY - minY };
}

/**
 * Transform points to fit within target dimensions
 * Returns normalized points and the hex radius for rendering
 */
export function normalizePoints(
  points: Point[],
  targetWidth: number,
  targetHeight: number,
  padding = 20
): { points: Point[]; scale: number; hexRadius: number } {
  const bbox = getBoundingBox(points);
  const effectiveWidth = targetWidth - 2 * padding;
  const effectiveHeight = targetHeight - 2 * padding;

  // Account for hexagon size in bounding box
  // Each hexagon extends beyond its center
  const hexExtent = HEX_SIZE;
  const adjustedWidth = bbox.width + 2 * hexExtent;
  const adjustedHeight = bbox.height + 2 * hexExtent;

  // Scale to fit
  const scaleX = adjustedWidth > 0 ? effectiveWidth / adjustedWidth : 1;
  const scaleY = adjustedHeight > 0 ? effectiveHeight / adjustedHeight : 1;
  const scale = Math.min(scaleX, scaleY);

  // Hexagon radius after scaling
  // For flat-top hexagons with axial coords, the radius is HEX_SIZE
  const hexRadius = HEX_SIZE * scale;

  // Center the result
  const scaledWidth = bbox.width * scale;
  const scaledHeight = bbox.height * scale;
  const offsetX = padding + hexExtent * scale + (effectiveWidth - scaledWidth - 2 * hexExtent * scale) / 2;
  const offsetY = padding + hexExtent * scale + (effectiveHeight - scaledHeight - 2 * hexExtent * scale) / 2;

  const normalized = points.map((p) => ({
    x: (p.x - bbox.minX) * scale + offsetX,
    y: (p.y - bbox.minY) * scale + offsetY,
  }));

  return { points: normalized, scale, hexRadius };
}

/**
 * Calculate required order for a given number of cells
 * Gosper curve at order n produces 7^n hexagons approximately
 */
export function calculateRequiredOrder(cellCount: number): number {
  // L-system at order n produces roughly 7^n cells
  // order 0: 1, order 1: 8, order 2: 50, order 3: 344
  let order = 0;
  let count = 1;

  while (count < cellCount) {
    order++;
    // More accurate count based on L-system growth
    count = Math.pow(7, order);
  }

  return Math.max(1, order);
}
