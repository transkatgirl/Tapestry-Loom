use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    iter, mem,
    ops::{Deref, Range},
    rc::Rc,
};

use eframe::egui::{
    Align, Button, CollapsingHeader, Color32, Direction, FontFamily, Frame, Layout, Pos2, Rect,
    Response, RichText, ScrollArea, Sense, Stroke, TextFormat, TextStyle, TextWrapMode, Ui,
    UiBuilder, Vec2,
    containers::menu::SubMenuButton,
    text::{ByteIndex, LayoutJob, LayoutSection},
};
use flagset::{FlagSet, flags};
use tapestry_weave::{
    Author, CounterfactualToken, Creator, InnerNodeContent, InnerNodeToken, NodeContent,
    OriginalToken, ShortId, TapestryNode, UNKNOWN_MODEL_LABEL,
    content::{empty_user_node, from_utf8_lossy, sort},
    jiff::Zoned,
    nanorand::{Rng, WyRand},
    universal_weave::{
        ActivePathWeave, BookmarkableWeave, DeduplicatableContents, DiscreteWeave,
        SortableBookmarkableWeave, SortableWeave, Weave, indexmap::IndexSet,
    },
    weave::wrappers::LoggedTapestryWeave,
};
use ulid::Ulid;

use crate::{
    common::ui::{
        SectionBoundaries, format_large_number, hover_ui, multiply_color_alpha, overlay_colors,
        view_contains_pointer,
    },
    editor::settings::{
        interface::{InterfaceSettings, NodeColors, NodeSorting, TokenColors},
        shortcuts::Shortcuts,
    },
    inference::{
        InferenceEngine, InferenceEngineSettings, InferenceParameters, InferenceRequest,
        PromptSegment,
    },
};

#[derive(Default)]
pub struct WeaveUi {
    pub user: Option<Author>, // TODO
    pub cursor: Option<ShortId>,
    pub selection: Option<Range<usize>>,
    pub text: PendingText,
    last_cursor: Option<ShortId>,
    opened: HashMap<ShortId, bool>,
    opened_changed: bool,
    last_opened_changed: bool,
    hovered: Option<ShortId>,
    last_hovered: Option<ShortId>,
    override_modifier: bool,
    scroll_to: Option<ShortId>,
    pending_token_action: Option<(ShortId, usize, TokenAction)>,
    pub fit: LayoutFit,

    pub inference_settings: Rc<RefCell<InferenceEngineSettings>>,
    pub inference_parameters: InferenceParameters,
    requests: Vec<InferenceRequest>,
    rendered_collapsing_labels: Vec<ShortId>,
    pub rng: WyRand,

    settings: InterfaceSettings,
    pub settings_changed: bool,
}

impl WeaveUi {
    pub fn new(inference_settings: Rc<RefCell<InferenceEngineSettings>>) -> Self {
        let inference_parameters = inference_settings.borrow().default_parameters.clone();

        Self {
            inference_settings,
            inference_parameters,
            ..Default::default()
        }
    }
    fn generate_id(&mut self, weave: &LoggedTapestryWeave) -> ShortId {
        tapestry_weave::generate_id(&mut self.rng, weave)
    }
    pub fn modifier_pressed(&self, ui: &Ui) -> bool {
        ui.input(|input| input.modifiers.any()) && !self.override_modifier
    }
    pub fn apply_text(&mut self, weave: &mut LoggedTapestryWeave) -> bool {
        if let Some(text) = self.text.apply() {
            weave.update_active_text_str(text, &self.user, || self.rng.generate());
            true
        } else {
            false
        }
    }
    pub fn apply_actions(&mut self, weave: &mut LoggedTapestryWeave) {
        self.apply_text(weave);
    }
    pub fn logic(
        &mut self,
        weave: &mut LoggedTapestryWeave,
        settings: &InterfaceSettings,
        inference: &mut InferenceEngine,
        id: Ulid,
        shortcuts: FlagSet<Shortcuts>,
        updated: &[ShortId],
    ) {
        self.apply_token_actions(weave);

        if let Some(cursor) = self.cursor
            && !weave.contains(&cursor)
        {
            self.cursor = None;
        }

        self.scroll_to = updated.last().copied();
        self.handle_shortcuts(weave, shortcuts);

        self.selection = None;
        if self.last_hovered != self.hovered && self.hovered.is_some() {
            self.scroll_to = self.hovered;
        }
        self.last_hovered = mem::take(&mut self.hovered);

        if self.cursor.is_none()
            && let Some(thread_tail) = weave.active_path_vec().first().copied()
        {
            self.cursor = Some(thread_tail);
        }

        if self.last_cursor != self.cursor
            && let Some(cursor) = self.cursor
        {
            self.scroll_to = Some(cursor);

            for node in weave.path_vec(&cursor).drain(..) {
                self.set_open(node, true);
            }
        }

        self.last_opened_changed = mem::take(&mut self.opened_changed);

        self.last_cursor = self.cursor;

        self.rendered_collapsing_labels.clear();

        self.handle_autosort(weave, settings.node_sorting, updated);

        for request in self.requests.drain(..) {
            inference.request(id, weave, &self.inference_parameters, request);
        }

        inference.cleanup(id, weave);

        if self.settings.collapsing_node_default != settings.collapsing_node_default {
            self.last_opened_changed = true;
        }

        self.settings_changed = self.settings != *settings;
        self.settings = *settings;
    }
    fn handle_autosort(
        &mut self,
        weave: &mut LoggedTapestryWeave,
        sorting: NodeSorting,
        updated: &[ShortId],
    ) {
        match sorting {
            NodeSorting::None => {}
            NodeSorting::Confidence => {
                for node in updated {
                    weave.sort_siblings_by(node, sort::by_confidence);
                }
            }
            NodeSorting::Metadata => {
                for node in updated {
                    weave.sort_siblings_by(node, sort::grouped);
                }
            }
            NodeSorting::Contents => {
                for node in updated {
                    weave.sort_siblings_by(node, sort::by_contents);
                }
            }
            NodeSorting::Seriation => {
                let parents: IndexSet<Option<u64>> = updated
                    .iter()
                    .filter_map(|id| weave.get_parents(id))
                    .flat_map(|parents| -> Box<dyn Iterator<Item = Option<u64>>> {
                        if !parents.is_empty() {
                            Box::new(parents.iter().copied().map(Some))
                        } else {
                            Box::new(iter::once(None))
                        }
                    })
                    .collect();

                for parent in parents {
                    self.requests
                        .push(InferenceRequest::seriate_children(weave, parent));
                }
            }
        }
    }
    fn handle_shortcuts(&mut self, weave: &mut LoggedTapestryWeave, shortcuts: FlagSet<Shortcuts>) {
        self.override_modifier = false;

        if shortcuts.contains(Shortcuts::AddChild) {
            let identifier = self.generate_id(weave);

            let active = self
                .cursor
                .map(|id| weave.contains_active(&id))
                .unwrap_or(true);

            if weave.insert_deduplicated(empty_user_node(
                identifier,
                self.cursor,
                [],
                active,
                self.user.clone(),
            )) {
                if let Some(cursor) = self.cursor {
                    self.set_open(cursor, true);
                }

                if active {
                    self.cursor = Some(identifier);
                }
            }
        }

        if shortcuts.contains(Shortcuts::ActivateHovered)
            && let Some(hovered) = self.hovered
        {
            weave.set_active(&hovered, true);
        }

        if shortcuts.contains(Shortcuts::ActivateHoveredAlternate)
            && let Some(hovered) = self.hovered
        {
            weave.set_active_tree_semantics(&hovered, true);
            self.cursor = Some(hovered);
        }

        if let Some(cursor) = self.cursor {
            if shortcuts.contains(Shortcuts::GenerateAtCursor) {
                self.generate_at_cursor(
                    weave,
                    cursor,
                    self.selection.clone(),
                    GenerationMode::Automatic,
                );
            }

            if shortcuts.contains(Shortcuts::GenerateAtCursorAlwaysFIM) {
                self.generate_at_cursor(
                    weave,
                    cursor,
                    self.selection.clone(),
                    GenerationMode::AlwaysFIM,
                );
            }

            if shortcuts.contains(Shortcuts::GenerateAtCursorNeverFIM) {
                self.generate_at_cursor(
                    weave,
                    cursor,
                    self.selection.clone(),
                    GenerationMode::NeverFIM,
                );
            }

            if shortcuts.contains(Shortcuts::ToggleNodeActive) {
                weave.toggle_active(&cursor);
            }

            if shortcuts.contains(Shortcuts::ToggleNodeBookmarked) {
                weave.toggle_bookmarked(&cursor);
            }

            if shortcuts.contains(Shortcuts::AddSibling) {
                let identifier = self.generate_id(weave);
                let node = weave.get(&cursor).unwrap();
                let active = node.active;

                if weave.insert_deduplicated(empty_user_node(
                    identifier,
                    node.from.iter().copied(),
                    [],
                    active,
                    self.user.clone(),
                )) && active
                {
                    self.cursor = Some(identifier);
                }
            }

            if shortcuts.contains(Shortcuts::DeleteCurrent) {
                let parent = weave.get_primary_parent(&cursor);

                if weave.remove(&cursor).is_some() {
                    self.cursor = parent;
                }
            }

            if shortcuts.contains(Shortcuts::DeleteChildren) {
                for child in weave
                    .get_children(&cursor)
                    .unwrap()
                    .iter()
                    .copied()
                    .collect::<Vec<_>>()
                {
                    weave.remove(&child);
                }
            }

            if shortcuts.contains(Shortcuts::DeleteSiblings) {
                for sibling in weave.get_siblings(&cursor, true, false).unwrap() {
                    weave.remove(&sibling);
                }
            }

            if shortcuts.contains(Shortcuts::DeleteSiblingsAndCurrent) {
                let parent = weave.get_primary_parent(&cursor);

                for sibling in weave.get_siblings(&cursor, true, true).unwrap() {
                    weave.remove(&sibling);
                }

                self.cursor = parent;
            }

            if shortcuts.contains(Shortcuts::MergeWithParent)
                && let Some(merged) = weave.merge_with_parent(&cursor)
            {
                self.cursor = Some(merged);
            }

            if shortcuts.contains(Shortcuts::SplitAtCursor)
                && let Some(selection) = &self.selection
            {
                self.split_at_caret(weave, selection.start);
            }

            if shortcuts.contains(Shortcuts::MoveToParent)
                && let Some(parent) = weave.get_primary_parent(&cursor)
            {
                self.cursor = Some(parent);
                self.scroll_to = Some(parent);
                self.override_modifier = true;
            }
            if shortcuts.contains(Shortcuts::MoveToChild)
                && let Some(child) = weave.get_primary_child(&cursor)
            {
                self.cursor = Some(child);
                self.scroll_to = Some(child);
                self.override_modifier = true;
            }
            if shortcuts.contains(Shortcuts::MoveToPreviousSibling)
                && let Some(previous) = weave.get_previous_sibling(&cursor, true)
            {
                self.cursor = Some(previous);
                self.scroll_to = Some(previous);
                self.override_modifier = true;
            }
            if shortcuts.contains(Shortcuts::MoveToNextSibling)
                && let Some(next) = weave.get_next_sibling(&cursor, true)
            {
                self.cursor = Some(next);
                self.scroll_to = Some(next);
                self.override_modifier = true;
            }

            if shortcuts.contains(Shortcuts::ToggleNodeCollapsed) {
                self.toggle_open(cursor);
            }

            if shortcuts.contains(Shortcuts::CollapseChildren) {
                for child in weave.get_children(&cursor).unwrap().iter().copied() {
                    self.set_open(child, false);
                }
            }

            if shortcuts.contains(Shortcuts::ExpandChildren) {
                for child in weave.get_children(&cursor).unwrap().iter().copied() {
                    self.set_open(child, true);
                }
            }
        }

        const PRESETS: [Shortcuts; 10] = [
            Shortcuts::ParameterPreset1,
            Shortcuts::ParameterPreset2,
            Shortcuts::ParameterPreset3,
            Shortcuts::ParameterPreset4,
            Shortcuts::ParameterPreset5,
            Shortcuts::ParameterPreset6,
            Shortcuts::ParameterPreset7,
            Shortcuts::ParameterPreset8,
            Shortcuts::ParameterPreset9,
            Shortcuts::ParameterPreset10,
        ];

        {
            let inference_settings = &self.inference_settings.borrow();

            if let Some(index) = PRESETS.iter().position(|flag| shortcuts.contains(*flag)) {
                self.inference_parameters
                    .switch_preset(inference_settings, index);
            }

            if shortcuts.contains(Shortcuts::ResetParameters) {
                self.inference_parameters.reset(inference_settings);
            }
        }

        if shortcuts.contains(Shortcuts::CollapseAllVisibleInactive) {
            for node in self.rendered_collapsing_labels.iter().copied() {
                if !weave.contains_active(&node) && self.opened.insert(node, false) != Some(false) {
                    self.opened_changed = true;
                }
            }
        }

        if shortcuts.contains(Shortcuts::ExpandAllVisible) {
            for node in self.rendered_collapsing_labels.iter().copied() {
                if self.opened.insert(node, true) != Some(true) {
                    self.opened_changed = true;
                }
            }
        }

        self.fit = LayoutFit::None;

        if shortcuts.contains(Shortcuts::FitToCursor) {
            self.fit = LayoutFit::Cursor;
        }

        if shortcuts.contains(Shortcuts::FitToWeave) {
            self.fit = LayoutFit::Weave;
        }
    }
    fn generate_at_cursor(
        &mut self,
        weave: &mut LoggedTapestryWeave,
        cursor: ShortId,
        selection: Option<Range<usize>>,
        mode: GenerationMode,
    ) {
        let fim = match mode {
            GenerationMode::Automatic => selection.as_ref().is_some_and(|s| !s.is_empty()),
            GenerationMode::AlwaysFIM => true,
            GenerationMode::NeverFIM => false,
        };

        let parent = match &selection {
            Some(selection) => {
                if fim {
                    if mode == GenerationMode::AlwaysFIM
                        && selection.end
                            >= weave
                                .active_nodes()
                                .map(|node| node.contents.content.len())
                                .sum()
                    {
                        return;
                    }

                    self.split_at_caret_tokenized(weave, selection.start)
                } else {
                    self.split_at_caret(weave, selection.start)
                }
            }
            None => Some(cursor),
        };

        let (child, suffix) = if fim {
            let last = if let Some(selection) = selection
                && !selection.is_empty()
            {
                let previous = self.cursor;
                let last = self.split_at_caret_tokenized(weave, selection.end);
                self.cursor = previous;

                last
            } else {
                parent
            };

            let mut nodes = weave.active_nodes();

            last.is_none_or(|last| nodes.any(|node| node.id == last))
                .then(|| {
                    let mut nodes = nodes.peekable();

                    nodes
                        .peek()
                        .map(|n| n.id)
                        .map(|child| {
                            (
                                child,
                                PromptSegment::from_contents(nodes.map(|node| &node.contents)),
                            )
                        })
                        .filter(|(_, suffix)| !suffix.is_empty())
                })
                .flatten()
                .unzip()
        } else {
            (None, None)
        };

        if mode == GenerationMode::AlwaysFIM && child.is_none() {
            return;
        }

        let prefix = parent.map_or_else(Vec::new, |parent| {
            PromptSegment::from_contents(weave.path_content(&parent))
        });

        self.requests.push(InferenceRequest::generate(
            weave, parent, child, prefix, suffix, None,
        ));

        if let Some(parent) = parent {
            self.set_open(parent, true);
        }
    }
    fn apply_token_actions(&mut self, weave: &mut LoggedTapestryWeave) {
        if let Some((node, token_index, action)) = self.pending_token_action.take() {
            self.apply_text(weave);

            if let Some(original) = weave.get(&node)
                && let InnerNodeContent::Tokens(tokens) = &original.contents.content
                && let Some(token) = tokens.get(token_index)
            {
                match action {
                    TokenAction::SelectCounterfactual(choice, reroute) => {
                        if let Some(counterfactual) = token.counterfactual.get(choice).cloned() {
                            self.insert_token_sibling(
                                weave,
                                (node, token_index),
                                reroute.then_some((node, token_index)),
                                InnerNodeToken::from_counterfactual_pair(
                                    counterfactual,
                                    token.counterfactual.clone(),
                                ),
                            );
                        }
                    }
                    TokenAction::RestoreOriginal => {
                        if let OriginalToken::Known { bytes, id, offset } = token.original.clone() {
                            let restored = InnerNodeToken {
                                bytes,
                                logprob: token.logprob,
                                id,
                                entropy: token.entropy,
                                counterfactual: token.counterfactual.clone(),
                                original: OriginalToken::Unmodified,
                            };

                            if let Some(start) = find_split_start(
                                weave,
                                node,
                                &tokens[..token_index],
                                &restored,
                                offset,
                            ) {
                                self.insert_token_sibling(
                                    weave,
                                    start,
                                    find_split_end(weave, node, token_index, &restored, offset),
                                    restored,
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    fn insert_token_sibling(
        &mut self,
        weave: &mut LoggedTapestryWeave,
        start: (ShortId, usize),
        end: Option<(ShortId, usize)>,
        token: InnerNodeToken,
    ) {
        let mut contents = if let Some(node) = weave.get(&start.0) {
            NodeContent {
                timestamp: Zoned::now(),
                modified: false,
                content: InnerNodeContent::Tokens(vec![token]),
                metadata: node.contents.metadata.clone(),
                creator: node.contents.creator.clone(),
            }
        } else {
            return;
        };

        contents.normalize();

        let end_node = if let Some(end) = end {
            if end != start {
                let Some((_, end_node, _)) =
                    weave.split_out_token(&end.0, end.1, || self.rng.generate())
                else {
                    return;
                };

                Some(Some(end_node))
            } else {
                Some(None)
            }
        } else {
            None
        };

        if let Some((_, token_node, _)) =
            weave.split_out_token(&start.0, start.1, || self.rng.generate())
            && let Some(token_node) = weave.get(&token_node)
        {
            let token_node_id = token_node.id;
            let from = token_node.from.clone();
            let to = end_node
                .and_then(|end| weave.get_children(&end.unwrap_or(token_node_id)).cloned())
                .unwrap_or_default();
            let active = token_node.active;

            let id = self.generate_id(weave);

            if weave.insert_deduplicated(TapestryNode {
                id,
                from,
                to,
                active,
                bookmarked: false,
                contents: contents.clone(),
            }) {
                self.cursor = Some(id);
            } else if let Some(target) = weave
                .get_siblings(&token_node_id, true, false)
                .into_iter()
                .flatten()
                .find(|sibling| {
                    weave
                        .get_contents(sibling)
                        .is_some_and(|c| c.is_duplicate_of(&contents))
                })
            {
                if active {
                    weave.set_active(&target, true);
                }

                self.cursor = Some(target);
            }
        }
    }
    fn split_at_caret(&mut self, weave: &mut LoggedTapestryWeave, caret: usize) -> Option<ShortId> {
        let mut start = 0;
        let mut before = None;
        let mut path = Vec::with_capacity(weave.active().len());
        weave.get_active_path(&mut path);

        for id in path.into_iter().rev() {
            let end = start
                + weave
                    .get_contents(&id)
                    .map_or(0, |contents| contents.content.len());

            if end > caret {
                if start < caret
                    && let Some((_, right)) =
                        weave.split_tokenized(&id, caret - start, || self.rng.generate())
                {
                    before = weave
                        .get_parents(&right)
                        .and_then(|parents| parents.first().copied());
                    self.cursor = before;
                }

                break;
            }

            before = Some(id);
            start = end;

            if end == caret && self.cursor == Some(id) {
                break;
            }
        }

        before
    }
    fn split_at_caret_tokenized(
        &mut self,
        weave: &mut LoggedTapestryWeave,
        caret: usize,
    ) -> Option<ShortId> {
        match weave.split_at_tokenized(caret, || self.rng.generate()) {
            Some((_, right)) => {
                self.cursor = weave
                    .get_parents(&right)
                    .and_then(|parents| parents.first().copied());
                self.cursor
            }
            None => self.split_at_caret(weave, caret),
        }
    }
    pub fn settings(&self) -> &InterfaceSettings {
        &self.settings
    }
    pub fn calculate_autoscroll(&mut self, ui: &mut Ui) -> Option<AutoscrollData> {
        if !self.settings.auto_scroll {
            return None;
        }

        if !view_contains_pointer(ui) || self.cursor == self.scroll_to {
            Some(AutoscrollData::new(ui, self))
        } else {
            None
        }
    }
    pub fn autoscroll_target(&self) -> Option<ShortId> {
        if self.settings.auto_scroll {
            self.scroll_to
        } else {
            None
        }
    }
    #[allow(clippy::misnamed_getters)]
    pub fn opened_changed(&self) -> bool {
        self.last_opened_changed
    }
    pub fn is_open(&self, id: &ShortId) -> bool {
        self.opened
            .get(id)
            .copied()
            .unwrap_or(self.settings.collapsing_node_default)
    }
    pub fn set_open(&mut self, id: ShortId, open: bool) {
        if self.opened.insert(id, open) != Some(open) {
            self.opened_changed = true;
        }
    }
    pub fn toggle_open(&mut self, id: ShortId) {
        let entry = self
            .opened
            .entry(id)
            .or_insert(self.settings.collapsing_node_default);
        *entry = !*entry;
        self.opened_changed = true;
    }
    pub fn is_hovered(&self, node: &ShortId) -> bool {
        self.last_hovered.as_ref() == Some(node)
    }
    pub fn set_hovered(&mut self, node: ShortId) {
        self.hovered = Some(node);
    }
    pub fn activate_node(
        &mut self,
        weave: &mut LoggedTapestryWeave,
        node: ShortId,
        response: &Response,
        in_place: bool,
    ) {
        if response.clicked_with_open_in_background() == in_place {
            weave.set_active_tree_semantics(&node, true);
        } else {
            weave.toggle_active(&node);
        }
        self.cursor = Some(node);
    }
    pub fn horizontal_node_label(
        &mut self,
        weave: &mut LoggedTapestryWeave,
        node: &TapestryNode,
        ui: &mut Ui,
        options: &LabelOptions,
        in_place: bool,
    ) {
        let mut mouse_hovered = false;

        // TODO: improve label coloring

        if options.collapsing {
            self.rendered_collapsing_labels.push(node.id);
        }

        let response = ui
            .scope_builder(
                UiBuilder::new()
                    .sense(Sense::CLICK)
                    .scope_id(ui.scope_id().with((node.id, "node"))),
                |ui| {
                    let mut frame = Frame::new();

                    let is_hovered = self.last_hovered == Some(node.id);
                    let is_cursor = self.cursor == Some(node.id);
                    let is_focus = self.scroll_to == Some(node.id);

                    if is_hovered {
                        frame = frame.fill(ui.visuals().widgets.hovered.weak_bg_fill);
                    }

                    frame.show(ui, |ui| {
                        // TODO: Cache node LayoutJobs
                        let label_color = self.node_color(ui, node);

                        let mut label_button =
                            Button::new(self.node_text(ui, node, TextFlags::EmptyNotice.into()));

                        if
                        /*is_hovered ||*/
                        is_cursor {
                            label_button =
                                label_button.stroke(ui.visuals().widgets.hovered.bg_stroke);
                        }

                        label_button = if node.active {
                            if let Some(label_color) = label_color {
                                label_button
                                    .fill(multiply_color_alpha(label_color, 0.2))
                                    .selected(true)
                            } else {
                                label_button.selected(true)
                            }
                        } else {
                            label_button.fill(Color32::TRANSPARENT)
                        };

                        let label_button_response = ui.add(label_button);

                        hover_ui(
                            &label_button_response,
                            if let InnerNodeContent::Tokens(tokens) = &node.contents.content
                                && tokens.len() == 1
                            {
                                true
                            } else {
                                false
                            },
                            |ui| {
                                self.hovered = Some(node.id);

                                self.node_hover_tooltip(
                                    ui,
                                    node,
                                    None,
                                    TokenTooltipFlags::Counterfactual
                                        | TokenTooltipFlags::WarnModified,
                                );
                            },
                        );

                        if let Some(autoscroll) = &options.autoscroll
                            && is_focus
                            && autoscroll.allows(ui, label_button_response.rect.height())
                        {
                            label_button_response.scroll_to_me(None);
                        }

                        label_button_response.context_menu(|ui| {
                            self.node_context_menu(weave, node, ui, options.collapsing);
                        });

                        if label_button_response.contains_pointer() {
                            mouse_hovered = true;
                            self.hovered = Some(node.id);
                        }

                        if label_button_response.clicked() {
                            self.activate_node(weave, node.id, &label_button_response, in_place);
                        }

                        let hover_rect = Rect {
                            min: Pos2 {
                                x: ui.min_rect().min.x,
                                y: ui.max_rect().min.y,
                            },
                            max: Pos2 {
                                x: ui.max_rect().max.x,
                                y: ui.min_rect().max.y,
                            },
                        };

                        if ui.rect_contains_pointer(hover_rect) {
                            mouse_hovered = true;
                            self.hovered = Some(node.id);
                        }

                        ui.scope_builder(
                            UiBuilder::new()
                                .max_rect(hover_rect)
                                .layout(Layout::right_to_left(Align::Center)),
                            |ui| {
                                if mouse_hovered {
                                    ui.scope_builder(UiBuilder::new().sense(Sense::CLICK), |ui| {
                                        ui.add_space(ui.spacing().icon_spacing);
                                        self.node_buttons(
                                            weave,
                                            node,
                                            ui,
                                            options.buttons | ButtonFlags::Rtl,
                                        );

                                        ui.add_space(0.0);
                                    });
                                } else if options.show_info {
                                    ui.add_space(ui.spacing().icon_spacing);

                                    if node.bookmarked {
                                        ui.label("\u{E060}");
                                    }

                                    if let InnerNodeContent::Tokens(tokens) = &node.contents.content
                                        && tokens.len() == 1
                                        && let Some(logprob) = tokens[0].logprob
                                        && logprob.is_finite()
                                    {
                                        ui.label(format!("{:.1}%", logprob.exp() * 100.0));
                                    }

                                    ui.add_space(ui.spacing().icon_spacing);
                                } else {
                                    ui.add_space(0.0);
                                }
                            },
                        );
                    });
                },
            )
            .response;

        response.context_menu(|ui| {
            self.node_context_menu(weave, node, ui, options.collapsing);
        });

        if response.contains_pointer() {
            self.hovered = Some(node.id);
        }

        if response.clicked() {
            self.activate_node(weave, node.id, &response, in_place);
        }
    }
    pub fn horizontal_omitted_node_label(
        &mut self,
        weave: &mut LoggedTapestryWeave,
        node: ShortId,
        ui: &mut Ui,
        message: &str,
        activate: bool,
    ) {
        let mut mouse_hovered = false;

        let response = ui
            .scope_builder(UiBuilder::new().sense(Sense::CLICK), |ui| {
                let mut frame = Frame::new();

                let is_hovered = self.last_hovered == Some(node);

                if is_hovered {
                    frame = frame.fill(ui.visuals().widgets.hovered.weak_bg_fill);
                }

                frame.show(ui, |ui| {
                    let label = RichText::new(message).family(FontFamily::Proportional);

                    let label_button_response =
                        ui.add(Button::new(label).fill(Color32::TRANSPARENT));

                    if label_button_response.contains_pointer() {
                        mouse_hovered = true;
                        self.hovered = Some(node);
                    }

                    if label_button_response.clicked() {
                        if activate {
                            weave.set_active(&node, true);
                        }
                        self.cursor = Some(node);
                    }

                    let hover_rect = Rect {
                        min: Pos2 {
                            x: ui.min_rect().min.x,
                            y: ui.max_rect().min.y,
                        },
                        max: Pos2 {
                            x: ui.max_rect().max.x,
                            y: ui.min_rect().max.y,
                        },
                    };

                    if ui.rect_contains_pointer(hover_rect) {
                        mouse_hovered = true;
                        self.hovered = Some(node);
                    }

                    ui.scope_builder(
                        UiBuilder::new()
                            .max_rect(hover_rect)
                            .layout(Layout::right_to_left(Align::Center)),
                        |ui| {
                            ui.add_space(0.0);
                        },
                    );
                });
            })
            .response;

        if response.contains_pointer() {
            self.hovered = Some(node);
        }

        if response.clicked() {
            if activate {
                weave.set_active(&node, true);
            }
            self.cursor = Some(node);
        }
    }
    pub fn horizontal_empty_document_label(
        &mut self,
        weave: &mut LoggedTapestryWeave,
        ui: &mut Ui,
    ) {
        let response = ui
            .scope_builder(UiBuilder::new().sense(Sense::CLICK), |ui| {
                let frame = Frame::new();

                frame.show(ui, |ui| {
                    let label_button_response = ui.add_enabled(
                        false,
                        Button::new(RichText::new("No nodes").family(FontFamily::Proportional))
                            .fill(Color32::TRANSPARENT),
                    );

                    label_button_response.context_menu(|ui| {
                        self.document_context_menu(weave, ui, DocumentContextFlags::Roots.into())
                    });

                    let hover_rect = Rect {
                        min: Pos2 {
                            x: ui.min_rect().min.x,
                            y: ui.max_rect().min.y,
                        },
                        max: Pos2 {
                            x: ui.max_rect().max.x,
                            y: ui.min_rect().max.y,
                        },
                    };

                    let mouse_hovered = label_button_response.contains_pointer()
                        || ui.rect_contains_pointer(hover_rect);

                    ui.scope_builder(
                        UiBuilder::new()
                            .max_rect(hover_rect)
                            .layout(Layout::right_to_left(Align::Center)),
                        |ui| {
                            if mouse_hovered {
                                ui.scope_builder(UiBuilder::new().sense(Sense::CLICK), |ui| {
                                    ui.add_space(ui.spacing().icon_spacing);

                                    let add_response =
                                        ui.button("\u{E40C}").on_hover_text("Add node");
                                    if add_response.clicked() {
                                        let identifier = self.generate_id(weave);

                                        if weave.insert_deduplicated(empty_user_node(
                                            identifier,
                                            [],
                                            [],
                                            true,
                                            self.user.clone(),
                                        )) {
                                            self.cursor = Some(identifier);
                                        }
                                    };

                                    ui.add_space(0.0);
                                });
                            } else {
                                ui.add_space(0.0);
                            }
                        },
                    );
                });
            })
            .response;

        response.context_menu(|ui| {
            self.document_context_menu(weave, ui, DocumentContextFlags::Roots.into())
        });
    }
    pub fn canvas_node(
        &mut self,
        weave: &mut LoggedTapestryWeave,
        node: &TapestryNode,
        ui: &mut Ui,
        rect: Rect,
    ) {
        self.rendered_collapsing_labels.push(node.id);

        let is_hovered = self.is_hovered(&node.id);

        let inactive_color = ui.visuals().widgets.inactive.bg_fill;
        let stroke_width = ui.visuals().widgets.inactive.fg_stroke.width;

        let active_color = ui.visuals().widgets.active.fg_stroke.color;
        let inactive_stroke = Stroke::new(stroke_width * 1.5, inactive_color);
        let base_fill = ui.visuals().widgets.noninteractive.bg_fill;
        let hover_fill = ui.visuals().widgets.hovered.weak_bg_fill;

        let fill = if node.active
            && let Some(color) = self.node_color(ui, node)
        {
            overlay_colors(base_fill, color, 0.2)
        } else if is_hovered {
            hover_fill
        } else {
            base_fill
        };

        let response = ui
            .scope_builder(
                UiBuilder::new()
                    .max_rect(rect)
                    .layout(Layout::centered_and_justified(Direction::TopDown))
                    .scope_id(ui.scope_id().with((node.id, "node"))),
                |ui| {
                    ui.add(
                        Button::new(self.node_text(ui, node, TextFlags::EmptyNotice.into()))
                            .fill(fill)
                            .stroke(Stroke::new(
                                inactive_stroke.width
                                    * if self.cursor == Some(node.id) {
                                        2.0
                                    } else {
                                        1.0
                                    },
                                match (node.bookmarked, node.active) {
                                    (true, true) => ui.visuals().selection.stroke.color,
                                    (true, false) => ui.visuals().selection.bg_fill,
                                    (false, active) => {
                                        if active {
                                            active_color
                                        } else {
                                            inactive_color
                                        }
                                    }
                                },
                            ))
                            .min_size(rect.size())
                            .wrap(),
                    )
                },
            )
            .inner;

        response.context_menu(|ui| {
            self.node_context_menu(weave, node, ui, true);
        });

        if response.contains_pointer() {
            self.hovered = Some(node.id);
        }

        if response.clicked() {
            self.activate_node(weave, node.id, &response, true);
        }

        let pad = ui.text_style_height(&TextStyle::Monospace);

        let gutter_hover = ui
            .interact(
                Rect::from_min_max(
                    rect.right_top(),
                    Pos2 {
                        x: rect.max.x + 5.0 * pad,
                        y: rect.max.y,
                    },
                ),
                ui.scope_id().with((node.id, "gutter")),
                Sense::hover(),
            )
            .contains_pointer();

        hover_ui(&response, true, |ui| {
            self.hovered = Some(node.id);

            ui.horizontal(|ui| {
                let mut flags = ButtonFlags::Merge
                    | ButtonFlags::Generate
                    | ButtonFlags::Add
                    | ButtonFlags::Bookmark
                    | ButtonFlags::Delete;

                if !node.to.is_empty() {
                    flags |= ButtonFlags::Collapse;
                }

                self.node_buttons(weave, node, ui, flags);
            });

            ui.separator();

            CollapsingHeader::new("Node Information").show_unindented(ui, |ui| {
                self.node_hover_tooltip(
                    ui,
                    node,
                    None,
                    TokenTooltipFlags::Contents
                        | TokenTooltipFlags::Counterfactual
                        | TokenTooltipFlags::WarnModified,
                );
            });
        });

        let gutter_button =
            |ui: &mut Ui, text: &str, hover_text: &str, hovered: bool, active: bool| {
                let button_rect = Rect::from_min_max(
                    Pos2 {
                        x: rect.max.x + pad,
                        y: rect.min.y,
                    },
                    Pos2 {
                        x: rect.max.x + 4.0 * pad,
                        y: rect.max.y,
                    },
                );

                ui.painter().line_segment(
                    [rect.right_center(), button_rect.left_center()],
                    Stroke::new(
                        stroke_width,
                        if active { active_color } else { inactive_color },
                    ),
                );

                ui.scope_builder(
                    UiBuilder::new()
                        .max_rect(button_rect)
                        .layout(Layout::left_to_right(Align::Center))
                        .scope_id(ui.scope_id().with((node.id, text))),
                    |ui| {
                        ui.add(
                            Button::new(RichText::new(text).size(pad))
                                .min_size(Vec2::splat(pad * 1.75))
                                .fill(if hovered { hover_fill } else { base_fill })
                                .stroke(inactive_stroke),
                        )
                        .on_hover_text(hover_text)
                    },
                )
                .inner
            };

        if !self.is_open(&node.id)
            && let Some(child) = weave.get_primary_child(&node.id)
        {
            let response = gutter_button(
                ui,
                "...",
                "Expand node",
                self.is_hovered(&child),
                weave.contains_active(&child),
            );

            if response.contains_pointer() {
                self.hovered = Some(child);
            }

            if response.clicked() {
                self.set_open(node.id, true);
            }
        } else if gutter_hover || (response.contains_pointer() && is_hovered) {
            let response = gutter_button(ui, "+", "Generate children", false, node.active);

            if response.clicked() {
                let prefix = PromptSegment::from_contents(weave.path_content(&node.id)); // TODO: take prefix as argument

                self.requests.push(InferenceRequest::generate(
                    weave,
                    Some(node.id),
                    None,
                    prefix,
                    None,
                    None,
                ));

                if response.clicked_with_open_in_background() {
                    weave.set_active_tree_semantics(&node.id, true);
                    self.cursor = Some(node.id);
                }

                self.set_open(node.id, true);
            }
        }
    }
    pub fn node_text(
        &mut self,
        ui: &Ui,
        node: &TapestryNode,
        flags: FlagSet<TextFlags>,
    ) -> LayoutJob {
        let node_color = self
            .node_color(ui, node)
            .unwrap_or(ui.visuals().widgets.inactive.text_color());
        let token_background_color = ui.visuals().widgets.inactive.weak_bg_fill;
        let font_id = TextStyle::Monospace.resolve(ui.style());

        let handle_empty = || {
            if !flags.contains(TextFlags::EmptyNotice) {
                LayoutJob {
                    break_on_newline: true,
                    ..Default::default()
                }
            } else {
                let mut notice_font_id = TextStyle::Body.resolve(ui.style());
                notice_font_id.size = font_id.size;

                LayoutJob {
                    text: "No text".to_string(),
                    sections: vec![LayoutSection {
                        leading_space: 0.0,
                        wrap_indent: 0.0,
                        byte_range: ByteIndex(0)..ByteIndex(("No text").len()),
                        format: TextFormat {
                            font_id: notice_font_id,
                            color: node_color,
                            valign: ui.text_valign(),
                            ..Default::default()
                        },
                    }],
                    break_on_newline: true,
                    ..Default::default()
                }
            }
        };

        match &node.contents.content {
            InnerNodeContent::Tokens(tokens) => {
                if tokens.iter().all(|t| t.bytes.is_empty()) {
                    handle_empty()
                } else if flags.contains(TextFlags::FirstTokenBytes)
                    && tokens.len() == 1
                    && !tokens[0].is_modified()
                    && str::from_utf8(&tokens[0].bytes).is_err()
                {
                    let token = &tokens[0];
                    let token_color = self.token_color(token_background_color, node_color, token);
                    let token_text = format!("{:?}", token.bytes);
                    let token_text_length = token_text.len();

                    LayoutJob {
                        text: token_text,
                        sections: vec![LayoutSection {
                            leading_space: 0.0,
                            wrap_indent: 0.0,
                            byte_range: Range {
                                start: ByteIndex(0),
                                end: ByteIndex(token_text_length),
                            },
                            format: TextFormat {
                                font_id,
                                color: token_color,
                                valign: ui.text_valign(),
                                ..Default::default()
                            },
                        }],
                        break_on_newline: true,
                        ..Default::default()
                    }
                } else {
                    let text = from_utf8_lossy(
                        &tokens
                            .iter()
                            .flat_map(|t| t.bytes.iter().cloned())
                            .collect::<Vec<u8>>(),
                    )
                    .to_string();
                    let mut offset = 0;

                    let mut sections = Vec::with_capacity(tokens.len());
                    let mut boundaries = SectionBoundaries::new(&text);

                    for token in tokens {
                        if token.bytes.is_empty() {
                            continue;
                        }

                        let token_color =
                            self.token_color(token_background_color, node_color, token);
                        let token_length = token.bytes.len();

                        sections.push(LayoutSection {
                            leading_space: 0.0,
                            wrap_indent: 0.0,
                            byte_range: Range {
                                start: ByteIndex(boundaries.floor(offset)),
                                end: ByteIndex(boundaries.floor(offset + token_length)),
                            },
                            format: TextFormat {
                                font_id: font_id.clone(),
                                color: token_color,
                                valign: ui.text_valign(),
                                ..Default::default()
                            },
                        });
                        offset += token_length;
                    }

                    LayoutJob {
                        text,
                        sections,
                        break_on_newline: true,
                        ..Default::default()
                    }
                }
            }
            InnerNodeContent::Snippet(snippet) => {
                if snippet.is_empty() {
                    handle_empty()
                } else {
                    let text = from_utf8_lossy(snippet).to_string();
                    let text_length = text.len();

                    LayoutJob {
                        text,
                        sections: vec![LayoutSection {
                            leading_space: 0.0,
                            wrap_indent: 0.0,
                            byte_range: ByteIndex(0)..ByteIndex(text_length),
                            format: TextFormat {
                                font_id,
                                color: node_color,
                                valign: ui.text_valign(),
                                ..Default::default()
                            },
                        }],
                        break_on_newline: true,
                        ..Default::default()
                    }
                }
            }
            InnerNodeContent::MetadataOnly => handle_empty(),
        }
    }
    pub fn node_color(&mut self, ui: &Ui, node: &TapestryNode) -> Option<Color32> {
        match self.settings.node_colors {
            NodeColors::None => None,
            NodeColors::Creator => node
                .contents
                .creator
                .color()
                .and_then(|h| Color32::from_hex(h).ok()),
            NodeColors::Override => match &node.contents.creator {
                Creator::Model(_) => Some(
                    self.settings
                        .model_color_override
                        .unwrap_or_else(|| ui.visuals().hyperlink_color),
                ),
                Creator::User(_) => Some(
                    self.settings
                        .user_color_override
                        .unwrap_or_else(|| ui.visuals().widgets.inactive.text_color()),
                ),
                Creator::Unknown => None,
            },
        }
    }
    pub fn creator_color(&mut self, ui: &Ui, node: &TapestryNode) -> Option<Color32> {
        match self.settings.node_colors {
            NodeColors::None | NodeColors::Creator => node
                .contents
                .creator
                .color()
                .and_then(|h| Color32::from_hex(h).ok()),
            NodeColors::Override => match &node.contents.creator {
                Creator::Model(_) => Some(
                    self.settings
                        .model_color_override
                        .unwrap_or_else(|| ui.visuals().hyperlink_color),
                ),
                Creator::User(_) => Some(
                    self.settings
                        .user_color_override
                        .unwrap_or_else(|| ui.visuals().widgets.inactive.text_color()),
                ),
                Creator::Unknown => None,
            },
        }
    }
    pub fn token_intensity(&mut self, token: &InnerNodeToken) -> f32 {
        let logprob_intensity = match token.logprob {
            Some(logprob) if logprob.is_finite() => {
                Some(1.0 - (f32::ln(1.0 / logprob.exp().clamp(f32::EPSILON, 1.0)) / 10.0))
            }
            _ => None,
        };
        let confidence_intensity =
            token
                .calculate_confidence()
                .map(|(confidence, confidence_k)| {
                    f32::ln(1.0 / (-(confidence)).exp().clamp(f32::EPSILON, 1.0))
                        / (f32::ln(confidence_k as f32) + 2.0)
                });

        match self.settings.token_colors {
            TokenColors::None => 1.0,
            TokenColors::Logprob => logprob_intensity.unwrap_or(1.0),
            TokenColors::Confidence => confidence_intensity.unwrap_or(1.0),
            TokenColors::HybridLogprobConfidence => {
                let confidence_intensity = confidence_intensity.unwrap_or(1.0);

                match logprob_intensity {
                    Some(logprob_intensity) => confidence_intensity.min(logprob_intensity),
                    None => confidence_intensity,
                }
            }
            TokenColors::Entropy => token
                .entropy
                .or_else(|| {
                    if token.counterfactual.len() >= 20 {
                        CounterfactualToken::calculate_entropy(token.counterfactual.iter())
                            .map(|e| e as f32)
                    } else {
                        None
                    }
                })
                .map(|entropy| (4.0 - (entropy / f32::ln(2.0))).max(0.0) / 4.0)
                .unwrap_or(logprob_intensity.unwrap_or(1.0)),
        }
    }
    pub fn token_color(
        &mut self,
        background_color: Color32,
        node_color: Color32,
        token: &InnerNodeToken,
    ) -> Color32 {
        let intensity = self.token_intensity(token);
        if intensity == 1.0 {
            node_color
        } else {
            overlay_colors(
                background_color,
                node_color,
                intensity.clamp(self.settings.min_token_opacity, 1.0),
            )
        }
    }
    pub fn node_context_menu(
        &mut self,
        weave: &mut LoggedTapestryWeave,
        node: &TapestryNode,
        ui: &mut Ui,
        collapsing: bool,
    ) {
        let style = ui.style_mut();
        style.wrap_mode = Some(TextWrapMode::Extend);

        let modifier_pressed = self.modifier_pressed(ui);

        let generate_response = ui.button("Generate completions");
        if generate_response.clicked() {
            let prefix = PromptSegment::from_contents(weave.path_content(&node.id)); // TODO: take prefix as argument

            self.requests.push(InferenceRequest::generate(
                weave,
                Some(node.id),
                None,
                prefix,
                None,
                None,
            ));

            if generate_response.clicked_with_open_in_background() {
                weave.set_active_tree_semantics(&node.id, true);
                self.cursor = Some(node.id);
            }

            self.set_open(node.id, true);
        }

        if ui
            .button(if node.bookmarked {
                "Remove bookmark"
            } else {
                "Bookmark"
            })
            .clicked()
        {
            weave.set_bookmarked(&node.id, !node.bookmarked);
        };

        ui.separator();

        let add_child_response = ui.button(if !modifier_pressed || node.active {
            "Create child"
        } else {
            "Create active child"
        });
        if add_child_response.clicked() {
            let identifier = self.generate_id(weave);
            let active = add_child_response.clicked_with_open_in_background() || node.active;

            if weave.insert_deduplicated(empty_user_node(
                identifier,
                [node.id],
                [],
                active,
                self.user.clone(),
            )) {
                if active {
                    self.cursor = Some(identifier);
                }

                self.set_open(node.id, true);
            }
        };

        let add_sibling_response = ui.button(if !modifier_pressed {
            "Create sibling"
        } else {
            "Create active sibling"
        });
        if add_sibling_response.clicked() {
            let identifier = self.generate_id(weave);
            let active = add_sibling_response.clicked_with_open_in_background();

            if weave.insert_deduplicated(empty_user_node(
                identifier,
                node.from.iter().copied(),
                [],
                active,
                self.user.clone(),
            )) && active
            {
                self.cursor = Some(identifier);
            }
        }

        ui.separator();

        if !node.to.is_empty() {
            if collapsing {
                if ui.button("Collapse all children").clicked() {
                    for child in node.to.iter().copied() {
                        self.set_open(child, false);
                    }
                }

                if ui.button("Expand all children").clicked() {
                    for child in node.to.iter().copied() {
                        self.set_open(child, true);
                    }
                }

                ui.separator();
            }

            SubMenuButton::new("Sort children by...").ui(ui, |ui| {
                if ui.button("Seriation").clicked() {
                    self.requests
                        .push(InferenceRequest::seriate_children(weave, Some(node.id)));
                }

                if ui.button("Confidence").clicked() {
                    weave.sort_children_by(&node.id, sort::by_confidence);
                }

                if ui.button("Metadata").clicked() {
                    weave.sort_children_by(&node.id, sort::grouped);
                }

                if ui.button("Contents").clicked() {
                    weave.sort_children_by(&node.id, sort::by_contents);
                }

                if ui.button("Timestamp").clicked() {
                    weave.sort_children_by(&node.id, sort::by_timestamp);
                }
            });

            ui.separator();

            if ui.button("Delete all children").clicked() {
                for child in &node.to {
                    weave.remove(child);
                }
            }
        }

        if ui.button("Delete all siblings").clicked() {
            let siblings: Vec<ShortId> = weave
                .get_siblings(&node.id, true, false)
                .unwrap_or_default();

            for sibling in siblings {
                weave.remove(&sibling);
            }
        }

        if weave.is_mergeable_with_parent(&node.id) && ui.button("Merge with parent").clicked() {
            weave.merge_with_parent(&node.id);
        }

        ui.separator();

        if ui.button("Delete").clicked() {
            weave.remove(&node.id);
        }
    }
    pub fn document_context_menu(
        &mut self,
        weave: &mut LoggedTapestryWeave,
        ui: &mut Ui,
        flags: FlagSet<DocumentContextFlags>,
    ) {
        let style = ui.style_mut();
        style.wrap_mode = Some(TextWrapMode::Extend);

        let modifier_pressed = self.modifier_pressed(ui);

        if flags.contains(DocumentContextFlags::Roots) {
            let add_child_response = ui.button(if !modifier_pressed || weave.roots().is_empty() {
                "Create root"
            } else {
                "Create active root"
            });
            if add_child_response.clicked() {
                let identifier = self.generate_id(weave);
                let active = add_child_response.clicked_with_open_in_background()
                    || weave.roots().is_empty();

                if weave.insert_deduplicated(empty_user_node(
                    identifier,
                    [],
                    [],
                    active,
                    self.user.clone(),
                )) && active
                {
                    self.cursor = Some(identifier);
                }
            };

            if !weave.roots().is_empty() {
                ui.separator();

                SubMenuButton::new("Sort roots by...").ui(ui, |ui| {
                    if ui.button("Seriation").clicked() {
                        self.requests
                            .push(InferenceRequest::seriate_children(weave, None));
                    }

                    if ui.button("Confidence").clicked() {
                        weave.sort_roots_by(sort::by_confidence);
                    }

                    if ui.button("Metadata").clicked() {
                        weave.sort_roots_by(sort::grouped);
                    }

                    if ui.button("Contents").clicked() {
                        weave.sort_roots_by(sort::by_contents);
                    }

                    if ui.button("Timestamp").clicked() {
                        weave.sort_roots_by(sort::by_timestamp);
                    }
                });
            }
        }

        if flags.contains(DocumentContextFlags::Bookmarks) {
            if flags.contains(DocumentContextFlags::Roots) {
                ui.separator();
            }

            SubMenuButton::new("Sort bookmarks by...").ui(ui, |ui| {
                if ui.button("Seriation").clicked() {
                    self.requests.push(InferenceRequest::seriate_bookmarks());
                }

                if ui.button("Confidence").clicked() {
                    weave.sort_bookmarks_by(sort::by_confidence);
                }

                if ui.button("Metadata").clicked() {
                    weave.sort_bookmarks_by(sort::grouped);
                }

                if ui.button("Contents").clicked() {
                    weave.sort_bookmarks_by(sort::by_contents);
                }

                if ui.button("Timestamp").clicked() {
                    weave.sort_bookmarks_by(sort::by_timestamp);
                }
            });
        }

        // TODO
    }
    pub fn node_hover_tooltip(
        &mut self,
        ui: &mut Ui,
        node: &TapestryNode,
        token_index: Option<usize>,
        token_flags: FlagSet<TokenTooltipFlags>,
    ) {
        if let InnerNodeContent::Tokens(tokens) = &node.contents.content
            && let Some(token_index) = token_index.or((tokens.len() == 1).then_some(0))
            && let Some(token) = tokens.get(token_index)
        {
            if let Some(action) = self.token_tooltip(token, ui, token_flags) {
                self.pending_token_action = Some((node.id, token_index, action));
            }
            ui.separator();
        }

        self.node_tooltip(node, ui);
    }
    pub fn node_tooltip(&mut self, node: &TapestryNode, ui: &mut Ui) {
        ui.set_max_width(ui.spacing().tooltip_width);

        let modifier_pressed = self.modifier_pressed(ui);
        let color = self.creator_color(ui, node);

        match &node.contents.creator {
            Creator::Model(model) => {
                let label = model
                    .as_ref()
                    .map(|m| m.label.deref())
                    .unwrap_or(UNKNOWN_MODEL_LABEL);

                if let Some(color) = color {
                    ui.colored_label(color, label);
                } else {
                    ui.label(label);
                }
            }
            Creator::User(user) => {
                ui.label(RichText::new("USER").small());

                if let Some(user) = user {
                    if let Some(color) = color {
                        ui.colored_label(color, &user.label);
                    } else {
                        ui.label(&user.label);
                    }
                }
            }
            Creator::Unknown => {}
        }

        if node.contents.creator.is_model() && node.contents.modified {
            ui.label("modified: true");
        }

        for (key, value) in &node.contents.metadata {
            ui.label(format!("{key}: {value}"));
        }

        if let Creator::Model(Some(model)) = &node.contents.creator {
            if let Some(finish_reason) = &model.finish_reason {
                ui.label(format!("finish_reason: {}", finish_reason));
            }
            if modifier_pressed {
                if let Some(seed) = model.seed {
                    ui.label(format!("seed: {}", seed));
                }
                if let Some(system_fingerprint) = &model.system_fingerprint {
                    ui.label(format!("system_fingerprint: {}", system_fingerprint));
                }
            }
        }

        if let Some(mean_logprob) = node.contents.content.calculate_average_logprob()
            && let Some(cum_logprob) = node.contents.content.calculate_cumulative_logprob()
            && let Some(tokens) = node.contents.content.token_count()
            && mean_logprob.is_finite()
            && cum_logprob.is_finite()
        {
            if modifier_pressed {
                ui.label(format!(
                    "logprobs: (μ = {:.4} ({:.2}%), sum = {:.4}, n = {})",
                    mean_logprob,
                    mean_logprob.exp() * 100.0,
                    cum_logprob,
                    tokens
                ));

                if let Some(mean_entropy) = node.contents.content.calculate_average_entropy()
                    && mean_entropy.is_finite()
                {
                    ui.label(format!(
                        "entropy: (μ = {:.2} bits ({:.2} nats))",
                        mean_entropy as f64 / f64::ln(2.0),
                        mean_entropy
                    ));
                }
            }

            if let Some((confidence, confidence_k, confidence_n)) =
                node.contents.content.calculate_confidence()
                && confidence.is_finite()
            {
                ui.label(format!(
                    "confidence: {:.2} (k = {}, n = {})",
                    confidence, confidence_k, confidence_n
                ));
            }
        }

        if modifier_pressed {
            let parents = format_large_number(node.from.len(), "parent", "parents");
            let children = format_large_number(node.to.len(), "child", "children");

            match (node.from.is_empty(), node.to.is_empty()) {
                (true, true) => {}
                (true, false) => {
                    ui.label(children);
                }
                (false, true) => {
                    ui.label(parents);
                }
                (false, false) => {
                    ui.label(format!("{parents}, {children}"));
                }
            }
        }

        if node.contents.timestamp != Zoned::default() || modifier_pressed {
            ui.label(
                node.contents
                    .timestamp
                    .strftime("%m/%d/%Y %I:%M:%S %p")
                    .to_string(),
            );
        }
    }
    pub fn token_tooltip(
        &mut self,
        token: &InnerNodeToken,
        ui: &mut Ui,
        flags: FlagSet<TokenTooltipFlags>,
    ) -> Option<TokenAction> {
        if flags.contains(TokenTooltipFlags::Counterfactual)
            && token.counterfactual.len() > 1
            && !token.is_modified()
        {
            let mut choice = None;
            //let mut reroute = false;

            ScrollArea::horizontal().animated(false).show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (index, counterfactual) in token.counterfactual.iter().enumerate() {
                        let Some(logprob) = counterfactual.logprob.filter(|l| l.is_finite()) else {
                            continue;
                        };

                        let response = ui
                            .button(
                                if let Ok(string) = str::from_utf8(&counterfactual.bytes) {
                                    RichText::new(format!(
                                        "{string:#?}\n({:.2}%)",
                                        logprob.exp() * 100.0
                                    ))
                                } else {
                                    RichText::new(format!(
                                        "{:?}\n({:.2}%)",
                                        counterfactual.bytes,
                                        logprob.exp() * 100.0
                                    ))
                                }
                                .monospace(),
                            )
                            .on_hover_ui(|ui| {
                                ui.label(format!(
                                    "probability: {:.2}% [{:.4}]",
                                    logprob.exp() * 100.0,
                                    logprob
                                ));

                                if let Some(id) = counterfactual.id {
                                    ui.label(format!("id: {}", id));
                                }
                            });

                        if response.clicked() {
                            choice = Some(index);
                            //reroute = response.clicked_with_open_in_background();
                        }
                    }
                })
            });

            if let Some(choice) = choice {
                ui.request_discard("Token action selected");
                return Some(TokenAction::SelectCounterfactual(
                    choice, false, /*reroute*/
                ));
            }

            ui.separator();
        }

        if !token.is_modified() {
            if flags.contains(TokenTooltipFlags::Contents) {
                ui.label(
                    if let Ok(string) = str::from_utf8(&token.bytes) {
                        RichText::new(format!("{string:#?}"))
                    } else {
                        RichText::new(format!("{:?}", token.bytes))
                    }
                    .monospace(),
                );
            }
        } else {
            if flags.contains(TokenTooltipFlags::WarnModified) {
                ui.colored_label(ui.visuals().warn_fg_color, "modified: true");
            }
            if flags.contains(TokenTooltipFlags::Counterfactual)
                && let OriginalToken::Known {
                    bytes: original, ..
                } = &token.original
                && original != &token.bytes
                && ui
                    .horizontal(|ui| {
                        ui.label("original:");
                        ui.button(
                            if let Ok(string) = str::from_utf8(original) {
                                RichText::new(format!("{string:#?}"))
                            } else {
                                RichText::new(format!("{:?}", original))
                            }
                            .monospace(),
                        )
                        .clicked()
                    })
                    .inner
            {
                ui.request_discard("Token action selected");
                return Some(TokenAction::RestoreOriginal);
            }
        }

        if let Some(logprob) = token.logprob
            && logprob.is_finite()
        {
            ui.label(format!(
                "probability: {:.2}% [{:.4}]",
                logprob.exp() * 100.0,
                logprob
            ));
        }

        if let Some(entropy) = token.entropy
            && entropy.is_finite()
        {
            ui.label(format!(
                "entropy: {:.2} bits ({:.2} nats)",
                entropy / f32::ln(2.0),
                entropy
            ));
        } else if token.counterfactual.len() >= 20
            && let Some(entropy) =
                CounterfactualToken::calculate_entropy(token.counterfactual.iter())
        {
            ui.label(format!(
                "entropy (estimate): {:.2} bits ({:.2} nats)",
                entropy / f64::ln(2.0),
                entropy
            ));
        }

        if let Some((confidence, confidence_k)) = token.calculate_confidence()
            && confidence.is_finite()
        {
            ui.label(format!(
                "confidence: {:.2} (k = {})",
                confidence, confidence_k
            ));
        }

        if let Some(id) = token.id
            && !token.is_modified()
        {
            ui.label(format!("id: {}", id));
        }

        None
    }
    pub fn node_buttons(
        &mut self,
        weave: &mut LoggedTapestryWeave,
        node: &TapestryNode,
        ui: &mut Ui,
        flags: FlagSet<ButtonFlags>,
    ) {
        let modifier_pressed = self.modifier_pressed(ui);

        if flags.contains(ButtonFlags::Rtl) {
            if flags.contains(ButtonFlags::Collapse) {
                let is_open = self.is_open(&node.id);

                let label = if is_open { "\u{E43C}" } else { "\u{E43E}" };
                let hover_text = if is_open {
                    "Collapse node"
                } else {
                    "Expand node"
                };
                if ui.button(label).on_hover_text(hover_text).clicked() {
                    self.set_open(node.id, !is_open);
                };
            }

            if flags.contains(ButtonFlags::Delete)
                && ui.button("\u{E28F}").on_hover_text("Delete node").clicked()
            {
                weave.remove(&node.id);
            };

            if flags.contains(ButtonFlags::Bookmark) {
                let bookmark_label = if node.bookmarked {
                    "\u{E23C}"
                } else {
                    "\u{E23d}"
                };
                let bookmark_hover_text = if node.bookmarked {
                    "Remove bookmark"
                } else {
                    "Bookmark node"
                };
                if ui
                    .button(bookmark_label)
                    .on_hover_text(bookmark_hover_text)
                    .clicked()
                {
                    weave.set_bookmarked(&node.id, !node.bookmarked);
                };
            }

            if flags.contains(ButtonFlags::Add) {
                let add_response =
                    ui.button("\u{E40C}")
                        .on_hover_text(if !modifier_pressed || node.active {
                            "Add node"
                        } else {
                            "Add active node"
                        });
                if add_response.clicked() {
                    let identifier = self.generate_id(weave);
                    let active = add_response.clicked_with_open_in_background() || node.active;

                    if weave.insert_deduplicated(empty_user_node(
                        identifier,
                        [node.id],
                        [],
                        active,
                        self.user.clone(),
                    )) {
                        if active {
                            self.cursor = Some(identifier);
                        }

                        self.set_open(node.id, true);
                    }
                };
            }

            if flags.contains(ButtonFlags::Generate) {
                let generate_response = ui.button("\u{E5CE}").on_hover_text(if !modifier_pressed {
                    "Generate completions"
                } else {
                    "Generate completions & focus node"
                });
                if generate_response.clicked() {
                    let prefix = PromptSegment::from_contents(weave.path_content(&node.id)); // TODO: take prefix as argument

                    self.requests.push(InferenceRequest::generate(
                        weave,
                        Some(node.id),
                        None,
                        prefix,
                        None,
                        None,
                    ));

                    if generate_response.clicked_with_open_in_background() {
                        weave.set_active_tree_semantics(&node.id, true);
                        self.cursor = Some(node.id);
                    }

                    self.set_open(node.id, true);
                }
            }

            if flags.contains(ButtonFlags::Merge)
                && weave.is_mergeable_with_parent(&node.id)
                && ui
                    .button("\u{E43F}")
                    .on_hover_text("Merge node with parent")
                    .clicked()
            {
                weave.merge_with_parent(&node.id);
            };

            if flags.contains(ButtonFlags::Hoist)
                && node.from.len() == 1
                && ui
                    .button("\u{E042}")
                    .on_hover_text("Show parents")
                    .clicked()
            {
                self.cursor = Some(node.from.first().copied().unwrap());
            };
        } else {
            if flags.contains(ButtonFlags::Hoist)
                && node.from.len() == 1
                && ui
                    .button("\u{E042}")
                    .on_hover_text("Show parents")
                    .clicked()
            {
                self.cursor = Some(node.from.first().copied().unwrap());
            };

            if flags.contains(ButtonFlags::Merge)
                && weave.is_mergeable_with_parent(&node.id)
                && ui
                    .button("\u{E43F}")
                    .on_hover_text("Merge node with parent")
                    .clicked()
            {
                weave.merge_with_parent(&node.id);
            };

            if flags.contains(ButtonFlags::Generate) {
                let generate_response = ui.button("\u{E5CE}").on_hover_text(if !modifier_pressed {
                    "Generate completions"
                } else {
                    "Generate completions & focus node"
                });
                if generate_response.clicked() {
                    let prefix = PromptSegment::from_contents(weave.path_content(&node.id)); // TODO: take prefix as argument

                    self.requests.push(InferenceRequest::generate(
                        weave,
                        Some(node.id),
                        None,
                        prefix,
                        None,
                        None,
                    ));

                    if generate_response.clicked_with_open_in_background() {
                        weave.set_active_tree_semantics(&node.id, true);
                        self.cursor = Some(node.id);
                    }

                    self.set_open(node.id, true);
                }
            }

            if flags.contains(ButtonFlags::Add) {
                let add_response =
                    ui.button("\u{E40C}")
                        .on_hover_text(if !modifier_pressed || node.active {
                            "Add node"
                        } else {
                            "Add active node"
                        });
                if add_response.clicked() {
                    let identifier = self.generate_id(weave);
                    let active = add_response.clicked_with_open_in_background() || node.active;

                    if weave.insert_deduplicated(empty_user_node(
                        identifier,
                        [node.id],
                        [],
                        active,
                        self.user.clone(),
                    )) {
                        if active {
                            self.cursor = Some(identifier);
                        }

                        self.set_open(node.id, true);
                    }
                };
            }

            if flags.contains(ButtonFlags::Bookmark) {
                let bookmark_label = if node.bookmarked {
                    "\u{E23C}"
                } else {
                    "\u{E23d}"
                };
                let bookmark_hover_text = if node.bookmarked {
                    "Remove bookmark"
                } else {
                    "Bookmark node"
                };
                if ui
                    .button(bookmark_label)
                    .on_hover_text(bookmark_hover_text)
                    .clicked()
                {
                    weave.set_bookmarked(&node.id, !node.bookmarked);
                };
            }

            if flags.contains(ButtonFlags::Delete)
                && ui.button("\u{E28F}").on_hover_text("Delete node").clicked()
            {
                weave.remove(&node.id);
            };

            if flags.contains(ButtonFlags::Collapse) {
                let is_open = self.is_open(&node.id);

                let label = if is_open { "\u{E43C}" } else { "\u{E43E}" };
                let hover_text = if is_open {
                    "Collapse node"
                } else {
                    "Expand node"
                };
                if ui.button(label).on_hover_text(hover_text).clicked() {
                    self.set_open(node.id, !is_open);
                };
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GenerationMode {
    Automatic,
    AlwaysFIM,
    NeverFIM,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutFit {
    #[default]
    None,
    Cursor,
    Weave,
}

pub struct LabelOptions {
    pub buttons: FlagSet<ButtonFlags>,
    pub collapsing: bool,
    pub show_info: bool,
    pub autoscroll: Option<AutoscrollData>,
}

#[derive(Debug, Clone, Copy)]
pub struct AutoscrollData {
    max_autoscroll_height: f32,
    override_modifier: bool,
}

impl AutoscrollData {
    pub fn new(ui: &Ui, weave_ui: &WeaveUi) -> Self {
        Self {
            max_autoscroll_height: ui.available_size_before_wrap().y,
            override_modifier: weave_ui.override_modifier,
        }
    }
    pub fn allows(&self, ui: &Ui, height: f32) -> bool {
        self.max_autoscroll_height >= height
            && !(ui.input(|input| input.modifiers.any()) && !self.override_modifier)
    }
}

#[derive(Default, Debug)]
pub struct PendingText {
    pub buffer: String,
    pub dirty: bool,
    pub discarded: bool,
}

impl PendingText {
    pub fn discard(&mut self) {
        self.discarded = mem::take(&mut self.dirty);
    }
    pub fn apply(&mut self) -> Option<&String> {
        mem::take(&mut self.dirty).then_some(&self.buffer)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenAction {
    SelectCounterfactual(usize, bool),
    RestoreOriginal,
}

flags! {
    pub enum ButtonFlags: u8 {
        Rtl,
        Hoist,
        Merge,
        Generate,
        Add,
        Bookmark,
        Delete,
        Collapse,
    }
    pub enum TextFlags: u8 {
        EmptyNotice,
        FirstTokenBytes,
    }
    pub enum TokenTooltipFlags: u8 {
        WarnModified,
        Counterfactual, // TODO: ensure consistent & sane flag definition
        Contents,
    }
    pub enum DocumentContextFlags: u8 {
        Roots,
        Bookmarks,
    }
}

fn find_split_start(
    weave: &LoggedTapestryWeave,
    node: ShortId,
    prefix: &[InnerNodeToken],
    target: &InnerNodeToken,
    offset: usize,
) -> Option<(ShortId, usize)> {
    let mut stack = vec![(node, prefix, offset)];
    let mut visited = HashSet::new();

    while let Some((node, mut tokens, mut remaining)) = stack.pop() {
        if !visited.insert((node, remaining)) {
            continue;
        }

        while remaining > 0
            && let Some((token, tail)) = tokens.split_last()
            && let OriginalToken::Known { bytes, id, offset } = &token.original
            && bytes == &target.bytes
            && id == &target.id
            && !token.bytes.is_empty()
            && offset + token.bytes.len() == remaining
        {
            remaining = *offset;
            tokens = tail;
        }

        if remaining == 0 {
            return Some((node, tokens.len()));
        }

        if tokens.is_empty() {
            stack.extend(
                weave
                    .get_parents(&node)
                    .into_iter()
                    .flatten()
                    .rev()
                    .filter_map(|&parent| {
                        Some((
                            parent,
                            match &weave.get_contents(&parent)?.content {
                                InnerNodeContent::Tokens(tokens) => tokens.deref(),
                                content if content.is_empty() => &[],
                                _ => return None,
                            },
                            remaining,
                        ))
                    }),
            );
        }
    }

    None
}

fn find_split_end(
    weave: &LoggedTapestryWeave,
    node: ShortId,
    index: usize,
    target: &InnerNodeToken,
    offset: usize,
) -> Option<(ShortId, usize)> {
    let mut stack = vec![(node, index, offset)];
    let mut visited = HashSet::new();

    while let Some((node, mut index, mut position)) = stack.pop() {
        if !visited.insert((node, position)) {
            continue;
        }

        let tokens = match weave.get_contents(&node).map(|c| &c.content) {
            Some(InnerNodeContent::Tokens(tokens)) => tokens.deref(),
            Some(content) if content.is_empty() => &[],
            _ => continue,
        };

        while let Some(token) = tokens.get(index)
            && let OriginalToken::Known { bytes, id, offset } = &token.original
            && bytes == &target.bytes
            && id == &target.id
            && !token.bytes.is_empty()
            && offset == &position
        {
            position += token.bytes.len();

            if position == target.bytes.len() {
                return Some((node, index));
            }

            index += 1;
        }

        if index == tokens.len() && position < target.bytes.len() {
            stack.extend(
                weave
                    .get_children(&node)
                    .into_iter()
                    .flatten()
                    .rev()
                    .map(|&child| (child, 0, position)),
            );
        }
    }

    None
}
