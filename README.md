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
		- Counterfactual logprobs are always saved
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

### Binary releases

Compiled binaries can be found on the [releases page](https://github.com/transkatgirl/Tapestry-Loom/releases).

#### MacOS-specific instructions

Before using the app, you will need to run the following CLI command in the extracted folder:

```bash
xattr -d com.apple.quarantine tapestry*
```

Alternatively, you can [disable Gatekeeper](https://macreports.com/how-to-disable-gatekeeper-on-mac-and-enable-the-anywhere-option-for-installing-any-software/).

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

See [Getting Started](./Getting%20Started.md) for more information on how to use the application.

The rest of this README covers the usage of external tools which Tapestry Loom can interface with.

### Migrating weaves from other Loom implementations

See [migration-assistant](./migration-assistant/README.md) for more information on how to migrate weaves from other Loom implementations to Tapestry Loom.

### Recommended models

If you are new to working with LLM base models, here are some good first models to try:
- Mistral
	- [Mistral 7B v0.3](https://huggingface.co/mradermacher/Mistral-7B-v0.3-GGUF)
	- [Mixtral 8x7B v0.1](https://huggingface.co/mradermacher/Mixtral-8x7B-v0.1-GGUF)
	- [Mixtral 8x22B v0.1](https://huggingface.co/mradermacher/Mixtral-8x22B-v0.1-GGUF)
- Google
	- [Gemma 2 9B](https://huggingface.co/mradermacher/gemma-2-9b-GGUF)
	- [Gemma 2 27B](https://huggingface.co/mradermacher/gemma-2-27b-GGUF)
- Baidu
	- [Ernie 5.5 Flash Base](https://huggingface.co/zvnx/ERNIE-5.5-Flash-Base-GGUF)
- Arcee
	- [Trinity Nano Base Pre-Anneal](https://huggingface.co/mradermacher/Trinity-Nano-Base-Pre-Anneal-GGUF)
	- [Trinity Mini Base Pre-Anneal](https://huggingface.co/mradermacher/Trinity-Mini-Base-Pre-Anneal-GGUF)
	- [Trinity Large TrueBase](https://huggingface.co/mradermacher/Trinity-Large-TrueBase-GGUF)
- Deepseek
	- [DeepSeek V4 Flash Base](https://huggingface.co/zvnx/DeepSeek-V4-Flash-Base-GGUF)
		- Supports FIM
- Special-purpose
	- [Anon 1B](https://huggingface.co/scratchyone/anon-1b)
	- [Trinity Nano Base ROM Finetune](https://huggingface.co/bouncy72/trinity-nano-base-rom-gguf)
	- [Talkie 1930 13B Base](https://huggingface.co/mradermacher/talkie-1930-13b-base-hf-GGUF)

If you plan on using seriation, [EmbeddingGemma 2](https://huggingface.co/ggml-org/embeddinggemma-2-GGUF) is a good small embedding model.

### Inference Engines

[llama.cpp](https://github.com/ggml-org/llama.cpp)'s llama-server is recommended, as it has been confirmed to work properly with *all* of the features within Tapestry Loom (except [returning prompt logprobs](https://github.com/ggml-org/llama.cpp/pull/27537)).

[vLLM](https://vllm.ai) requires additional request arguments to work properly with Tapestry Loom:
- /v1/completions
	- `return_token_ids` = `true`
		- Optional; Allows reuse of output token IDs. However, (unlike llama.cpp) token IDs are only returned for the selected token, not for all top_logprobs.
		- Must be removed when using `echo` = `true`
- /v1/chat/completions
	- `continue_final_message` = `true`
	- `add_generation_prompt` = `false`

**Ollama should *not* be used** due to [bad sampling settings](https://docs.ollama.com/modelfile#valid-parameters-and-values) which [cannot be overridden in API requests](https://github.com/ollama/ollama/issues/11325), along with a lack of available base models.

KoboldCpp is not recommended due to a lack of request queuing and a poor implementation of logprobs (the number of requested logprobs is entirely ignored).

LM Studio is not recommended due to a history of past issues with base model inference.

See [llama-server.sh](./llama-server.sh) (and [embeddings-server.sh](./embeddings-server.sh) if you plan on using seriation) for the recommended CLI arguments for [llama-server](https://github.com/ggml-org/llama.cpp/tree/master/tools/server).

If you are running these scripts on the same device as Tapestry Loom, you do not need to explicitly specify an endpoint URL when filling out the built-in templates.

### Inference providers

Most inference providers support OpenAI-compatible clients and should work with minimal configuration.

However, every inference provider implements OpenAI compatibility in their own way, which may cause unexpected issues. Known issues with popular inference providers are listed below:

- OpenRouter
	- Logprobs are not supported, even if the underlying provider supports them
		- In addition, some providers on OpenRouter will return errors if `logprobs` is included as a request argument
- Featherless
	- Logprobs are not supported

### As a reference application

Tapestry Loom is a fully-featured, mostly-handwritten Loom implementation built upon [universal-weave](https://github.com/transkatgirl/universal-weave), and as such, can serve as a great example for how to build applications on top of universal-weave.

However, unlike universal-weave, Tapestry Loom is licensed under the AGPLv3. You **must** either license your derivative work under an AGPLv3-compatible license (recommended) *or* only use [tapestry-weave](./tapestry-weave/) as reference material.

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