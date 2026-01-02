<script lang="ts">
  import { onMount } from 'svelte';
  import * as d3 from 'd3';
  import type { LayoutNode, Point } from './types';
  import { getMaxDepth, getNodesByDepth, getAncestors } from './layout';

  export let layout: LayoutNode | null = null;
  export let width = 800;
  export let height = 600;

  let svgElement: SVGSVGElement;
  let hoveredNode: LayoutNode | null = null;
  let selectedNode: LayoutNode | null = null;
  let maxDepth = 0;

  // D3 zoom
  let zoomTransform = d3.zoomIdentity;

  // Color palette for leaves by node type - higher contrast colors
  const kindColors: Record<string, string> = {
    repository: '#60a5fa', // blue-400
    directory: '#a78bfa',  // violet-400
    file: '#4ade80',       // green-400
    module: '#fbbf24',     // amber-400
    class: '#f472b6',      // pink-400
    struct: '#fb7185',     // rose-400
    enum: '#f87171',       // red-400
    interface: '#fb923c',  // orange-400
    function: '#facc15',   // yellow-400
    method: '#a3e635',     // lime-400
    constant: '#2dd4bf',   // teal-400
    variable: '#22d3ee',   // cyan-400
    import: '#818cf8',     // indigo-400
  };

  function getNodeColor(node: LayoutNode): string {
    const kind = typeof node.kind === 'string' ? node.kind : 'other';
    return kindColors[kind] || '#94a3b8'; // slate-400 as fallback
  }

  // Boundary stroke width based on depth (thicker = higher level/shallower)
  function getStrokeWidth(depth: number): number {
    return Math.max(1.5, (maxDepth - depth + 1) * 2);
  }

  // Boundary colors - distinct colors per depth level
  const boundaryColors = [
    '#f97316', // orange-500 (depth 0 - root)
    '#eab308', // yellow-500
    '#22c55e', // green-500
    '#06b6d4', // cyan-500
    '#3b82f6', // blue-500
    '#8b5cf6', // violet-500
    '#ec4899', // pink-500
    '#ef4444', // red-500
  ];

  function getBoundaryColor(depth: number): string {
    return boundaryColors[depth % boundaryColors.length];
  }

  function pathFromPoints(points: Point[]): string {
    if (points.length < 3) return '';
    return `M ${points.map((p) => `${p.x},${p.y}`).join(' L ')} Z`;
  }

  $: if (layout) {
    maxDepth = getMaxDepth(layout);
  }

  // Get all nodes grouped by depth for layered rendering
  $: nodesByDepth = layout ? getNodesByDepth(layout) : new Map();

  // Render order: deepest first (so higher-level boundaries draw on top)
  $: depthLevels = Array.from(nodesByDepth.keys()).sort((a, b) => b - a);

  $: breadcrumbs = selectedNode && layout ? getAncestors(layout, selectedNode.id) : [];

  onMount(() => {
    const svg = d3.select(svgElement);

    const zoom = d3
      .zoom<SVGSVGElement, unknown>()
      .scaleExtent([0.1, 50])
      .on('zoom', (event) => {
        zoomTransform = event.transform;
      });

    svg.call(zoom);

    svg.on('dblclick.zoom', () => {
      svg.transition().duration(500).call(zoom.transform, d3.zoomIdentity);
    });
  });

  function handleNodeClick(node: LayoutNode, event: MouseEvent) {
    event.stopPropagation();
    selectedNode = selectedNode?.id === node.id ? null : node;
  }

  function handleBreadcrumbClick(node: LayoutNode) {
    selectedNode = node;
  }
</script>

<div class="gosper-map-container">
  <!-- Breadcrumbs -->
  {#if breadcrumbs.length > 0}
    <div class="breadcrumbs">
      {#each breadcrumbs as crumb, i}
        <button
          class="breadcrumb"
          class:active={crumb.id === selectedNode?.id}
          on:click={() => handleBreadcrumbClick(crumb)}
        >
          {crumb.name}
        </button>
        {#if i < breadcrumbs.length - 1}
          <span class="breadcrumb-sep">/</span>
        {/if}
      {/each}
    </div>
  {/if}

  <!-- SVG -->
  <svg bind:this={svgElement} {width} {height} class="gosper-svg">
    <g transform="translate({zoomTransform.x}, {zoomTransform.y}) scale({zoomTransform.k})">
      <!--
        Render from deepest to shallowest.
        1. First pass: render all LEAF nodes as filled hexagons
        2. Second pass: render all INTERNAL node boundaries (no fill)
      -->

      <!-- Pass 1: Leaf nodes (filled regions) -->
      {#each depthLevels as depth}
        {#each nodesByDepth.get(depth) || [] as node (node.id)}
          {@const isLeaf = node.children.length === 0}
          {#if isLeaf}
            {@const isHovered = hoveredNode?.id === node.id}
            {@const isSelected = selectedNode?.id === node.id}
            <g
              class="region leaf"
              class:hovered={isHovered}
              class:selected={isSelected}
              on:mouseenter={() => (hoveredNode = node)}
              on:mouseleave={() => (hoveredNode = null)}
              on:click={(e) => handleNodeClick(node, e)}
              role="button"
              tabindex="0"
              on:keydown={(e) => e.key === 'Enter' && handleNodeClick(node, e as unknown as MouseEvent)}
            >
              <path
                d={pathFromPoints(node.boundary)}
                fill={getNodeColor(node)}
                fill-opacity={isHovered || isSelected ? 1 : 0.85}
                stroke={isSelected ? '#fbbf24' : '#1e293b'}
                stroke-width={isSelected ? 2 : 0.5}
              />
              <!-- Label for leaves -->
              {#if node.boundary.length > 0 && node.cells.length >= 1}
                <text
                  x={node.center.x}
                  y={node.center.y}
                  text-anchor="middle"
                  dominant-baseline="middle"
                  class="region-label leaf-label"
                  font-size={Math.max(5, Math.min(11, Math.sqrt(node.cells.length) * 2))}
                  fill="#1e293b"
                  font-weight="500"
                >
                  {node.name.length > 15 ? node.name.slice(0, 12) + '...' : node.name}
                </text>
              {/if}
            </g>
          {/if}
        {/each}
      {/each}

      <!-- Pass 2: Internal node boundaries (stroke only, no fill) -->
      {#each depthLevels as depth}
        {#each nodesByDepth.get(depth) || [] as node (node.id)}
          {@const isLeaf = node.children.length === 0}
          {#if !isLeaf}
            {@const isHovered = hoveredNode?.id === node.id}
            {@const isSelected = selectedNode?.id === node.id}
            {@const isAncestorOfSelected = selectedNode && breadcrumbs.some(b => b.id === node.id)}
            <g
              class="region internal"
              class:hovered={isHovered}
              class:selected={isSelected}
              on:mouseenter={() => (hoveredNode = node)}
              on:mouseleave={() => (hoveredNode = null)}
              on:click={(e) => handleNodeClick(node, e)}
              role="button"
              tabindex="0"
              on:keydown={(e) => e.key === 'Enter' && handleNodeClick(node, e as unknown as MouseEvent)}
            >
              <!-- Internal node: boundary stroke ONLY (transparent fill) -->
              <path
                d={pathFromPoints(node.boundary)}
                fill="none"
                stroke={isSelected ? '#fbbf24' : isAncestorOfSelected ? '#fcd34d' : getBoundaryColor(depth)}
                stroke-width={getStrokeWidth(depth)}
                stroke-opacity={isHovered || isSelected || isAncestorOfSelected ? 1 : 0.8}
                stroke-linejoin="round"
              />
              <!-- Label for shallow internal nodes -->
              {#if depth <= 2 && node.boundary.length > 0}
                <text
                  x={node.center.x}
                  y={node.center.y}
                  text-anchor="middle"
                  dominant-baseline="middle"
                  class="region-label"
                  font-size={Math.max(10, 18 - depth * 3)}
                  fill="#f1f5f9"
                  font-weight="700"
                  stroke="#0f172a"
                  stroke-width="3"
                  paint-order="stroke"
                >
                  {node.name.length > 20 ? node.name.slice(0, 17) + '...' : node.name}
                </text>
              {/if}
            </g>
          {/if}
        {/each}
      {/each}
    </g>
  </svg>

  <!-- Info Panel -->
  {#if hoveredNode || selectedNode}
    {@const displayNode = hoveredNode || selectedNode}
    <div class="info-panel">
      <h3>{displayNode?.name}</h3>
      <dl>
        <dt>Type</dt>
        <dd>{typeof displayNode?.kind === 'string' ? displayNode.kind : 'other'}</dd>

        <dt>Depth</dt>
        <dd>{displayNode?.depth}</dd>

        <dt>Size</dt>
        <dd>{displayNode?.size.toLocaleString()}</dd>

        <dt>Cells</dt>
        <dd>{displayNode?.cells.length}</dd>

        {#if displayNode?.metadata?.path}
          <dt>Path</dt>
          <dd class="path">{displayNode.metadata.path}</dd>
        {/if}

        {#if displayNode?.metadata?.language}
          <dt>Language</dt>
          <dd>{displayNode.metadata.language}</dd>
        {/if}

        {#if displayNode && displayNode.children.length > 0}
          <dt>Children</dt>
          <dd>{displayNode.children.length}</dd>
        {/if}
      </dl>
    </div>
  {/if}

  <!-- Depth legend -->
  <div class="depth-legend">
    <span class="legend-title">Depth</span>
    {#each Array.from({ length: Math.min(maxDepth + 1, 8) }, (_, i) => i) as d}
      <div class="depth-item">
        <span
          class="depth-color"
          style="background: {getBoundaryColor(d)}; height: {getStrokeWidth(d)}px"
        ></span>
        <span class="depth-num">{d}</span>
      </div>
    {/each}
  </div>
</div>

<style>
  .gosper-map-container {
    position: relative;
    width: 100%;
    height: 100%;
    background: #0f172a;
    color: #e2e8f0;
    font-family: system-ui, -apple-system, sans-serif;
  }

  .breadcrumbs {
    position: absolute;
    top: 10px;
    left: 10px;
    z-index: 10;
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px;
    background: rgba(30, 41, 59, 0.95);
    padding: 8px 12px;
    border-radius: 8px;
    max-width: 60%;
  }

  .breadcrumb {
    background: transparent;
    border: none;
    color: #94a3b8;
    cursor: pointer;
    padding: 2px 6px;
    border-radius: 4px;
    font-size: 13px;
  }

  .breadcrumb:hover {
    background: rgba(59, 130, 246, 0.3);
    color: #e2e8f0;
  }

  .breadcrumb.active {
    color: #fbbf24;
    font-weight: 600;
  }

  .breadcrumb-sep {
    color: #475569;
  }

  .gosper-svg {
    display: block;
    cursor: grab;
  }

  .gosper-svg:active {
    cursor: grabbing;
  }

  .region {
    cursor: pointer;
  }

  .region.hovered path {
    filter: brightness(1.15);
  }

  .region-label {
    pointer-events: none;
  }

  .leaf-label {
    text-shadow: 0 1px 2px rgba(255, 255, 255, 0.3);
  }

  .info-panel {
    position: absolute;
    top: 10px;
    right: 10px;
    background: rgba(30, 41, 59, 0.95);
    padding: 16px;
    border-radius: 8px;
    min-width: 180px;
    max-width: 280px;
    z-index: 10;
  }

  .info-panel h3 {
    margin: 0 0 12px 0;
    font-size: 15px;
    word-break: break-all;
  }

  .info-panel dl {
    margin: 0;
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 4px 12px;
    font-size: 12px;
  }

  .info-panel dt {
    color: #94a3b8;
  }

  .info-panel dd {
    margin: 0;
    word-break: break-all;
  }

  .info-panel .path {
    font-family: monospace;
    font-size: 10px;
  }

  .depth-legend {
    position: absolute;
    bottom: 10px;
    left: 10px;
    background: rgba(30, 41, 59, 0.9);
    padding: 10px;
    border-radius: 8px;
    z-index: 10;
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .legend-title {
    font-size: 11px;
    color: #94a3b8;
    margin-right: 4px;
  }

  .depth-item {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
  }

  .depth-color {
    width: 20px;
    border-radius: 2px;
  }

  .depth-num {
    font-size: 10px;
    color: #64748b;
  }
</style>
