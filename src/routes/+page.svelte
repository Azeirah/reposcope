<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';
  import GosperMap from '$lib/GosperMap.svelte';
  import { computeLayout } from '$lib/layout';
  import type { TreeNode, LayoutNode } from '$lib/types';

  let repoPath = $state('');
  let includeAst = $state(false);
  let loading = $state(false);
  let error = $state('');
  let treeData: TreeNode | null = $state(null);
  let layoutData: LayoutNode | null = $state(null);

  // Viewport dimensions
  let containerWidth = $state(800);
  let containerHeight = $state(600);

  async function selectFolder() {
    const selected = await open({
      directory: true,
      multiple: false,
      title: 'Select Repository Folder',
    });

    if (selected) {
      repoPath = selected as string;
    }
  }

  async function scanRepository() {
    if (!repoPath) {
      error = 'Please select a repository folder first';
      return;
    }

    loading = true;
    error = '';
    treeData = null;
    layoutData = null;

    try {
      const result = await invoke<TreeNode>('scan_repository', {
        path: repoPath,
        includeAst,
      });

      treeData = result;

      // Compute layout
      layoutData = computeLayout(result, containerWidth, containerHeight);
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  function handleResize(node: HTMLElement) {
    const observer = new ResizeObserver((entries) => {
      const entry = entries[0];
      containerWidth = entry.contentRect.width;
      containerHeight = entry.contentRect.height;

      // Recompute layout on resize
      if (treeData) {
        layoutData = computeLayout(treeData, containerWidth, containerHeight);
      }
    });

    observer.observe(node);

    return {
      destroy() {
        observer.disconnect();
      },
    };
  }
</script>

<main class="app">
  <header class="header">
    <h1>Repo Macroscope</h1>
    <p class="subtitle">GosperMap visualization for code repositories</p>
  </header>

  <div class="toolbar">
    <div class="path-selector">
      <input
        type="text"
        placeholder="Select a repository folder..."
        bind:value={repoPath}
        readonly
      />
      <button onclick={selectFolder}>Browse</button>
    </div>

    <label class="checkbox-label">
      <input type="checkbox" bind:checked={includeAst} />
      Include AST parsing
    </label>

    <button class="scan-button" onclick={scanRepository} disabled={loading || !repoPath}>
      {loading ? 'Scanning...' : 'Scan Repository'}
    </button>
  </div>

  {#if error}
    <div class="error">{error}</div>
  {/if}

  <div class="visualization-container" use:handleResize>
    {#if layoutData}
      <GosperMap layout={layoutData} width={containerWidth} height={containerHeight} />
    {:else if loading}
      <div class="loading">
        <div class="spinner"></div>
        <p>Scanning repository...</p>
      </div>
    {:else}
      <div class="placeholder">
        <p>Select a repository folder and click "Scan Repository" to visualize its structure.</p>
        <p class="hint">The visualization shows files and folders as nested regions using a Gosper curve layout.</p>
      </div>
    {/if}
  </div>
</main>

<style>
  :global(body) {
    margin: 0;
    padding: 0;
    background: #0f172a;
    color: #e2e8f0;
    font-family: system-ui, -apple-system, sans-serif;
  }

  .app {
    display: flex;
    flex-direction: column;
    height: 100vh;
    overflow: hidden;
  }

  .header {
    padding: 16px 24px;
    background: #1e293b;
    border-bottom: 1px solid #334155;
  }

  .header h1 {
    margin: 0;
    font-size: 24px;
    font-weight: 700;
    color: #f1f5f9;
  }

  .subtitle {
    margin: 4px 0 0 0;
    font-size: 14px;
    color: #94a3b8;
  }

  .toolbar {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 12px 24px;
    background: #1e293b;
    border-bottom: 1px solid #334155;
    flex-wrap: wrap;
  }

  .path-selector {
    display: flex;
    flex: 1;
    min-width: 300px;
    gap: 8px;
  }

  .path-selector input {
    flex: 1;
    padding: 8px 12px;
    background: #0f172a;
    border: 1px solid #334155;
    border-radius: 6px;
    color: #e2e8f0;
    font-size: 14px;
  }

  .path-selector input::placeholder {
    color: #64748b;
  }

  .path-selector button {
    padding: 8px 16px;
    background: #334155;
    border: none;
    border-radius: 6px;
    color: #e2e8f0;
    font-size: 14px;
    cursor: pointer;
    white-space: nowrap;
  }

  .path-selector button:hover {
    background: #475569;
  }

  .checkbox-label {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 14px;
    color: #94a3b8;
    cursor: pointer;
    white-space: nowrap;
  }

  .checkbox-label input {
    width: 16px;
    height: 16px;
    accent-color: #3b82f6;
  }

  .scan-button {
    padding: 8px 20px;
    background: #3b82f6;
    border: none;
    border-radius: 6px;
    color: white;
    font-size: 14px;
    font-weight: 500;
    cursor: pointer;
    white-space: nowrap;
  }

  .scan-button:hover:not(:disabled) {
    background: #2563eb;
  }

  .scan-button:disabled {
    background: #475569;
    cursor: not-allowed;
  }

  .error {
    padding: 12px 24px;
    background: #7f1d1d;
    color: #fecaca;
    font-size: 14px;
  }

  .visualization-container {
    flex: 1;
    position: relative;
    overflow: hidden;
  }

  .loading,
  .placeholder {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    height: 100%;
    color: #94a3b8;
    text-align: center;
    padding: 24px;
  }

  .spinner {
    width: 48px;
    height: 48px;
    border: 4px solid #334155;
    border-top-color: #3b82f6;
    border-radius: 50%;
    animation: spin 1s linear infinite;
    margin-bottom: 16px;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .placeholder p {
    margin: 0 0 8px 0;
    font-size: 16px;
  }

  .placeholder .hint {
    font-size: 14px;
    color: #64748b;
  }
</style>
