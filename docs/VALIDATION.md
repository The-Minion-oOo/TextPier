# Validation

This page records how I check TextPier and what those checks do and don't
cover. CI results are CI results; I never describe them as checks on a real
PC with a paired phone.

## Automated checks

On every push and pull request, CI on Windows runs rustfmt, Clippy with
warnings denied, the Rust tests, the documentation link check and the writing
style check. The tests cover the in-app URL allowlist: allowed hosts, lookalike
hosts and rejected schemes. The release workflow builds the MSI and NSIS
installers from the tagged commit.

These checks don't open the app, load Google's page or pair a phone.

## Manual checks before a release

I install the release's installer on my PC and check:

- the signed-out pairing page loads in the TextPier window;
- after pairing my phone, the session survives closing and reopening the app;
- a second launch focuses the existing window instead of opening another;
- an external HTTPS link opens in my default browser;
- a link that opens a new window stays in TextPier only for allowed Google
  pages;
- uninstalling removes the app, and deleting the app data folder removes the
  pairing.

Screenshots for reports use the signed-out pairing screen with the QR code
hidden, or made-up data.

## Current state

There is no release yet. I've built the installers locally, but I haven't run
the manual checks above on an installed build.

## Known limits

- TextPier depends on Google's web page. If Google changes it, sign-in or
  pairing can break until I update the allowlist.
- Early installers are unsigned, so Windows SmartScreen warns on first run.
