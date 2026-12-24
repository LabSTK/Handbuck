import { mount } from 'svelte';
import { messages } from '../../messages';
import type { Shell } from '../shell';
import ShellView from './Shell.svelte';
import { ShellState } from './state.svelte';

export function mountShell(target: HTMLElement): Shell {
  const state = new ShellState();
  mount(ShellView, { target, props: { state } });
  return {
    showVersion: (version) => {
      state.line = messages.version(version);
    },
    showCoreDidNotAnswer: () => {
      state.line = messages.coreDidNotAnswer;
    },
  };
}
