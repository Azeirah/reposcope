<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';
  import { onMount } from 'svelte';
  import GosperMapGL from '$lib/GosperMapGL.svelte';
  import { computeLayout } from '$lib/layout';
  import type { TreeNode, LayoutNode, RecentFolder } from '$lib/types';

  let repoPath = $state('');
  let loading = $state(false);
  let error = $state('');
  let treeData: TreeNode | null = $state(null);
  let layoutData: LayoutNode | null = $state(null);
  let stats = $state({ leaves: 0, depth: 0 });
  let recentFolders: RecentFolder[] = $state([]);

  // Viewport dimensions
  let containerWidth = $state(800);
  let containerHeight = $state(600);

  onMount(async () => {
    await loadRecentFolders();
  });

  async function loadRecentFolders() {
    try {
      recentFolders = await invoke<RecentFolder[]>('get_recent_folders', { limit: 10 });
    } catch (e) {
      console.error('Failed to load recent folders:', e);
    }
  }

  async function selectFolder() {
    const selected = await open({
      directory: true,
      multiple: false,
      title: 'Select Repository Folder',
    });

    if (selected) {
      repoPath = selected as string;
      await scanRepository();
    }
  }

  async function openRecentFolder(path: string) {
    repoPath = path;
    await scanRepository();
  }

  async function removeRecentFolder(path: string, event: MouseEvent) {
    event.stopPropagation();
    try {
      await invoke('remove_recent_folder', { path });
      await loadRecentFolders();
    } catch (e) {
      console.error('Failed to remove recent folder:', e);
    }
  }

  function countLeaves(node: TreeNode): number {
    if (node.children.length === 0) return 1;
    return node.children.reduce((sum, c) => sum + countLeaves(c), 0);
  }

  function getDepth(node: TreeNode): number {
    if (node.children.length === 0) return 0;
    return 1 + Math.max(...node.children.map(getDepth));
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
      // Add to recent folders
      await invoke('add_recent_folder', { path: repoPath });
      await loadRecentFolders();

      const result = await invoke<TreeNode>('scan_repository', {
        path: repoPath,
        includeAst: true,
      });

      treeData = result;
      stats = { leaves: countLeaves(result), depth: getDepth(result) };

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
      <button onclick={selectFolder} disabled={loading}>
        {loading ? 'Scanning...' : 'Browse'}
      </button>
    </div>

    {#if layoutData}
      <div class="stats">
        <span>{stats.leaves} files</span>
        <span class="separator">|</span>
        <span>depth {stats.depth}</span>
      </div>
    {/if}
  </div>

  {#if error}
    <div class="error">{error}</div>
  {/if}

  <div class="visualization-container" use:handleResize>
    {#if layoutData}
      <GosperMapGL layout={layoutData} width={containerWidth} height={containerHeight} />
    {:else if loading}
      <div class="loading">
        <div class="spinner"></div>
        <p>Scanning repository...</p>
      </div>
    {:else}
      <div class="placeholder">
        <p>Select a repository folder to visualize its structure.</p>
        <p class="hint">The visualization shows files and folders as nested regions using a Gosper curve layout.</p>

        {#if recentFolders.length > 0}
          <div class="recent-folders">
            <h3>Recent Folders</h3>
            <ul>
              {#each recentFolders as folder (folder.id)}
                <li>
                  <button class="recent-folder-btn" onclick={() => openRecentFolder(folder.path)}>
                    <span class="folder-name">{folder.name}</span>
                    <span class="folder-path">{folder.path}</span>
                  </button>
                  <button
                    class="remove-btn"
                    onclick={(e) => removeRecentFolder(folder.path, e)}
                    title="Remove from recent"
                  >
                    &times;
                  </button>
                </li>
              {/each}
            </ul>
          </div>
        {/if}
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
    padding: 12px 24px;
    background: #1e293b;
    border-bottom: 1px solid #334155;
  }

  .header h1 {
    margin: 0;
    font-size: 20px;
    font-weight: 700;
    color: #f1f5f9;
  }

  .subtitle {
    margin: 2px 0 0 0;
    font-size: 12px;
    color: #94a3b8;
  }

  .toolbar {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 10px 24px;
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

  .path-selector button:hover:not(:disabled) {
    background: #2563eb;
  }

  .path-selector button:disabled {
    background: #475569;
    cursor: not-allowed;
  }

  .stats {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    color: #94a3b8;
  }

  .stats .separator {
    color: #475569;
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

  .recent-folders {
    margin-top: 32px;
    width: 100%;
    max-width: 500px;
  }

  .recent-folders h3 {
    margin: 0 0 12px 0;
    font-size: 14px;
    font-weight: 600;
    color: #94a3b8;
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }

  .recent-folders ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .recent-folders li {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 4px;
  }

  .recent-folder-btn {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    padding: 10px 14px;
    background: #1e293b;
    border: 1px solid #334155;
    border-radius: 6px;
    cursor: pointer;
    text-align: left;
    transition: background-color 0.15s, border-color 0.15s;
  }

  .recent-folder-btn:hover {
    background: #334155;
    border-color: #475569;
  }

  .folder-name {
    font-size: 14px;
    font-weight: 500;
    color: #e2e8f0;
  }

  .folder-path {
    font-size: 12px;
    color: #64748b;
    word-break: break-all;
  }

  .remove-btn {
    width: 28px;
    height: 28px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: transparent;
    border: 1px solid transparent;
    border-radius: 4px;
    color: #64748b;
    font-size: 18px;
    cursor: pointer;
    transition: background-color 0.15s, color 0.15s;
  }

  .remove-btn:hover {
    background: #7f1d1d;
    color: #fecaca;
  }
</style>
