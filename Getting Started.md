# Getting Started

You may find it easier to follow along using the [example weaves](./docs/example-weaves/).

> [!IMPORTANT]
> Documentation for Tapestry Loom v0.14 is incomplete. In the meantime, you can view [v0.13's Getting Started document](https://github.com/transkatgirl/Tapestry-Loom/blob/87ae735ef4e6b9c2a5214902decbf13cbb5c3216/Getting%20Started.md).

Tapestry Loom is built around views and subviews.

There are three types of views: Files (file manager), Settings (application-wide), and editors. Unlike the other two views, editors contain multiple subviews and you can have an arbitrary number of editors open.

Editors can either be temporary, or they can be backed by a `.tapestry` file on disk. When an editor is backed by a file on disk, changes will be automatically saved.

## Adding a model in Settings

Before we can begin using Tapestry Loom, we'll need to add our first model:

1. Open the Settings view and go to the Inference section.
2. Click on the "Choose template..." dropdown and choose the appropriate inference template for your endpoint.
3. Fill out the relevant fields in the template and then click "Add model" to add the model to the model list.

Once the model has been added, you can modify it further. Adding a custom label and label color is usually a good idea.

Finally, make sure that your model's configuration looks correct before proceeding.

### Setting your model as default

Scroll down in the Settings view until you find the "Editor inference defaults" section. This setting allows you to change the default inference parameters used in new editors.

You can add your model to the default inference parameters by clicking the "Choose model..." dropdown and selecting your newly added model. Once the model has been added, adjust the inference parameters based on your personal preferences.

## Editor basics

Documents in Tapestry Loom are called weaves. In this section, we'll use the model we added earlier to write our first weave and then save it to disk.

### Adjusting inference parameters

Before we start weaving, let's make sure our inference parameters are correct.

The weave editor is split into multiple subviews, with inference parameters being located in the Menu subview.

Once the Menu subview is visible, review the inference parameters being used and adjust them based on your personal preferences. You can even use multiple models for inference at the same time, but you'll always need at least one model selected for inference to succeed.

Keep in mind that this subview's state is not persistent; Every time you open a weave, these parameters will initially be set to the defaults specified in settings.

Now that our inference parameters are correct, let's start learning how to use a Loom.

### How a Loom works

> Recommended reading: [A summary of Simulators](https://www.astralcodexten.com/p/janus-simulators), [Language models are multiverse generators](https://generative.ink/posts/language-models-are-multiverse-generators/), [Loom: interface to the multiverse](https://generative.ink/posts/loom-interface-to-the-multiverse/)
> See also: [Cyborgism wiki](https://cyborgism.wiki)

Tapestry Loom is an implementation of a multiversal graph-based interface called a Loom.

For those who have never used a Loom or a base model before, we'll start by explaining the common [tree](https://en.wikipedia.org/wiki/Tree_(abstract_data_type))-based Loom, before moving on to the more advanced [DAG](https://en.wikipedia.org/wiki/Directed_acyclic_graph)-based design that Tapestry Loom uses.

<details>
<summary>What is a base model?</summary>

At a very high level, Large Language Models are trained in multiple steps:

1. "Pre-training", where the model is trained to predict the next token of text (where a token is generally a word or word fragment). LLMs are generally pretrained on a large amount of text, usually originating from webpages.
2. "Post-training", where the pretrained model undergoes task-specific training. In most major LLMs, this involves training the model to take on an "Assistant" persona.

(In addition, "mid-training" is a new step which is becoming increasingly common. This step is similar to pretraining, but instead of a varied dataset, the model is trained on a smaller, less varied dataset which helps the model transition between pretraining and posttraining.)

For our purposes, a base model is a LLM which has *only* undergone pretraining and acts as a pure text predictor.

However, as posttrained LLMs have become increasingly popular, the term "base model" often takes on other meanings in some contexts. Midtrained or posttrained models are often referred to as "base" models, despite being substantially worse at general-purpose next-token-prediction tasks.
</details>

#### Tree-based Looms

Here's how you'd generally use a tree-based Loom with a base model:

1. You start with a snippet of text that you would like the model to complete. This makes up the "root" node of the tree.
2. The model generates multiple possible completions ("child" nodes) from this node, and you select whichever completion you prefer the most.
	- If you don't like any of the completions, you can add a handwritten child node.
3. You generate further completions from the selected node, and the cycle repeats.

Through this process, you slowly build out a tree of possibilities, with your selected node determining the document's current text.

#### DAG-based Looms

Tree-based Looms have one major limitation: They cannot cleanly represent edits to past nodes, such as those done by the user, a FIM base model (such as Deepseek V3 or newer), or Masked Language Models (such as BERT).

Most Loom implementations work around this by either allowing node contents to be edited or by allowing nodes to contain textual diffs (similar to Git). However, this limitation can be avoided entirely by representing the document as a Directed Acyclic Graph.

Here's how a DAG-based Loom differs from a tree-based Loom:
- Instead of a single active node, the document's current text is determined based on the active *path* through the document.
- Nodes can have multiple parents, allowing there to be multiple options which can be taken without changing the end of a path.
	- Connections between nodes cannot create cycles.

This may sound complex, but experiencing it hands-on makes it easier to grasp.

### Using the Canvas and \(Text\) Editor subviews

### Using the Tree subview

### Using the Bookmarks subview

### Saving your weave to disk

## Advanced usage

In this section, we'll explore the power user features of Tapestry Loom.

### Subviews

### Modifier actions

### Inference parameters

### Document metadata

### Keyboard shortcuts

### Client-side tokenization

### Debug logging

Running Tapestry Loom in a console window can provide you with additional debugging information and more detailed error messages.

Compiling Tapestry Loom from source code in debug mode (without the `--release` flag) will enable the following:
- Trace-level logging (useful if you need to see the exact inputs/outputs of a model request).
- Displaying the application's storage directory at the bottom of the Settings view
- Additional assertions to catch invalid application states earlier

In addition, if you are on Windows, debug mode is required to use console logging.

## Thank you

Thank you for using Tapestry Loom.

Tapestry Loom aims to advance what a Loom can be. If you have any ideas on how to improve it further, please let us know by [creating a discussion](https://github.com/transkatgirl/Tapestry-Loom/discussions) or [filing an issue](https://github.com/transkatgirl/Tapestry-Loom/issues).

Please [consider donating](https://github.com/sponsors/transkatgirl) to help fund further development. We want to keep Tapestry Loom free and open source for everybody forever, but **we can't do it without your help**.
