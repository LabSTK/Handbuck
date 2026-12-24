import { render } from 'preact';
import { messages } from '../../messages';
import type { Shell } from '../shell';

function ShellView({ line }: { line: string }) {
  return (
    <div class="shell">
      <nav class="project-tree" aria-label={messages.projectTreeLabel}>
        <p class="empty">{messages.noProjectIsOpen}</p>
      </nav>
      <div class="workbench">
        <div class="tab-bar" role="tablist" aria-label={messages.openDocumentsLabel} />
        <main class="document-area">
          <h1>{messages.productName}</h1>
          <p data-role="version">{line}</p>
        </main>
      </div>
    </div>
  );
}

export function mountShell(target: HTMLElement): Shell {
  const show = (line: string) => render(<ShellView line={line} />, target);
  show(messages.versionIsLoading);
  return {
    showVersion: (version) => show(messages.version(version)),
    showCoreDidNotAnswer: () => show(messages.coreDidNotAnswer),
  };
}
