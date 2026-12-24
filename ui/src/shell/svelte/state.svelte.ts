import { messages } from '../../messages';

export class ShellState {
  line: string = $state(messages.versionIsLoading);
}
