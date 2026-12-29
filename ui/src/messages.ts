// The catalogue of messages: every sentence a person reads comes from here, so that a thing has
// one name everywhere. P04 gives it its full form; until then it holds what the first window says.

/**
 * A number of bytes in megabytes, with at most one decimal. A size is rounded up and a limit
 * down, so that a file over the limit is never said to be as large as the limit.
 */
function megabytes(bytes: number, round: 'up' | 'down'): string {
  const tenths = (bytes / (1024 * 1024)) * 10;
  return String((round === 'up' ? Math.ceil(tenths) : Math.floor(tenths)) / 10);
}

export const messages = {
  productName: 'Handbuck',
  noProjectIsOpen: 'No project is open.',
  projectTreeLabel: 'Project',
  openDocumentsLabel: 'Open documents',
  version: (version: string) => `Version ${version}`,
  versionIsLoading: 'Version …',
  coreDidNotAnswer: 'The core of Handbuck did not answer.',
  // What the core's codes for a file that is no document become (docs/spec/document-model.md).
  // A sentence names the file and never shows what is in it.
  documentTooLarge: (name: string, size: number, limit: number) =>
    `${name} is ${megabytes(size, 'up')} MB. Handbuck opens documents of up to ${megabytes(limit, 'down')} MB.`,
  notATextDocument: (name: string) => `${name} is not a text document.`,
  nestedTooDeep: (limit: number) => `This part is nested more than ${limit} levels deep. It is shown as its source.`,
} as const;
