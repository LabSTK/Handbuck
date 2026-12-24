<script lang="ts">
import { messages } from '../../messages';
import type { ShellState } from './state.svelte';

let { state }: { state: ShellState } = $props();
</script>

<div class="shell">
  <nav class="project-tree" aria-label={messages.projectTreeLabel}>
    <p class="empty">{messages.noProjectIsOpen}</p>
  </nav>
  <div class="workbench">
    <div class="tab-bar" role="tablist" aria-label={messages.openDocumentsLabel}></div>
    <main class="document-area">
      <h1>{messages.productName}</h1>
      <p data-role="version">{state.line}</p>
    </main>
  </div>
</div>
