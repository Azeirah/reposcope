<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import * as THREE from 'three';
  import { Line2 } from 'three/examples/jsm/lines/Line2.js';
  import { LineMaterial } from 'three/examples/jsm/lines/LineMaterial.js';
  import { LineGeometry } from 'three/examples/jsm/lines/LineGeometry.js';
  import type { LayoutNode } from './types';
  import { getMaxDepth, getAncestors } from './layout';

  let { layout = null, width = 800, height = 600 }: {
    layout: LayoutNode | null;
    width: number;
    height: number;
  } = $props();

  let container: HTMLDivElement;
  let renderer: THREE.WebGLRenderer;
  let scene: THREE.Scene;
  let camera: THREE.OrthographicCamera;
  let animationId: number;

  // Interaction state
  let hoveredNode: LayoutNode | null = $state(null);
  let selectedNode: LayoutNode | null = $state(null);

  // For raycasting
  let raycaster: THREE.Raycaster;
  let mouse = new THREE.Vector2();
  let nodesMeshMap = new Map<THREE.Object3D, LayoutNode>();

  // Pan/zoom state
  let isDragging = false;
  let lastMouse = { x: 0, y: 0 };
  let zoomLevel = 1;
  let panOffset = { x: 0, y: 0 };

  // Color palette for leaves by node type
  const kindColors: Record<string, number> = {
    repository: 0x60a5fa,
    directory: 0xa78bfa,
    file: 0x4ade80,
    module: 0xfbbf24,
    class: 0xf472b6,
    struct: 0xfb7185,
    enum: 0xf87171,
    interface: 0xfb923c,
    function: 0xfacc15,
    method: 0xa3e635,
    constant: 0x2dd4bf,
    variable: 0x22d3ee,
    import: 0x818cf8,
  };

  // Boundary colors per depth
  const boundaryColors = [
    0xf97316, 0xeab308, 0x22c55e, 0x06b6d4,
    0x3b82f6, 0x8b5cf6, 0xec4899, 0xef4444,
  ];

  function getNodeColor(node: LayoutNode): number {
    const kind = typeof node.kind === 'string' ? node.kind : 'other';
    return kindColors[kind] ?? 0x94a3b8;
  }

  function getBoundaryColor(depth: number): number {
    return boundaryColors[depth % boundaryColors.length];
  }

  function createHexagonGeometry(vertices: { x: number; y: number }[]): THREE.BufferGeometry {
    if (vertices.length < 3) return new THREE.BufferGeometry();

    const shape = new THREE.Shape();
    shape.moveTo(vertices[0].x, vertices[0].y);
    for (let i = 1; i < vertices.length; i++) {
      shape.lineTo(vertices[i].x, vertices[i].y);
    }
    shape.closePath();

    return new THREE.ShapeGeometry(shape);
  }

  function createBoundaryLine(vertices: { x: number; y: number }[], color: number, lineWidth: number): Line2 {
    // Flatten vertices into array for LineGeometry, close the loop
    const positions: number[] = [];
    for (const v of vertices) {
      positions.push(v.x, v.y, 0);
    }
    // Close the loop
    positions.push(vertices[0].x, vertices[0].y, 0);

    const geometry = new LineGeometry();
    geometry.setPositions(positions);

    const material = new LineMaterial({
      color,
      linewidth: lineWidth,
      resolution: new THREE.Vector2(width, height),
      join: 'round',
      cap: 'round',
    });

    return new Line2(geometry, material);
  }

  function buildScene() {
    if (!layout || !scene) return;

    // Clear existing objects
    while (scene.children.length > 0) {
      const obj = scene.children[0];
      scene.remove(obj);
      if (obj instanceof THREE.Mesh || obj instanceof THREE.Line) {
        obj.geometry.dispose();
        if (obj.material instanceof THREE.Material) {
          obj.material.dispose();
        }
      }
    }
    nodesMeshMap.clear();

    const maxDepth = getMaxDepth(layout);

    // Collect all nodes
    function collectNodes(node: LayoutNode, acc: LayoutNode[] = []): LayoutNode[] {
      acc.push(node);
      node.children.forEach(c => collectNodes(c, acc));
      return acc;
    }

    const allNodes = collectNodes(layout);

    // Sort: render deeper nodes first, then leaves, then boundaries on top
    const leaves = allNodes.filter(n => n.children.length === 0);
    const internals = allNodes.filter(n => n.children.length > 0);

    // Render leaves as filled hexagons
    leaves.forEach(node => {
      if (node.boundary.length < 3) return;

      const geometry = createHexagonGeometry(node.boundary);
      const material = new THREE.MeshBasicMaterial({
        color: getNodeColor(node),
        side: THREE.DoubleSide,
      });

      const mesh = new THREE.Mesh(geometry, material);
      mesh.position.z = 0;
      scene.add(mesh);
      nodesMeshMap.set(mesh, node);
    });

    // Render internal node boundaries (sorted by depth, deeper first)
    internals
      .sort((a, b) => b.depth - a.depth)
      .forEach(node => {
        if (node.boundary.length < 3) return;

        const strokeWidth = Math.max(2, (maxDepth - node.depth + 1) * 3);
        const line = createBoundaryLine(
          node.boundary,
          getBoundaryColor(node.depth),
          strokeWidth
        );
        line.position.z = 0.1 + node.depth * 0.01; // Slightly in front
        scene.add(line);
        nodesMeshMap.set(line, node);
      });

    // Add labels for shallow internal nodes using sprites
    internals
      .filter(n => n.depth <= 2)
      .forEach(node => {
        // Compute node's bounding box size from boundary vertices
        const xs = node.boundary.map(v => v.x);
        const ys = node.boundary.map(v => v.y);
        const nodeWidth = Math.max(...xs) - Math.min(...xs);
        const nodeHeight = Math.max(...ys) - Math.min(...ys);
        const nodeSize = Math.min(nodeWidth, nodeHeight);

        const label = createTextSprite(node.name, node.depth, nodeSize);
        label.position.set(node.center.x, node.center.y, 5);
        scene.add(label);
      });

    // Add labels for leaf nodes (files, functions, etc.)
    leaves.forEach(node => {
      if (node.boundary.length < 3) return;

      const xs = node.boundary.map(v => v.x);
      const ys = node.boundary.map(v => v.y);
      const nodeWidth = Math.max(...xs) - Math.min(...xs);
      const nodeHeight = Math.max(...ys) - Math.min(...ys);
      const nodeSize = Math.min(nodeWidth, nodeHeight);

      const label = createTextSprite(node.name, node.depth, nodeSize, true);
      label.position.set(node.center.x, node.center.y, 2);
      scene.add(label);
    });
  }

  function createTextSprite(text: string, depth: number, nodeSize: number, isLeaf: boolean = false): THREE.Sprite {
    const canvas = document.createElement('canvas');
    const context = canvas.getContext('2d')!;

    // Use higher resolution for sharper text
    const scale = 2;
    const fontSize = (isLeaf ? 48 : 64) * scale;
    const fontWeight = isLeaf ? '600' : 'bold';
    const displayText = text.slice(0, 30);

    // Measure text to size canvas appropriately
    context.font = `${fontWeight} ${fontSize}px system-ui, sans-serif`;
    const metrics = context.measureText(displayText);
    const textWidth = metrics.width;

    // Size canvas to fit text with padding
    canvas.width = Math.max(256 * scale, textWidth + 64 * scale);
    canvas.height = 128 * scale;

    // Re-set font after canvas resize
    context.font = `${fontWeight} ${fontSize}px system-ui, sans-serif`;
    context.textAlign = 'center';
    context.textBaseline = 'middle';

    if (isLeaf) {
      // Leaf nodes: dark text with subtle drop shadow
      context.shadowColor = 'rgba(255, 255, 255, 0.9)';
      context.shadowBlur = 8 * scale;
      context.shadowOffsetX = 0;
      context.shadowOffsetY = 0;
      context.fillStyle = '#0f172a';
      // Draw multiple times for stronger shadow
      context.fillText(displayText, canvas.width / 2, canvas.height / 2);
      context.fillText(displayText, canvas.width / 2, canvas.height / 2);
    } else {
      // Container nodes: bold white text with dark outline
      context.strokeStyle = '#0f172a';
      context.lineWidth = 8 * scale;
      context.strokeText(displayText, canvas.width / 2, canvas.height / 2);
      context.fillStyle = '#f1f5f9';
      context.fillText(displayText, canvas.width / 2, canvas.height / 2);
    }

    const texture = new THREE.CanvasTexture(canvas);
    texture.minFilter = THREE.LinearFilter;
    texture.magFilter = THREE.LinearFilter;
    const material = new THREE.SpriteMaterial({ map: texture, transparent: true });
    const sprite = new THREE.Sprite(material);

    // Scale based on node size - make label fit within the region
    // Keep proper aspect ratio from canvas
    const aspectRatio = canvas.width / canvas.height;
    const scaleFactor = isLeaf ? 0.12 : 0.15;
    const labelHeight = Math.max(nodeSize * scaleFactor, isLeaf ? 8 : 15);
    sprite.scale.set(labelHeight * aspectRatio, labelHeight, 1);

    return sprite;
  }

  function updateCamera() {
    if (!camera) return;

    const aspect = width / height;
    const viewSize = Math.max(width, height) / zoomLevel;

    camera.left = -viewSize * aspect / 2 + panOffset.x;
    camera.right = viewSize * aspect / 2 + panOffset.x;
    camera.top = viewSize / 2 + panOffset.y;
    camera.bottom = -viewSize / 2 + panOffset.y;
    camera.updateProjectionMatrix();
  }

  function handleMouseMove(event: MouseEvent) {
    const rect = container.getBoundingClientRect();
    mouse.x = ((event.clientX - rect.left) / width) * 2 - 1;
    mouse.y = -((event.clientY - rect.top) / height) * 2 + 1;

    if (isDragging) {
      const dx = event.clientX - lastMouse.x;
      const dy = event.clientY - lastMouse.y;

      // Adjust pan based on zoom level
      const panSpeed = (Math.max(width, height) / zoomLevel) / width;
      panOffset.x -= dx * panSpeed;
      panOffset.y += dy * panSpeed;

      lastMouse.x = event.clientX;
      lastMouse.y = event.clientY;
      updateCamera();
    } else {
      // Raycast for hover
      raycaster.setFromCamera(mouse, camera);
      const intersects = raycaster.intersectObjects(scene.children, false);

      if (intersects.length > 0) {
        const obj = intersects[0].object;
        const node = nodesMeshMap.get(obj);
        if (node && node !== hoveredNode) {
          hoveredNode = node;
        }
      } else {
        hoveredNode = null;
      }
    }
  }

  function handleMouseDown(event: MouseEvent) {
    isDragging = true;
    lastMouse.x = event.clientX;
    lastMouse.y = event.clientY;
    container.style.cursor = 'grabbing';
  }

  function handleMouseUp() {
    isDragging = false;
    container.style.cursor = 'grab';
  }

  function handleClick(event: MouseEvent) {
    if (isDragging) return;

    const rect = container.getBoundingClientRect();
    mouse.x = ((event.clientX - rect.left) / width) * 2 - 1;
    mouse.y = -((event.clientY - rect.top) / height) * 2 + 1;

    raycaster.setFromCamera(mouse, camera);
    const intersects = raycaster.intersectObjects(scene.children, false);

    if (intersects.length > 0) {
      const node = nodesMeshMap.get(intersects[0].object);
      if (node) {
        selectedNode = selectedNode?.id === node.id ? null : node;
      }
    } else {
      selectedNode = null;
    }
  }

  function handleWheel(event: WheelEvent) {
    event.preventDefault();

    const zoomFactor = event.deltaY > 0 ? 0.9 : 1.1;
    zoomLevel = Math.max(0.1, Math.min(50, zoomLevel * zoomFactor));
    updateCamera();
  }

  function handleDoubleClick() {
    zoomLevel = 1;
    panOffset = { x: 0, y: 0 };
    updateCamera();
  }

  function animate() {
    animationId = requestAnimationFrame(animate);
    renderer.render(scene, camera);
  }

  onMount(() => {
    // Initialize Three.js
    scene = new THREE.Scene();
    scene.background = new THREE.Color(0x0f172a);

    camera = new THREE.OrthographicCamera(-width / 2, width / 2, height / 2, -height / 2, 0.1, 1000);
    camera.position.z = 10;

    renderer = new THREE.WebGLRenderer({ antialias: true });
    renderer.setSize(width, height);
    renderer.setPixelRatio(window.devicePixelRatio);
    container.appendChild(renderer.domElement);

    raycaster = new THREE.Raycaster();

    // Build initial scene
    if (layout) {
      // Center camera on layout
      panOffset.x = layout.center.x;
      panOffset.y = layout.center.y;
      buildScene();
      updateCamera();
    }

    // Start render loop
    animate();

    // Event listeners
    container.addEventListener('mousemove', handleMouseMove);
    container.addEventListener('mousedown', handleMouseDown);
    container.addEventListener('mouseup', handleMouseUp);
    container.addEventListener('mouseleave', handleMouseUp);
    container.addEventListener('click', handleClick);
    container.addEventListener('wheel', handleWheel, { passive: false });
    container.addEventListener('dblclick', handleDoubleClick);
  });

  onDestroy(() => {
    if (animationId) cancelAnimationFrame(animationId);
    if (renderer) {
      renderer.dispose();
      container?.removeChild(renderer.domElement);
    }
  });

  // Reactivity
  $effect(() => {
    if (layout && scene) {
      panOffset.x = layout.center.x;
      panOffset.y = layout.center.y;
      buildScene();
      updateCamera();
    }
  });

  $effect(() => {
    if (renderer && width && height) {
      renderer.setSize(width, height);
      updateCamera();
      // Update LineMaterial resolution for all Line2 objects
      scene?.traverse((obj) => {
        if (obj instanceof Line2) {
          (obj.material as LineMaterial).resolution.set(width, height);
        }
      });
    }
  });

  let breadcrumbs = $derived(selectedNode && layout ? getAncestors(layout, selectedNode.id) : []);
  let maxDepth = $derived(layout ? getMaxDepth(layout) : 0);
</script>

<div class="gosper-map-container">
  {#if breadcrumbs.length > 0}
    <div class="breadcrumbs">
      {#each breadcrumbs as crumb, i}
        <button
          class="breadcrumb"
          class:active={crumb.id === selectedNode?.id}
          onclick={() => selectedNode = crumb}
        >
          {crumb.name}
        </button>
        {#if i < breadcrumbs.length - 1}
          <span class="breadcrumb-sep">/</span>
        {/if}
      {/each}
    </div>
  {/if}

  <div bind:this={container} class="canvas-container" style="cursor: grab;"></div>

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

  <div class="controls-hint">
    Scroll to zoom | Drag to pan | Double-click to reset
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

  .canvas-container {
    width: 100%;
    height: 100%;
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

  .controls-hint {
    position: absolute;
    bottom: 10px;
    left: 50%;
    transform: translateX(-50%);
    background: rgba(30, 41, 59, 0.8);
    padding: 6px 12px;
    border-radius: 6px;
    font-size: 11px;
    color: #64748b;
    z-index: 10;
  }
</style>
