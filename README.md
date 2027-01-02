# Tapestry Loom

A power user focused interface for LLM base models, inspired by the designs of [loom](https://github.com/socketteer/loom), [loomsidian](https://github.com/cosmicoptima/loom), [exoloom](https://exoloom.io), [logitloom](https://github.com/vgel/logitloom), [bonsai (never released)](https://youtu.be/xDPKR271jas), [wool](https://github.com/lyramakesmusic/wool), and [mikupad](https://github.com/lmg-anon/mikupad).

<details>
<summary>Screenshots</summary>

![](./docs/screenshots/canvas+edit.png)
![](./docs/screenshots/graph+edit.png)
![](./docs/screenshots/tree+edit+menu.png)
![](./docs/screenshots/inference-settings.png)

</details>

## Known issues

- (Windows & Linux only) Older vulkan drivers may cause the application to crash on startup
	- This is an [upstream bug](https://github.com/gfx-rs/wgpu/pull/10124) that will be fixed in a future release
	- Temporary workaround: Launch with `WGPU_BACKEND=gl ./tapestry-loom` (`$env:WGPU_BACKEND="gl"; .\tapestry-loom.exe` on Windows)
- The Editor subview always inserts user text before empty nodes
	- This will be addressed in a future release
- Node operations in some views are not fully aware of view state
	- This will be addressed in a future release
- Automatic node expansion does not analyze alternate paths
	- This will be addressed in a future release

If you are experiencing an issue not listed here or in this [repository's active issues](https://github.com/transkatgirl/Tapestry-Loom/issues), please file an issue so that it can be fixed.

## Getting started

> [!IMPORTANT]
> This application is a work in progress; Please make backups and [report any bugs that you find](https://github.com/transkatgirl/Tapestry-Loom/issues).

### Binary releases

Compiled binaries can be found on the [releases page](https://github.com/transkatgirl/Tapestry-Loom/releases).

<details>
<summary>Windows-specific instructions</summary>

If Tapestry Loom fails to start with the error "The code execution cannot proceed because VCRUNTIME\[...\].dll was not found.", you will need to install the latest [Microsoft Visual C++ Redistributable](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist?view=msvc-180#latest-supported-redistributable-version).

</details>

<details>
<summary>MacOS-specific instructions</summary>

By default, macOS prevents unsigned software from being run by the user.

Before you can start Tapestry Loom, you will need to either:

1. Remove the quarantine attribute from the downloaded files by running `xattr -d com.apple.quarantine tapestry*` in the extracted folder. You will need to do this every time you download a new release.
2. [Disable Gatekeeper](https://macreports.com/how-to-disable-gatekeeper-on-mac-and-enable-the-anywhere-option-for-installing-any-software/), allowing unsigned software to be run without workarounds.

</details>

### Compiling from source

Requires the [Rust Programming Language](https://rust-lang.org/tools/install/) and a working C compiler to be installed.

```bash
git clone https://github.com/transkatgirl/Tapestry-Loom.git
cargo build --release --locked --workspace
```

Compiled binaries can be found in the ./target/release/ folder.

#### Installing

```bash
cargo install --locked --path .
cargo install --locked --path ./migration-assistant
```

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

**Ollama should *never* be used** due to [bad sampling settings](https://docs.ollama.com/modelfile#valid-parameters-and-values) which [cannot be overridden in API requests](https://github.com/ollama/ollama/issues/11325), along with a lack of available base models.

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

### Speculative ideas (WIP)

- [ ] Replace the tree view's current layout with a [DAG minimap](https://x.com/hamiltonulmer/status/2106094807424864585)
	- Removing use of egui CollapsingState also reduces memory usage
- [ ] Add edge metadata
- [ ] Allow creating/deleting edges

See [v0.13x plans](https://github.com/transkatgirl/Tapestry-Loom/blob/da4a888a2281eee500cb291d266e0a569234483a/README.md), [original rewrite plans](https://github.com/transkatgirl/Tapestry-Loom/blob/c8ccca0079ae186fcc7a70b955b2d2b123082d63/README.md)