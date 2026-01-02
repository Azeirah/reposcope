/**
 * Gosper Curve (Flowsnake) Generator
 *
 * The Gosper curve is a space-filling curve that tiles the plane with hexagons.
 * It has good locality properties, meaning nearby points on the curve are also
 * nearby in 2D space.
 *
 * Based on the paper: "GosperMap: Using a Gosper Curve for Laying Out Hierarchical Data"
 * by Auber et al. (2013)
 */

import type { Point, GosperCell } from './types';

// Gosper curve L-system rules
// Axiom: A
// A → A-B--B+A++AA+B-
// B → +A-BB--B-A++A+B
// Where + means turn left 60°, - means turn right 60°

// The 7 sub-tile transformations for the Gosper curve
// Each sub-tile has a rotation and translation relative to parent
const GOSPER_TRANSFORMS: { rotation: number; dx: number; dy: number }[] = [
  { rotation: 0, dx: 0, dy: 0 },
  { rotation: Math.PI / 3, dx: 1, dy: 0 },
  { rotation: -Math.PI / 3, dx: 1.5, dy: Math.sqrt(3) / 2 },
  { rotation: 0, dx: 1, dy: Math.sqrt(3) },
  { rotation: 0, dx: 0, dy: Math.sqrt(3) },
  { rotation: Math.PI / 3, dx: -0.5, dy: Math.sqrt(3) / 2 },
  { rotation: -Math.PI / 3, dx: 0, dy: 0 },
];

/**
 * Generate points along a Gosper curve
 * @param order The iteration order (complexity) of the curve
 * @returns Array of points along the curve
 */
export function generateGosperCurve(order: number): Point[] {
  if (order === 0) {
    return [{ x: 0, y: 0 }];
  }

  // Generate the L-system string
  let sequence = 'A';
  for (let i = 0; i < order; i++) {
    sequence = applyLSystemRules(sequence);
  }

  // Convert to points by following the turtle graphics instructions
  const points: Point[] = [];
  let x = 0;
  let y = 0;
  let angle = 0; // Current direction in radians

  const step = 1; // Step size
  const turnAngle = Math.PI / 3; // 60 degrees

  points.push({ x, y });

  for (const char of sequence) {
    switch (char) {
      case 'A':
      case 'B':
        // Move forward
        x += step * Math.cos(angle);
        y += step * Math.sin(angle);
        points.push({ x, y });
        break;
      case '+':
        // Turn left
        angle += turnAngle;
        break;
      case '-':
        // Turn right
        angle -= turnAngle;
        break;
    }
  }

  return points;
}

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
 * Generate hexagonal cells along the Gosper curve
 * Each point on the curve becomes the center of a hexagonal cell
 */
export function generateGosperCells(order: number): GosperCell[] {
  const curvePoints = generateGosperCurve(order);
  const hexRadius = 0.5; // Radius of hexagonal cells

  return curvePoints.map((center, index) => ({
    index,
    center,
    vertices: generateHexagonVertices(center, hexRadius),
  }));
}

/**
 * Generate vertices of a regular hexagon centered at a point
 */
export function generateHexagonVertices(center: Point, radius: number): Point[] {
  const vertices: Point[] = [];
  for (let i = 0; i < 6; i++) {
    const angle = (Math.PI / 3) * i + Math.PI / 6; // Flat-top hexagon
    vertices.push({
      x: center.x + radius * Math.cos(angle),
      y: center.y + radius * Math.sin(angle),
    });
  }
  return vertices;
}

/**
 * Calculate the bounding box of a set of points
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

  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;

  for (const p of points) {
    minX = Math.min(minX, p.x);
    minY = Math.min(minY, p.y);
    maxX = Math.max(maxX, p.x);
    maxY = Math.max(maxY, p.y);
  }

  return {
    minX,
    minY,
    maxX,
    maxY,
    width: maxX - minX,
    height: maxY - minY,
  };
}

/**
 * Normalize curve points to fit within a given width and height
 */
export function normalizeCurve(
  points: Point[],
  targetWidth: number,
  targetHeight: number,
  padding = 0
): Point[] {
  const bbox = getBoundingBox(points);
  const effectiveWidth = targetWidth - 2 * padding;
  const effectiveHeight = targetHeight - 2 * padding;

  // Scale to fit while maintaining aspect ratio
  const scaleX = bbox.width > 0 ? effectiveWidth / bbox.width : 1;
  const scaleY = bbox.height > 0 ? effectiveHeight / bbox.height : 1;
  const scale = Math.min(scaleX, scaleY);

  // Center the result
  const scaledWidth = bbox.width * scale;
  const scaledHeight = bbox.height * scale;
  const offsetX = padding + (effectiveWidth - scaledWidth) / 2;
  const offsetY = padding + (effectiveHeight - scaledHeight) / 2;

  return points.map((p) => ({
    x: (p.x - bbox.minX) * scale + offsetX,
    y: (p.y - bbox.minY) * scale + offsetY,
  }));
}

/**
 * Calculate how many Gosper curve points are needed for a given number of leaves
 * The Gosper curve at order n has 7^n points
 */
export function calculateRequiredOrder(leafCount: number): number {
  let order = 0;
  while (Math.pow(7, order) < leafCount) {
    order++;
  }
  return order;
}
