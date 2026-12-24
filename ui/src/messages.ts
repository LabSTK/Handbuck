// The catalogue of messages: every sentence a person reads comes from here, so that a thing has
// one name everywhere. P04 gives it its full form; until then it holds what the first window says.

export const messages = {
  productName: 'Handbuck',
  noProjectIsOpen: 'No project is open.',
  projectTreeLabel: 'Project',
  openDocumentsLabel: 'Open documents',
  version: (version: string) => `Version ${version}`,
  versionIsLoading: 'Version …',
  coreDidNotAnswer: 'The core of Handbuck did not answer.',
} as const;
