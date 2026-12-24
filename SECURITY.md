# Security

Handbuck works on a person's own documents and opens documents that other people wrote. What it
must never do is listed in [docs/trust.md](docs/trust.md), with what is and is not built yet, and
with what it does not protect against.

## Reporting a problem

Please report a security problem privately, not in a public issue: use "Report a vulnerability" on
the Security tab of this repository on GitHub. Say what you did, what happened, and on which
system. A document that shows the problem helps most; send it only if you are free to share it.

You will get an answer, and the fix will name you if you wish.

## What counts

- A document that makes Handbuck run code, load something from the network without being asked,
  or show content the allowed list should have removed.
- Anything that makes Handbuck change, lose or overwrite a file's content that nobody edited.
- Anything that makes Handbuck write outside the project folder and its own data folder.
- A file that makes Handbuck crash, hang or use memory without limit.

## What does not

- A flaw in the system's web view, in the Markdown parser or in another dependency. Report those
  to their authors; tell us too if a newer version fixes it and Handbuck still ships the old one.
- The limits [docs/trust.md](docs/trust.md) states under "What is not protected".

## Versions

Handbuck is at `0.x`. Only the latest version is fixed.
