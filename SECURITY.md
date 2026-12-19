# Security

## What the editor does with a save

A save is treated as data. The editor reads it, shows its values and writes it back, and nothing inside a save is ever run. It does not send saves anywhere, and the browser version works on the file in your own browser.

Before it overwrites a save, the editor reads the new file back to check it and keeps a copy of the old one.

## Reporting a problem

If you find a way a crafted save could crash the editor, make it write outside the save's own folder, or run something, please report it privately. Use [GitHub's private vulnerability reporting](https://github.com/Lucasifium/universal-save-editor/security/advisories/new) for this repository, and don't open a public issue for it.

Include the version, the platform and, if you can, a small file that shows it. I will reply as soon as I can and credit you in the release notes if you like.

Ordinary bugs, such as a save that opens wrongly, belong in a normal issue.

## Supported versions

Fixes go into the latest release.
