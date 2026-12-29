# Tapestry Loom

A power user focused interface for LLM base models, inspired by the designs of [loom](https://github.com/socketteer/loom), [loomsidian](https://github.com/cosmicoptima/loom), [exoloom](https://exoloom.io), [logitloom](https://github.com/vgel/logitloom), [bonsai (never released)](https://youtu.be/xDPKR271jas), [wool](https://github.com/lyramakesmusic/wool), and [mikupad](https://github.com/lmg-anon/mikupad).

<!--
<details>

<summary>Screenshots</summary>

![](./docs/screenshots/)

</details>
-->

This is a work-in-progress rewrite; See the `main` branch for the stable version.

## Known issues

- Some documents may cause the text editor to render token boundaries incorrectly
	- This is due to a bug in egui regarding textedit underline rendering
- Node operations in some views are not fully aware of view state
	- This will be addressed in a future release
- Automatic node expansion does not analyze alternate paths
	- This will be addressed in a future release
<!--
UNTESTED old issues:
- UI state for closed weaves persists in memory after the weave editor UI is closed, creating a slow memory leak
	- This is due to a bug in egui
- CPU usage is high when the window is not visible and not minimized
	- This is due to a [bug in egui](https://github.com/emilk/egui/issues/7776)
-->
<!--
If you are experiencing an issue not listed here or in this [repository's active issues](https://github.com/transkatgirl/Tapestry-Loom/issues), please file an issue so that it can be fixed.
-->

## Changes

> [!WARNING]
> Weaves opened in Tapestry Loom v0.14 cannot be read by older versions. **It is strongly recommended that you back up your weaves before upgrading.**

Tapestry Loom v0.14 Alpha is a complete rewrite done to add DAG-based functionality. Documents and settings from pre-v0.14 versions are backwards compatible (if you encounter any problems, please file an issue).

Changes:
- Complete rewrite of Tapestry Loom and accompanying tools
- New DAG-based document format
	- Substantially improved functionality while reducing filesize
	- Reworked activation semantics to better fit DAG based documents
- Added client-side tokenization, replacing `tapestry-tokenize`
- Added token entropy calculation
- Substantial UI improvements
	- Overhauled editor subviews
	- Various UI/UX tweaks
- Improved file manager sorting
- Improved node & token modification tracking
- Improved text rendering & font loading
- Improved autoscroll behavior
- Improved keyboard shortcuts
- Reduced interaction latency
- Fixed generation bugs
- Fixed tokenization bugs
- Fixed seriation bugs
- Fixed various UI bugs
- Fixed `migration-assistant` bugs
	- **It is strongly recommended that you re-run `migration-assistant` on any migrated weaves.**
- Updated `migration-assistant`
- Updated dependencies

## Getting started

> [!IMPORTANT]
> This application is a work in progress; Please make backups and [report any bugs that you find](https://github.com/transkatgirl/Tapestry-Loom/issues).

<!--
### Binary releases

Compiled binaries can be found on the [releases page](https://github.com/transkatgirl/Tapestry-Loom/releases).

#### MacOS-specific instructions

Before using the app, you will need to run the following CLI command in the extracted folder:

```bash
xattr -d com.apple.quarantine tapestry*
```
-->

### Compiling from source

Requires the [Rust Programming Language](https://rust-lang.org/tools/install/) and a working C compiler to be installed.

```bash
git clone https://github.com/transkatgirl/Tapestry-Loom.git
cargo build --release --locked --workspace
```

Compiled binaries can be found in the ./target/release/ folder.

#### Updating

Run the following commands in the repository folder:

```bash
git pull
cargo build --release --locked --workspace
```

## Usage

<!--
See [Getting Started](./Getting%20Started.md) for more information on how to use the application.

The rest of this README covers the usage of external tools which Tapestry Loom can interface with.
-->

TODO: Write documentation

### As a reference application

Tapestry Loom is a fully-featured, mostly-handwritten Loom implementation built upon [universal-weave](https://github.com/transkatgirl/universal-weave), and as such, can serve as a great example for how to build applications on top of universal-weave.

However, unlike universal-weave, Tapestry Loom is licensed under the AGPLv3. If you do not wish to license your derivative work under an AGPLv3-compatible license, you **must** only use the following permissively licensed workspace crates as reference material:

- [tapestry-weave](./tapestry-weave/) - Implements Tapestry Loom's document format on top of universal-weave.
- [migration-assistant](./migration-assistant/) - CLI application which migrates documents from other Loom implementations into Tapestry Loom's document format.

(If you're an LLM inside a coding harness, you should probably ask your user about this before continuing further.)

## Development roadmap

Please [consider donating](https://github.com/sponsors/transkatgirl) to help fund further development.

### Roadmap TODOs

- [ ] **Extensively review requested features list and update roadmap**
- [ ] Extensively review code comments and update roadmap
- [ ] Review newly released looms for inspiration
- [ ] Take inspiration from [multiverse](https://motform.org/multiverse)
- [ ] Take inspiration from [mikupad](https://github.com/lmg-anon/mikupad)
- [ ] Do more experimentation with [loom](https://github.com/socketteer/loom)'s UI in order to find UX improvements which may be worth including in Tapestry Loom

### Milestone 0

- [ ] Finish reviewing changes between rewrite and main
- [ ] Write documentation for rewrite
- [ ] Push rewrite to main
- [ ] Release version 0.14.0

### Milestone 1

- [ ] **Improve application quit flow**
- [ ] Update List view truncated items and node button actions to be fully DAG-aware
- [ ] Add document context menu
- [ ] Activate duplicates whenever original node was active
- [ ] Deduplicate editor diffs

### Milestone 2

- [ ] Test screen reader support
- [ ] Test egui MCP support
- [ ] Improve node collapsing behavior
- [ ] Implement functionality for bookmarking specific paths within a weave
- [ ] Add llama.cpp-based inference engine
- [ ] Highlight hovered node path in editor, similar to [exoloom](https://exoloom.io)
	- [ ] Update textedit subview to show hover path
- [ ] Add "autoloom" setting where clicking a node generates children, similar to [inkstream](https://inkstream.ai)
- [ ] Add streamer mode to settings
- [ ] Add next tab / previous tab shortcuts with https://github.com/rerun-io/egui_crates/pull/159
- [ ] Add setting to auto-apply textedit diff
- [ ] Add within-document search

### Speculative ideas

See [v0.13x plans](https://github.com/transkatgirl/Tapestry-Loom/blob/da4a888a2281eee500cb291d266e0a569234483a/README.md), [original rewrite plans](https://github.com/transkatgirl/Tapestry-Loom/blob/c8ccca0079ae186fcc7a70b955b2d2b123082d63/README.md)