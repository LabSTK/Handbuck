import { describe, expect, it } from 'vitest';
import { messages } from './messages';

describe('the messages for a file that is no document', () => {
  // Protects T9 and the code `document_too_large`: the sentence names the file and both numbers.
  it('says how large the file is and how large a document may be', () => {
    expect(messages.documentTooLarge('notes/report.md', 62_914_560, 52_428_800)).toBe(
      'notes/report.md is 60 MB. Handbuck opens documents of up to 50 MB.',
    );
    // A file just over the limit is not said to be as large as the limit.
    expect(messages.documentTooLarge('a.md', 52_428_801, 52_428_800)).toBe(
      'a.md is 50.1 MB. Handbuck opens documents of up to 50 MB.',
    );
  });

  // Protects T9 and the code `not_a_text_document`: the sentence names the file.
  it('says that the file is not text', () => {
    expect(messages.notATextDocument('picture.md')).toBe('picture.md is not a text document.');
  });

  // Protects T9 and the code `nesting_too_deep`: the sentence carries the limit.
  it('says that a part is shown as its source, with the limit', () => {
    expect(messages.nestedTooDeep(100)).toBe(
      'This part is nested more than 100 levels deep. It is shown as its source.',
    );
  });
});
