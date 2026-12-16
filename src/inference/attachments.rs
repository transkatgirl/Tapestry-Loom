use eframe::egui::Ui;
use serde::{Deserialize, Serialize};
use tapestry_weave::universal_weave::indexmap::IndexSet;
use ulid::Ulid;

use crate::settings::SettingsShared;

#[derive(Serialize, Deserialize, Default, Debug, Clone, PartialEq, Eq)]
pub struct ModelAttachments {
    attachments: IndexSet<String>,
}

impl ModelAttachments {
    pub fn ui<'a>(
        &mut self,
        shared: &mut SettingsShared,
        ui: &mut Ui,
        model: &Ulid,
        options: impl Iterator<Item = &'a str>,
    ) {
        for option in options {
            if self.attachments.contains(option) {
                if ui.button(format!("Remove {option}")).clicked() {
                    // TODO
                }
            } else {
                if ui.button(format!("Attach {option}")).clicked() {
                    // TODO
                }
            }
        }
    }
    pub fn contains(&self, name: &str) -> bool {
        self.attachments.contains(name)
    }
}
