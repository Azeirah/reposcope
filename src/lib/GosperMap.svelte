<script lang="ts">
  import { onMount } from 'svelte';
  import * as d3 from 'd3';
  import type { LayoutNode, Point } from './types';
  import { getMaxDepth, getNodesAtDepth, getAncestors } from './layout';

  // Props
  export let layout: LayoutNode | null = null;
  export let width = 800;
  export let height = 600;

  // State
  let svgElement: SVGSVGElement;
  let currentDepth = 0;
  let maxDepth = 0;
  let hoveredNode: LayoutNode | null = null;
  let selectedNode: LayoutNode | null = null;

  // D3 zoom behavior
  let zoomTransform = d3.zoomIdentity;

  // Color scale based on node kind
  const kindColors: Record<string, string> = {
    repository: '#6366f1',
    directory: '#8b5cf6',
    file: '#a78bfa',
    module: '#c084fc',
    class: '#e879f9',
    struct: '#f472b6',
    enum: '#fb7185',
    interface: '#f87171',
    function: '#fb923c',
    method: '#fbbf24',
    constant: '#a3e635',
    variable: '#4ade80',
    import: '#2dd4bf',
  };

  function getNodeColor(node: LayoutNode): string {
    const kind = typeof node.kind === 'string' ? node.kind : 'other';
    return kindColors[kind] || '#94a3b8';
  }

  // Depth-based color scheme (for boundaries)
  const depthColors = d3.scaleOrdinal(d3.schemeTableau10);

  function pathFromPoints(points: Point[]): string {
    if (points.length === 0) return '';
    return `M ${points.map((p) => `${p.x},${p.y}`).join(' L ')} Z`;
  }

  $: if (layout) {
    maxDepth = getMaxDepth(layout);
    currentDepth = Math.min(currentDepth, maxDepth);
  }

  $: visibleNodes = layout ? getNodesAtDepth(layout, currentDepth) : [];

  $: breadcrumbs = selectedNode && layout ? getAncestors(layout, selectedNode.id) : [];

  onMount(() => {
    const svg = d3.select(svgElement);

    // Set up zoom
    const zoom = d3
      .zoom<SVGSVGElement, unknown>()
      .scaleExtent([0.1, 10])
      .on('zoom', (event) => {
        zoomTransform = event.transform;
      });

    svg.call(zoom);

    // Double click to reset zoom
    svg.on('dblclick.zoom', () => {
      svg.transition().duration(500).call(zoom.transform, d3.zoomIdentity);
    });
  });

  function handleNodeClick(node: LayoutNode) {
    selectedNode = node;
    if (node.children.length > 0) {
      // Navigate into the node
      currentDepth = node.depth + 1;
    }
  }

  function handleBreadcrumbClick(node: LayoutNode) {
    selectedNode = node;
    currentDepth = node.depth;
  }

  function navigateUp() {
    if (currentDepth > 0) {
      currentDepth--;
      selectedNode = null;
    }
  }

  function navigateDown() {
    if (currentDepth < maxDepth) {
      currentDepth++;
      selectedNode = null;
    }
  }
</script>

<div class="gosper-map-container">
  <!-- Controls -->
  <div class="controls">
    <div class="depth-controls">
      <button on:click={navigateUp} disabled={currentDepth === 0}>
        ← Up
      </button>
      <span class="depth-indicator">
        Depth: {currentDepth} / {maxDepth}
      </span>
      <button on:click={navigateDown} disabled={currentDepth >= maxDepth}>
        Down →
      </button>
    </div>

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
            <span class="breadcrumb-separator">/</span>
          {/if}
        {/each}
      </div>
    {/if}
  </div>

  <!-- SVG Visualization -->
  <svg
    bind:this={svgElement}
    {width}
    {height}
    class="gosper-svg"
  >
    <g transform="translate({zoomTransform.x}, {zoomTransform.y}) scale({zoomTransform.k})">
      <!-- Render regions for visible nodes -->
      {#each visibleNodes as node (node.id)}
        <g
          class="region"
          class:hovered={hoveredNode?.id === node.id}
          class:selected={selectedNode?.id === node.id}
          on:mouseenter={() => (hoveredNode = node)}
          on:mouseleave={() => (hoveredNode = null)}
          on:click={() => handleNodeClick(node)}
          role="button"
          tabindex="0"
          on:keydown={(e) => e.key === 'Enter' && handleNodeClick(node)}
        >
          <!-- Region fill -->
          <path
            d={pathFromPoints(node.boundary)}
            fill={getNodeColor(node)}
            fill-opacity="0.7"
            stroke={depthColors(String(node.depth))}
            stroke-width="2"
          />

          <!-- Label -->
          {#if node.boundary.length > 0}
            <text
              x={node.center.x}
              y={node.center.y}
              text-anchor="middle"
              dominant-baseline="middle"
              class="region-label"
              font-size={Math.max(8, Math.min(14, Math.sqrt(node.cells.length) * 2))}
            >
              {node.name.length > 15 ? node.name.slice(0, 12) + '...' : node.name}
            </text>
          {/if}
        </g>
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

        <dt>Size</dt>
        <dd>{displayNode?.size.toLocaleString()} bytes</dd>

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

        {#if displayNode?.children.length}
          <dt>Children</dt>
          <dd>{displayNode.children.length}</dd>
        {/if}
      </dl>
    </div>
  {/if}

  <!-- Legend -->
  <div class="legend">
    <h4>Node Types</h4>
    <div class="legend-items">
      {#each Object.entries(kindColors) as [kind, color]}
        <div class="legend-item">
          <span class="color-swatch" style="background: {color}"></span>
          <span>{kind}</span>
        </div>
      {/each}
    </div>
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

  .controls {
    position: absolute;
    top: 10px;
    left: 10px;
    z-index: 10;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .depth-controls {
    display: flex;
    align-items: center;
    gap: 12px;
    background: rgba(30, 41, 59, 0.9);
    padding: 8px 12px;
    border-radius: 8px;
  }

  .depth-controls button {
    background: #3b82f6;
    color: white;
    border: none;
    padding: 6px 12px;
    border-radius: 4px;
    cursor: pointer;
    font-size: 14px;
  }

  .depth-controls button:disabled {
    background: #475569;
    cursor: not-allowed;
  }

  .depth-controls button:hover:not(:disabled) {
    background: #2563eb;
  }

  .depth-indicator {
    font-size: 14px;
    font-weight: 500;
  }

  .breadcrumbs {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px;
    background: rgba(30, 41, 59, 0.9);
    padding: 8px 12px;
    border-radius: 8px;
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
    color: #3b82f6;
    font-weight: 600;
  }

  .breadcrumb-separator {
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
    transition: opacity 0.15s;
  }

  .region:hover path {
    fill-opacity: 0.9;
    stroke-width: 3;
  }

  .region.selected path {
    stroke: #fbbf24;
    stroke-width: 4;
  }

  .region-label {
    fill: #0f172a;
    font-weight: 600;
    pointer-events: none;
    text-shadow: 0 1px 2px rgba(255, 255, 255, 0.5);
  }

  .info-panel {
    position: absolute;
    top: 10px;
    right: 10px;
    background: rgba(30, 41, 59, 0.95);
    padding: 16px;
    border-radius: 8px;
    min-width: 200px;
    max-width: 300px;
    z-index: 10;
  }

  .info-panel h3 {
    margin: 0 0 12px 0;
    font-size: 16px;
    word-break: break-all;
  }

  .info-panel dl {
    margin: 0;
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 4px 12px;
    font-size: 13px;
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
    font-size: 11px;
  }

  .legend {
    position: absolute;
    bottom: 10px;
    left: 10px;
    background: rgba(30, 41, 59, 0.9);
    padding: 12px;
    border-radius: 8px;
    z-index: 10;
    max-height: 200px;
    overflow-y: auto;
  }

  .legend h4 {
    margin: 0 0 8px 0;
    font-size: 12px;
    color: #94a3b8;
  }

  .legend-items {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 12px;
  }

  .legend-item {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
  }

  .color-swatch {
    width: 12px;
    height: 12px;
    border-radius: 2px;
  }
</style>
