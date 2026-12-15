use eframe::egui::{Context, KeyboardShortcut, TextStyle, Ui};
use flagset::{FlagSet, flags};
use serde::{Deserialize, Serialize};

use crate::{
    common::{
        ui::{shortcut_ui, update_shortcut_flag},
        view::Edit,
    },
    editor::settings::shortcuts::{
        ShortcutSettings as EditorShortcutSettings, Shortcuts as EditorShortcuts,
    },
    settings::SettingsShared,
};

#[derive(Serialize, Deserialize, Default, Debug)]
pub struct ShortcutSettings {
    #[serde(default)]
    pub global: GlobalShortcutSettings,

    #[serde(flatten)]
    pub editor: EditorShortcutSettings,
}

impl ShortcutSettings {
    pub fn clear(shortcuts: &mut Shortcuts) {
        GlobalShortcutSettings::clear(&mut shortcuts.global);
        EditorShortcutSettings::clear(&mut shortcuts.editor);
    }
    pub fn update(&mut self, shortcuts: &mut Shortcuts, ctx: &Context) {
        if ctx.memory(|memory| memory.top_modal_layer().is_some()) {
            ShortcutSettings::clear(shortcuts);
            return;
        }

        self.global.update(&mut shortcuts.global, ctx);
        self.editor.update(&mut shortcuts.editor, ctx);
    }
}

impl Edit<SettingsShared<'_>> for ShortcutSettings {
    fn ui(&mut self, shared: &mut SettingsShared, ui: &mut Ui) {
        ui.label("Press escape to clear a keybind.");
        self.editor.ui(shared, ui);
        ui.add_space(ui.text_style_height(&TextStyle::Body) * 0.5);
        self.global.ui(shared, ui);
    }
}

#[derive(Default, Debug)]
pub struct Shortcuts {
    pub global: FlagSet<GlobalShortcuts>,
    pub editor: FlagSet<EditorShortcuts>,
}

#[derive(Serialize, Deserialize, Default, Debug)]
pub struct GlobalShortcutSettings {
    #[serde(default)]
    save: Option<KeyboardShortcut>,
}

impl GlobalShortcutSettings {
    pub fn clear(shortcuts: &mut FlagSet<GlobalShortcuts>) {
        *shortcuts = FlagSet::<GlobalShortcuts>::empty();
    }
    pub fn update(&mut self, shortcuts: &mut FlagSet<GlobalShortcuts>, ctx: &Context) {
        Self::clear(shortcuts);

        ctx.input_mut(|input| {
            update_shortcut_flag(input, shortcuts, &self.save, GlobalShortcuts::Save);
        });
    }
}

impl Edit<SettingsShared<'_>> for GlobalShortcutSettings {
    fn ui(&mut self, _shared: &mut SettingsShared, ui: &mut Ui) {
        shortcut_ui(ui, &mut self.save, "keybind-save_all", "Save immediately");
    }
}

flags! {
    pub enum GlobalShortcuts: u16 {
        Save,
    }
}
