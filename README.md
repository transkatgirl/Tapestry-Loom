# Tapestry Loom

A power user focused interface for LLM base models, inspired by the designs of [loom](https://github.com/socketteer/loom), [loomsidian](https://github.com/cosmicoptima/loom), [exoloom](https://exoloom.io), [logitloom](https://github.com/vgel/logitloom), [bonsai (unreleased)](https://youtu.be/xDPKR271jas), [wool](https://github.com/lyramakesmusic/wool), and [mikupad](https://github.com/lmg-anon/mikupad). Can serve as a fully-featured reference application for [universal-weave](https://github.com/transkatgirl/universal-weave).

This is a work-in-progress rewrite; See the `main` branch for the stable version.

TODO: Write documentation

## Compiling from source

Requires the [Rust Programming Language](https://rust-lang.org/tools/install/) and a working C compiler to be installed.

```bash
git clone https://github.com/transkatgirl/Tapestry-Loom.git
cargo build --release --locked --workspace
```

Compiled binaries can be found in the ./target/release/ folder.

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
- Improved node & token modification tracking
- Improved text rendering & font loading
- Improved autoscroll behavior
- Improved keyboard shortcuts
- Reduced interaction latency
- Fixed generation bugs
- Fixed tokenization bugs
- Fixed seriation bugs
- Fixed UI bugs
- Fixed `migration-assistant` bugs
	- **It is strongly recommended that you re-run `migration-assistant` on any migrated weaves.**
- Updated `migration-assistant`
- Updated dependencies

## TODOs
- Update List view truncated items and node button actions to be fully DAG-aware
- Add document context menu
- Activate duplicates whenever original node was active
- Deduplicate editor diffs
- Improve node auto-expansion

### Post v0.14.0
- Test screen reader support
- Test egui MCP support
- Add llama.cpp-based inference engine
- Highlight hovered node path
	- Update textedit subview to show hover path
- Add streamer mode to settings
- Add next tab / previous tab shortcuts with https://github.com/rerun-io/egui_crates/pull/159
- Add setting to auto-apply textedit diff
- Add within-document search
- **Extensively review requested features list and update roadmap**
- Extensively review code comments and update roadmap
- Review newly released looms for inspiration