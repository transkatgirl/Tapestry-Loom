use eframe::egui::{Context, Id, ScrollArea, Ui, WidgetText, collapsing_header::CollapsingState};
use flagset::FlagSet;
use tapestry_weave::{
    ShortId, TapestryNode,
    universal_weave::{BookmarkableWeave, Weave},
    weave::wrappers::LoggedTapestryWeave,
};
use ulid::Ulid;

use crate::{
    common::{
        ui::{label_separator, listing, with_context_menu},
        view::View,
    },
    editor::{
        EditorShared,
        shared::ui::{AutoscrollData, ButtonFlags, DocumentContextFlags, LabelOptions, WeaveUi},
    },
};

pub const LABEL_SEPARATOR_OPACITY: f32 = 0.35;

#[derive(Default, Debug)]
pub struct TreeListView {}

impl TreeListView {
    #[allow(clippy::too_many_arguments)]
    fn render_row(
        &mut self,
        weave: &mut LoggedTapestryWeave,
        nodes: impl Iterator<Item = ShortId>,
        ui: &mut Ui,
        shared: &mut WeaveUi,
        autoscroll: Option<AutoscrollData>,
        editor_id: Ulid,
        indent_level: usize,
        parent: Option<ShortId>,
    ) {
        let indent = ui.spacing().icon_width + ui.spacing().icon_spacing;

        for (index, node) in nodes.enumerate() {
            if let Some(node) = weave.get(&node).cloned() {
                if indent_level != 0 || index != 0 {
                    label_separator(ui, LABEL_SEPARATOR_OPACITY);
                }

                if let Some(parent) = parent
                    && node.from.len() > 1
                    && weave.get_primary_parent(&node.id) != Some(parent)
                {
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(ui.spacing().icon_width + ui.spacing().icon_spacing);
                        shared.horizontal_omitted_node_label(
                            weave,
                            node.id,
                            ui,
                            "\u{E852} Child",
                            node.active,
                        );
                    });
                    continue;
                }

                let id = Id::unique((editor_id.0, node.id));
                let is_open = shared.is_open(&node.id);
                let mut collapsing = CollapsingState::load_with_default_open(ui.ctx(), id, is_open);
                collapsing.set_open(is_open);

                let mut render_label = |ui: &mut Ui| {
                    ui.horizontal_wrapped(|ui| {
                        if node.to.is_empty() {
                            ui.add_space(indent);
                        }

                        shared.horizontal_node_label(
                            weave,
                            &node,
                            ui,
                            &LabelOptions {
                                buttons: if indent_level == 0 && index == 0 && !node.from.is_empty()
                                {
                                    ButtonFlags::Hoist
                                        | ButtonFlags::Merge
                                        | ButtonFlags::Generate
                                        | ButtonFlags::Add
                                        | ButtonFlags::Bookmark
                                        | ButtonFlags::Delete
                                } else {
                                    ButtonFlags::Merge
                                        | ButtonFlags::Generate
                                        | ButtonFlags::Add
                                        | ButtonFlags::Bookmark
                                        | ButtonFlags::Delete
                                },
                                collapsing: !node.to.is_empty(),
                                show_info: true,
                                autoscroll,
                            },
                            false,
                        );
                    });
                };
                let render_omitted_parents =
                    |ui: &mut Ui,
                     weave: &mut LoggedTapestryWeave,
                     shared: &mut WeaveUi,
                     in_body: bool| {
                        if node.from.len() > 1 {
                            let indent = if in_body {
                                indent
                            } else {
                                indent + ui.spacing().indent
                            };

                            label_separator(ui, LABEL_SEPARATOR_OPACITY);

                            for omitted_parent in
                                node.from.iter().copied().filter(|id| Some(*id) != parent)
                            {
                                ui.horizontal_wrapped(|ui| {
                                    ui.add_space(indent);
                                    shared.horizontal_omitted_node_label(
                                        weave,
                                        omitted_parent,
                                        ui,
                                        "\u{E852} Parent",
                                        node.active,
                                    );
                                });
                            }
                        }
                    };

                if node.to.is_empty() {
                    render_label(ui);
                    render_omitted_parents(ui, weave, shared, false);
                } else {
                    let collapsing_response = collapsing
                        .show_header(ui, |ui| {
                            render_label(ui);
                        })
                        .body(|ui| {
                            if indent_level > 3 && ui.available_size_before_wrap().x < 250.0 {
                                label_separator(ui, LABEL_SEPARATOR_OPACITY);

                                ui.horizontal_wrapped(|ui| {
                                    ui.add_space(
                                        ui.spacing().icon_width + ui.spacing().icon_spacing,
                                    );
                                    let id = node
                                        .to
                                        .iter()
                                        .copied()
                                        .find(|child| {
                                            weave.get_primary_parent(child) == Some(node.id)
                                        })
                                        .unwrap_or(node.id);
                                    shared.horizontal_omitted_node_label(
                                        weave,
                                        id,
                                        ui,
                                        "\u{E04A} Show more",
                                        false,
                                    );
                                });
                            } else {
                                let nodes: Vec<ShortId> = node.to.iter().copied().collect();

                                self.render_row(
                                    weave,
                                    nodes.into_iter(),
                                    ui,
                                    shared,
                                    autoscroll,
                                    editor_id,
                                    indent_level + 1,
                                    Some(node.id),
                                );
                            }

                            render_omitted_parents(ui, weave, shared, true);
                        });

                    if collapsing_response.0.clicked() {
                        shared.set_open(
                            node.id,
                            CollapsingState::load_with_default_open(ui.ctx(), id, is_open)
                                .is_open(),
                        );
                    }
                }
            }
        }
    }
}

impl View<EditorShared> for TreeListView {
    fn title(&self, _shared: &EditorShared) -> WidgetText {
        WidgetText::Text("\u{E408} Tree".to_string())
    }
    fn logic(&mut self, _shared: &mut EditorShared, _force_close: impl FnOnce(), _ctx: &Context) {}
    fn ui(&mut self, shared: &mut EditorShared, ui: &mut Ui) {
        let Some(weave) = &mut shared.weave else {
            return;
        };

        ScrollArea::vertical()
            .auto_shrink(false)
            .animated(false)
            .show(ui, |ui| {
                listing(ui, |ui| {
                    let autoscroll = shared.ui.calculate_autoscroll(ui);

                    let hoisted_root = shared.ui.cursor.and_then(|cursor| {
                        let parent = weave.get_primary_parent(&cursor)?;

                        let target = if weave.get_children(&cursor)?.is_empty() {
                            weave.get_primary_parent(&parent)?
                        } else {
                            parent
                        };

                        (!weave.roots().contains(&target)).then_some(target)
                    });

                    if weave.roots().is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            shared.ui.horizontal_empty_document_label(weave, ui);
                        });
                    } else {
                        let roots = match hoisted_root {
                            Some(root) => vec![root],
                            None => weave.roots().iter().copied().collect(),
                        };

                        self.render_row(
                            weave,
                            roots.into_iter(),
                            ui,
                            &mut shared.ui,
                            autoscroll,
                            shared.id,
                            0,
                            None,
                        );
                    }

                    with_context_menu(
                        ui,
                        |ui| {
                            ui.take_available_space();
                        },
                        |ui| {
                            shared.ui.document_context_menu(
                                weave,
                                ui,
                                if hoisted_root.is_some() {
                                    FlagSet::empty()
                                } else {
                                    DocumentContextFlags::Roots.into()
                                },
                            );
                        },
                    );
                });
            });
    }
}

#[derive(Default, Debug)]
pub struct ListView {}

impl ListView {
    fn render_item(
        &mut self,
        weave: &mut LoggedTapestryWeave,
        node: &TapestryNode,
        ui: &mut Ui,
        shared: &mut WeaveUi,
        autoscroll: Option<AutoscrollData>,
        is_start: bool,
    ) {
        if !is_start {
            label_separator(ui, LABEL_SEPARATOR_OPACITY);
        }

        ui.horizontal_wrapped(|ui| {
            ui.add_space(ui.spacing().icon_spacing);
            shared.horizontal_node_label(
                weave,
                node,
                ui,
                &LabelOptions {
                    buttons: ButtonFlags::Merge
                        | ButtonFlags::Generate
                        | ButtonFlags::Add
                        | ButtonFlags::Bookmark
                        | ButtonFlags::Delete,
                    collapsing: false,
                    show_info: true,
                    autoscroll,
                },
                true,
            );
        });
    }
}

impl View<EditorShared> for ListView {
    fn title(&self, _shared: &EditorShared) -> WidgetText {
        WidgetText::Text("\u{E106} List".to_string())
    }
    fn logic(&mut self, _shared: &mut EditorShared, _force_close: impl FnOnce(), _ctx: &Context) {}
    fn ui(&mut self, shared: &mut EditorShared, ui: &mut Ui) {
        let Some(weave) = &mut shared.weave else {
            return;
        };

        ScrollArea::vertical()
            .auto_shrink(false)
            .animated(false)
            .show(ui, |ui| {
                listing(ui, |ui| {
                    let autoscroll = shared.ui.calculate_autoscroll(ui);

                    let items: Vec<ShortId> = if let Some(cursor) = shared.ui.cursor {
                        weave
                            .get_children(&cursor)
                            .map(|c| c.iter().copied().collect())
                            .unwrap_or_default()
                    } else {
                        weave.roots().iter().copied().collect()
                    };

                    for (index, item) in items.into_iter().enumerate() {
                        if let Some(node) = weave.get(&item).cloned() {
                            self.render_item(
                                weave,
                                &node,
                                ui,
                                &mut shared.ui,
                                autoscroll,
                                index == 0,
                            );
                        }
                    }

                    with_context_menu(
                        ui,
                        |ui| {
                            ui.take_available_space();
                        },
                        |ui| {
                            shared.ui.document_context_menu(
                                weave,
                                ui,
                                if shared.ui.cursor.is_some() {
                                    FlagSet::empty()
                                } else {
                                    DocumentContextFlags::Roots.into()
                                },
                            );
                        },
                    );
                })
            });
    }
}

#[derive(Default, Debug)]
pub struct BookmarkView {}

impl BookmarkView {
    fn render_item(
        &mut self,
        weave: &mut LoggedTapestryWeave,
        node: &TapestryNode,
        ui: &mut Ui,
        shared: &mut WeaveUi,
        autoscroll: Option<AutoscrollData>,
        is_start: bool,
    ) {
        if !is_start {
            label_separator(ui, LABEL_SEPARATOR_OPACITY);
        }

        ui.horizontal_wrapped(|ui| {
            ui.add_space(ui.spacing().icon_spacing);
            ui.label("\u{E060}");

            shared.horizontal_node_label(
                weave,
                node,
                ui,
                &LabelOptions {
                    buttons: ButtonFlags::Bookmark.into(),
                    collapsing: false,
                    show_info: false,
                    autoscroll,
                },
                true,
            );
        });
    }
}

impl View<EditorShared> for BookmarkView {
    fn title(&self, _shared: &EditorShared) -> WidgetText {
        WidgetText::Text("\u{E060} Bookmarks".to_string())
    }
    fn logic(&mut self, _shared: &mut EditorShared, _force_close: impl FnOnce(), _ctx: &Context) {}
    fn ui(&mut self, shared: &mut EditorShared, ui: &mut Ui) {
        let Some(weave) = &mut shared.weave else {
            return;
        };

        ScrollArea::vertical()
            .auto_shrink(false)
            .animated(false)
            .show(ui, |ui| {
                listing(ui, |ui| {
                    let autoscroll = shared.ui.calculate_autoscroll(ui);

                    let bookmarks: Vec<ShortId> = weave.bookmarks().iter().copied().collect();

                    for (index, bookmark) in bookmarks.into_iter().enumerate() {
                        if let Some(node) = weave.get(&bookmark).cloned() {
                            self.render_item(
                                weave,
                                &node,
                                ui,
                                &mut shared.ui,
                                autoscroll,
                                index == 0,
                            );
                        }
                    }

                    with_context_menu(
                        ui,
                        |ui| {
                            ui.take_available_space();
                        },
                        |ui| {
                            shared.ui.document_context_menu(
                                weave,
                                ui,
                                DocumentContextFlags::Bookmarks.into(),
                            );
                        },
                    );
                })
            });
    }
}
