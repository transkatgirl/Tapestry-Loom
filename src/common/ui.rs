use std::{hash::Hash, path::Path};

use color::{PremulColor, PremulRgba8, Srgb};
use eframe::egui::{
    Align, AreaState, Color32, Context, Event, Frame, Id, InnerResponse, InputState, Key,
    KeyboardShortcut, Layout, Modifiers, Order, Pos2, Rect, Response, RichText, Sense, TextEdit,
    Tooltip, Ui, UiBuilder, Vec2, Widget,
    color_picker::{Alpha, color_edit_button_srgba},
    vec2,
};
use egui_keybind_fork::Keybind;
use flagset::FlagSet;
use tapestry_weave::{
    unicode_segmentation::{GraphemeIndices, UnicodeSegmentation},
    universal_weave::indexmap::IndexMap,
};
use unicode_general_category::{GeneralCategory, get_general_category};

/*pub fn clicked_rising_edge(response: &Response) -> bool {
    // egui default is falling-edge
    // See also: https://ux.stackexchange.com/questions/16066/what-to-consider-a-click
    response.flags.contains(Flags::FAKE_PRIMARY_CLICKED)
        || (response.flags.contains(Flags::CONTAINS_POINTER)
            && response
                .ctx
                .input(|i| i.pointer.button_pressed(PointerButton::Primary)))
}*/

pub fn hover_ui<R>(
    response: &Response,
    sticky: bool,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<InnerResponse<R>> {
    let pointer_over_tooltip = sticky
        && response.is_tooltip_open()
        && AreaState::load(
            &response.ctx,
            Tooltip::next_tooltip_id(&response.ctx, response.id),
        )
        .is_some_and(|area| {
            response
                .ctx
                .input(|i| i.pointer.hover_pos())
                .is_some_and(|pos| area.rect().contains(pos))
        });

    let mut tooltip = Tooltip::for_widget(response);

    tooltip.popup = tooltip.popup.open(
        response.enabled()
            && (pointer_over_tooltip || Tooltip::should_show_tooltip(response, true)),
    );

    tooltip.show(add_contents)
}

pub fn view_contains_pointer(ui: &Ui) -> bool {
    let Some(pointer) = ui.ctx().pointer_interact_pos() else {
        return false;
    };

    ui.clip_rect().contains(pointer) || tooltip_intersects(ui.ctx(), pointer, ui.clip_rect())
}

pub fn rect_contains_pointer(ctx: &Context, rect: Rect) -> bool {
    let Some(pointer) = ctx.pointer_latest_pos() else {
        return false;
    };

    rect.contains(pointer) || tooltip_intersects(ctx, pointer, rect)
}

fn tooltip_intersects(ctx: &Context, pointer: Pos2, rect: Rect) -> bool {
    ctx.layer_id_at(pointer).is_some_and(|layer| {
        layer.order == Order::Tooltip
            && AreaState::load(ctx, layer.id).is_some_and(|area| area.rect().intersects(rect))
    })
}

// Copied from egui source code and modified to use Modifiers::matches_exact()
pub fn count_and_consume_key(
    input: &mut InputState,
    modifiers: Modifiers,
    logical_key: Key,
) -> usize {
    let mut count = 0usize;

    input.events.retain(|event| {
        let is_match = matches!(
            event,
            Event::Key {
                key: ev_key,
                modifiers: ev_mods,
                pressed: true,
                ..
            } if *ev_key == logical_key && ev_mods.matches_exact(modifiers)
        );

        count += is_match as usize;

        !is_match
    });

    count
}

pub fn shortcut_ui(ui: &mut Ui, bind: &mut Option<KeyboardShortcut>, id: &str, label: &str) {
    ui.add(
        Keybind::new(bind, Id::unique(id))
            .with_text(label)
            .with_reset(None)
            .with_reset_key(Some(Key::Escape)),
    );
}

pub fn update_shortcut_flag<T>(
    input: &mut InputState,
    shortcuts: &mut FlagSet<T>,
    shortcut: &Option<KeyboardShortcut>,
    flag: T,
) where
    T: flagset::Flags,
{
    if let Some(shortcut) = shortcut
        && consume_shortcut(input, shortcut)
    {
        *shortcuts |= flag;
    }
}

// Copied from egui source code
fn consume_shortcut(input: &mut InputState, shortcut: &KeyboardShortcut) -> bool {
    let KeyboardShortcut {
        modifiers,
        logical_key,
    } = *shortcut;
    count_and_consume_key(input, modifiers, logical_key) > 0
}

pub fn update_shortcut_flag_held<T>(
    input: &mut InputState,
    shortcuts: &mut FlagSet<T>,
    shortcut: &Option<KeyboardShortcut>,
    flag: T,
) where
    T: flagset::Flags,
{
    if let Some(shortcut) = shortcut
        && is_shortcut_pressed(input, shortcut)
    {
        *shortcuts |= flag;
    }
}

fn is_shortcut_pressed(input: &InputState, shortcut: &KeyboardShortcut) -> bool {
    let KeyboardShortcut {
        modifiers,
        logical_key,
    } = *shortcut;
    input.modifiers.matches_exact(modifiers)
        && input.keys_down.contains(&logical_key)
        && input.keys_down.iter().copied().all(|key| {
            key == logical_key
                || matches!(
                    key,
                    Key::ShiftLeft
                        | Key::ShiftRight
                        | Key::ControlLeft
                        | Key::ControlRight
                        | Key::AltLeft
                        | Key::AltRight
                        | Key::SuperLeft
                        | Key::SuperRight
                )
        })
}

pub fn listing<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> InnerResponse<R> {
    Frame::new()
        .outer_margin(ui.style().spacing.menu_spacing)
        .show(ui, add_contents)
}

pub fn with_context_menu<R>(
    ui: &mut Ui,
    add_contents: impl FnOnce(&mut Ui) -> R,
    add_context_contents: impl FnOnce(&mut Ui),
) -> InnerResponse<R> {
    let response = ui.scope_builder(UiBuilder::new().sense(Sense::CLICK), add_contents);
    response.response.context_menu(add_context_contents);
    response
}

pub fn abbreviate_path<'a>(root: &Path, path: &'a Path) -> &'a Path {
    path.strip_prefix(root).unwrap_or(path)
}

pub fn format_large_number(number: usize, singular_suffix: &str, plural_suffix: &str) -> String {
    if number >= 100_000_000 {
        format!("{:.0}M {plural_suffix}", number as f32 / 1_000_000.0)
    } else if number >= 1_000_000 {
        format!("{:.1}M {plural_suffix}", number as f32 / 1_000_000.0)
    } else if number >= 100_000 {
        format!("{:.0}k {plural_suffix}", number as f32 / 1_000.0)
    } else if number >= 1_000 {
        format!("{:.1}k {plural_suffix}", number as f32 / 1_000.0)
    } else if number == 1 {
        format!("1 {singular_suffix}")
    } else {
        format!("{} {plural_suffix}", number)
    }
}

pub fn format_large_number_detailed(
    number: usize,
    singular_suffix: &str,
    plural_suffix: &str,
) -> String {
    if number >= 100_000_000 {
        format!("{:.0}M {plural_suffix}", number as f32 / 1_000_000.0)
    } else if number >= 10_000_000 {
        format!("{:.1}M {plural_suffix}", number as f32 / 1_000_000.0)
    } else if number >= 1_000_000 {
        format!("{:.2}M {plural_suffix}", number as f32 / 1_000_000.0)
    } else if number >= 10_000 {
        format!("{:.1}k {plural_suffix}", number as f32 / 1_000.0)
    } else if number == 1 {
        format!("1 {singular_suffix}")
    } else {
        format!("{} {plural_suffix}", number)
    }
}

pub fn format_file_size(size: usize) -> String {
    if size >= 100_000_000_000 {
        format!("{:.0} GB", size as f32 / 1_000_000_000.0)
    } else if size >= 1_000_000_000 {
        format!("{:.1} GB", size as f32 / 1_000_000_000.0)
    } else if size >= 100_000_000 {
        format!("{:.0} MB", size as f32 / 1_000_000.0)
    } else if size >= 1_000_000 {
        format!("{:.1} MB", size as f32 / 1_000_000.0)
    } else if size >= 100_000 {
        format!("{:.0} kB", size as f32 / 1_000.0)
    } else if size >= 1_000 {
        format!("{:.1} kB", size as f32 / 1_000.0)
    } else {
        format!("{} bytes", size)
    }
}

/*pub fn change_color_alpha(color: Color32, alpha: f32) -> Color32 {
    let color = PremulColor::from(PremulRgba8::from_u8_array(color.to_array()))
        .un_premultiply()
        .with_alpha(alpha)
        .premultiply()
        .to_rgba8()
        .to_u8_array();

    Color32::from_rgba_premultiplied(color[0], color[1], color[2], color[3])
}*/

pub fn multiply_color_alpha(color: Color32, rhs: f32) -> Color32 {
    let color = PremulColor::from(PremulRgba8::from_u8_array(color.to_array()))
        .un_premultiply()
        .multiply_alpha(rhs)
        .premultiply()
        .to_rgba8()
        .to_u8_array();

    Color32::from_rgba_premultiplied(color[0], color[1], color[2], color[3])
}

pub fn overlay_colors(bottom: Color32, top: Color32, alpha: f32) -> Color32 {
    let bottom = PremulColor::<Srgb>::from(PremulRgba8::from_u8_array(bottom.to_array()));
    let top = PremulColor::<Srgb>::from(PremulRgba8::from_u8_array(top.to_array()))
        .multiply_alpha(alpha.clamp(0.0, 1.0));

    let color = (top + bottom * (1.0 - top.components[3]))
        .to_rgba8()
        .to_u8_array();

    Color32::from_rgba_premultiplied(color[0], color[1], color[2], color[3])
}

/*pub fn into_oklch(color: Color32) -> AlphaColor<Oklch> {
    PremulColor::from(PremulRgba8::from_u8_array(color.to_array()))
        .un_premultiply()
        .convert::<Oklch>()
}

pub fn from_oklch(color: AlphaColor<Oklch>) -> Color32 {
    let color = color
        .convert::<Srgb>()
        .premultiply()
        .to_rgba8()
        .to_u8_array();

    Color32::from_rgba_premultiplied(color[0], color[1], color[2], color[3])
}*/

// Based on egui::widgets::Separator
pub fn label_separator(ui: &mut Ui, opacity: f32) {
    if opacity < f32::EPSILON {
        return;
    }

    let available_space = if ui.is_sizing_pass() {
        Vec2::ZERO
    } else {
        ui.available_size_before_wrap()
    };

    let size = vec2(available_space.x, 0.0);

    let (rect, response) = ui.allocate_at_least(size, Sense::empty());

    if ui.is_rect_visible(response.rect) {
        let mut stroke = ui.visuals().widgets.noninteractive.bg_stroke;
        stroke.color = multiply_color_alpha(stroke.color, opacity);
        let painter = ui.painter();

        painter.hline(rect.left()..=rect.right(), rect.center().y, stroke);
    }
}

pub fn colored_text(text: &str, color: Option<Color32>) -> RichText {
    let text = RichText::new(text);

    match color {
        Some(color) => text.color(color),
        None => text,
    }
}

pub fn config_map(
    ui: &mut Ui,
    value: &mut Vec<(String, String)>,
    key_width: f32,
    value_width: f32,
) -> bool {
    let mut changed = false;
    let mut remove = None;

    let key_width = ui.spacing().text_edit_width * key_width;
    let value_width = ui.spacing().text_edit_width * value_width;

    for (index, (key, value)) in value.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            changed |= TextEdit::singleline(key)
                .hint_text("key")
                .desired_width(key_width)
                .ui(ui)
                .changed();
            changed |= TextEdit::singleline(value)
                .hint_text("value")
                .desired_width(value_width)
                .ui(ui)
                .changed();
            if ui.button("\u{E28F}").on_hover_text("Remove item").clicked() {
                remove = Some(index);
            }
        });
    }

    if let Some(remove) = remove {
        value.remove(remove);
        changed = true;
    }

    if ui.button("\u{E13D}").on_hover_text("Add item").clicked() {
        value.push((String::new(), String::new()));
        changed = true;
    }

    changed
}

pub fn config_list(
    ui: &mut Ui,
    value: &mut Vec<String>,
    hint_text: &str,
    new_item_text: Option<&str>,
    item_width: f32,
) -> bool {
    let mut changed = false;
    let mut remove = None;

    let item_width = ui.spacing().text_edit_width * item_width;

    for (index, item) in value.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            changed |= TextEdit::singleline(item)
                .hint_text(hint_text)
                .desired_width(item_width)
                .ui(ui)
                .changed();
            if ui.button("\u{E28F}").on_hover_text("Remove item").clicked() {
                remove = Some(index);
            }
        });
    }

    if let Some(remove) = remove {
        value.remove(remove);
        changed = true;
    }

    if ui.button("\u{E13D}").on_hover_text("Add item").clicked() {
        value.push(new_item_text.map(|s| s.to_string()).unwrap_or_default());
        changed = true;
    }

    changed
}

#[derive(Debug, Clone, Copy)]
pub enum ListAction {
    MoveUp(usize),
    MoveDown(usize),
    Copy(usize),
    Delete(usize),
}

impl ListAction {
    pub fn buttons(
        ui: &mut Ui,
        name: &str,
        index: usize,
        length: usize,
        action: &mut Option<Self>,
    ) {
        let mut buttons = [
            (
                index != 0,
                "\u{E44E}",
                format!("Move {name} up"),
                Self::MoveUp(index),
            ),
            (
                index + 1 != length,
                "\u{E44D}",
                format!("Move {name} down"),
                Self::MoveDown(index),
            ),
            (true, "\u{E09E}", format!("Copy {name}"), Self::Copy(index)),
            (
                true,
                "\u{E18E}",
                format!("Delete {name}"),
                Self::Delete(index),
            ),
        ];

        if ui.layout().prefer_right_to_left() {
            buttons.reverse();
        }

        for (visible, icon, hover_text, button_action) in buttons {
            if visible && ui.button(icon).on_hover_text(hover_text).clicked() {
                *action = Some(button_action);
            }
        }
    }
    pub fn apply<T: Clone>(self, items: &mut Vec<T>) {
        match self {
            Self::MoveUp(index) => items.swap(index, index - 1),
            Self::MoveDown(index) => items.swap(index, index + 1),
            Self::Copy(index) => items.insert(index, items[index].clone()),
            Self::Delete(index) => {
                items.remove(index);
            }
        }
    }
    pub fn apply_indexmap<K: Hash + Eq, T: Clone, F: FnMut(&T) -> K>(
        self,
        items: &mut IndexMap<K, T>,
        mut generate_key: F,
    ) {
        match self {
            Self::MoveUp(index) => items.swap_indices(index, index - 1),
            Self::MoveDown(index) => items.swap_indices(index, index + 1),
            Self::Copy(index) => {
                let value = items[index].clone();
                items.insert_before((index + 1).min(items.len()), generate_key(&value), value);
            }
            Self::Delete(index) => {
                items.shift_remove_index(index);
            }
        }
    }
}

pub fn list_item_buttons(
    ui: &mut Ui,
    name: &str,
    index: usize,
    length: usize,
    action: &mut Option<ListAction>,
) {
    ui.set_max_width(ui.min_rect().width());

    ui.horizontal_wrapped(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ListAction::buttons(ui, name, index, length, action);
        });
    });
}

pub fn label_editor(ui: &mut Ui, label: &mut String, hint_text: &str, color: &mut Option<Color32>) {
    ui.horizontal_wrapped(|ui| {
        let label_text_id = ui.label("Label:").id;

        TextEdit::singleline(label)
            .hint_text(hint_text)
            .ui(ui)
            .labelled_by(label_text_id);

        if let Some(label_color) = color {
            color_edit_button_srgba(ui, label_color, Alpha::Opaque).on_hover_text("Label color");
            if ui
                .button("\u{E148}")
                .on_hover_text("Remove label color")
                .clicked()
            {
                *color = None;
            }
        } else if ui
            .button("\u{E1DD}")
            .on_hover_text("Add label color")
            .clicked()
        {
            *color = Some(ui.style().visuals.hyperlink_color);
        }
    });
}

pub struct SectionBoundaries<'a> {
    text: &'a str,
    graphemes: GraphemeIndices<'a>,
    lower: usize,
    upper: usize,
}

impl<'a> SectionBoundaries<'a> {
    pub fn new(text: &'a str) -> Self {
        let mut graphemes = text.grapheme_indices(true);
        graphemes.next();

        let mut boundaries = Self {
            text,
            graphemes,
            lower: 0,
            upper: 0,
        };
        boundaries.upper = boundaries.next_boundary();
        boundaries
    }
    pub fn floor(&mut self, byte_index: usize) -> usize {
        self.seek(byte_index);
        self.lower
    }
    pub fn ceil(&mut self, byte_index: usize) -> usize {
        self.seek(byte_index);

        if byte_index <= self.lower {
            self.lower
        } else {
            self.upper
        }
    }
    fn seek(&mut self, byte_index: usize) {
        while self.lower < self.upper && self.upper <= byte_index {
            self.lower = self.upper;
            self.upper = self.next_boundary();
        }
    }
    fn next_boundary(&mut self) -> usize {
        self.graphemes
            .find(|(start, grapheme)| {
                self.text[..*start].ends_with('\n') || !grapheme.starts_with(is_combining_mark)
            })
            .map_or(self.text.len(), |(start, _)| start)
    }
}

// Based on epaint::text::unicode::is_combining_mark
fn is_combining_mark(char: char) -> bool {
    matches!(
        get_general_category(char),
        GeneralCategory::NonspacingMark
            | GeneralCategory::SpacingMark
            | GeneralCategory::EnclosingMark
    )
}
