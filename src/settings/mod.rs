use std::{cell::RefCell, path::PathBuf, rc::Rc, sync::Arc};

use eframe::egui::{Context, Frame, ScrollArea, Ui, WidgetText};
#[cfg(feature = "donation-link")]
use eframe::egui::{Layout, OpenUrl, Sides};
use egui_notify::{Toast, Toasts};
use log::debug;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tokio::runtime::Runtime;

use crate::{
    AppShared,
    common::view::{Edit, View},
    inference::{InferenceEngine, InferenceEngineSettings},
    settings::{
        document::DocumentSettings, interface::InterfaceSettings, migrations::try_legacy_formats,
        shortcuts::ShortcutSettings,
    },
};

mod document;
pub mod interface;
mod migrations;
pub mod shortcuts;

#[derive(Debug)]
pub struct SettingsView {
    first_frame: bool,
    visible: bool,
    last_zoom: f32,
}

impl Default for SettingsView {
    fn default() -> Self {
        Self {
            first_frame: true,
            visible: false,
            last_zoom: InterfaceSettings::default().scale,
        }
    }
}

impl View<AppShared> for SettingsView {
    fn title(&self, _shared: &AppShared) -> WidgetText {
        WidgetText::Text("\u{E154} Settings".to_string())
    }
    fn logic(&mut self, shared: &mut AppShared, _force_close: impl FnOnce(), ctx: &Context) {
        if self.first_frame {
            shared.settings.interface.apply(ctx);
            self.first_frame = false;
        }

        if self.last_zoom != ctx.zoom_factor() {
            self.last_zoom = ctx.zoom_factor();
            shared.settings.interface.scale = self.last_zoom;
        }

        if !self.visible {
            shared.settings.shortcuts.update(&mut shared.shortcuts, ctx);
            shared
                .settings
                .interface
                .editor
                .update(shared.shortcuts.editor);
        } else {
            self.visible = false;
        }
    }
    fn ui(&mut self, shared: &mut AppShared, ui: &mut Ui) {
        ScrollArea::both()
            .auto_shrink(false)
            .animated(false)
            .show(ui, |ui| {
                Frame::new()
                    .outer_margin(ui.style().spacing.menu_margin)
                    .show(ui, |ui| {
                        shared.settings.ui(
                            &mut SettingsShared {
                                runtime: &shared.runtime,
                                storage_dir: &shared.storage_dir,
                                async_toasts: &shared.async_toasts,
                                inference: &mut shared.inference,
                                toasts: &mut shared.toasts,
                            },
                            ui,
                        );
                    })
            });

        self.visible = true;
        ShortcutSettings::clear(&mut shared.shortcuts);
    }
}

pub struct SettingsShared<'a> {
    pub runtime: &'a Arc<Runtime>,
    pub storage_dir: &'a PathBuf,
    pub async_toasts: &'a Arc<Mutex<Vec<Toast>>>,

    pub inference: &'a mut InferenceEngine,
    pub toasts: &'a mut Toasts,
}

#[derive(Serialize, Deserialize, Default, Debug)]
pub struct Settings {
    pub interface: InterfaceSettings,
    pub documents: DocumentSettings,
    pub inference: Rc<RefCell<InferenceEngineSettings>>,
    pub shortcuts: ShortcutSettings,
}

impl Settings {
    pub fn deserialize(data: &str) -> ron::error::SpannedResult<Self> {
        if let Ok(output) = try_legacy_formats(data) {
            debug!("Migrated settings from older format");
            return Ok(output);
        }

        ron::from_str(data)
    }
    pub fn serialize(&self) -> ron::error::Result<String> {
        ron::to_string(self)
    }
}

impl Edit<SettingsShared<'_>> for Settings {
    fn ui(&mut self, shared: &mut SettingsShared, ui: &mut Ui) {
        #[cfg(feature = "donation-link")]
        Sides::new().show(
            ui,
            |ui| {
                ui.with_layout(Layout::default(), |ui| {
                    ui.heading("Interface");
                    self.interface.ui(shared, ui);
                });
            },
            |ui| {
                let response = ui.button("\u{E2D7} Donate").on_hover_text("Tapestry Loom is free to use, but it isn't free to make. Please consider donating to help make further development possible.");

                if response.clicked() {
                    ui.ctx().open_url(OpenUrl {
                        url: env!("DONATION_LINK").to_string(),
                        new_tab: response.clicked_with_open_in_background(),
                    });
                }
            },
        );

        #[cfg(not(feature = "donation-link"))]
        {
            ui.heading("Interface");
            self.interface.ui(shared, ui);
        }

        ui.separator();
        ui.heading("Inference");
        self.inference.borrow_mut().ui(shared, ui);
        ui.separator();
        ui.heading("Document");
        self.documents.ui(shared, ui);
        ui.separator();
        ui.heading("Shortcuts");
        self.shortcuts.ui(shared, ui);
        ui.separator();
        ui.hyperlink_to(
            format!("Tapestry Loom v{} by transkatgirl", env!("BUILD_VERSION")),
            env!("CARGO_PKG_HOMEPAGE"),
        );

        #[cfg(debug_assertions)]
        ui.weak(format!(
            "storage_dir: {}",
            shared.storage_dir.to_string_lossy()
        ));
    }
}
