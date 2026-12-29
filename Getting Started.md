# Getting Started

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

#### Tree-based Looms

TODO

#### DAG-based Looms

### Using the Tree and \(Text\) Editor

### Using the Bookmarks subview

### Using the Canvas and Graph subviews

### Saving your weave to disk

## Advanced editor usage

In this section, we'll explore the power user features of Tapestry Loom.

### Subviews

#### Modifier-clicking

### Inference parameters

### Document metadata

### Keyboard shortcuts

### Debug logging

Running Tapestry Loom in a console window can provide you with additional debugging information and more detailed error messages (the error messages shown in the application are often shortened to be more legible on the limited screen space available).

Compiling Tapestry Loom from source code in debug mode (so, without the `--release` flag) will enable the following features:
- Trace-level logging (useful if you need to see the exact inputs/outputs of a model request).
- Displaying the application's storage directory at the bottom of the Settings view
- Additional assertions to catch invalid application states earlier

In addition, due to platform-specific limitations, debug mode is required to use console logging on Windows.

## Thank you

Thank you for using Tapestry Loom.

Tapestry Loom aims to advance what a Loom can be. If you have any ideas on how to improve it further, please let us know by [creating a discussion](https://github.com/transkatgirl/Tapestry-Loom/discussions) or [filing an issue](https://github.com/transkatgirl/Tapestry-Loom/issues).

Please [consider donating](https://github.com/sponsors/transkatgirl) to help fund further development. We want to keep Tapestry Loom free and open source for everybody forever, but **we can't do it without your help**.
