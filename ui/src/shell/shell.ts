/** What `main.ts` asks of the shell, whichever framework draws it. */
export interface Shell {
  showVersion(version: string): void;
  showCoreDidNotAnswer(): void;
}
