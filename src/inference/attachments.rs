use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};

use eframe::egui::{Spinner, Ui};
use log::error;
use serde::{Deserialize, Serialize};
use tokio::task::JoinHandle;
use ulid::Ulid;

use crate::settings::SettingsShared;

#[derive(Serialize, Deserialize, Default, Debug)]
pub struct ModelAttachments {
    attachments: HashSet<String>,

    #[serde(skip)]
    tasks: HashMap<String, JoinHandle<bool>>,
}

impl Clone for ModelAttachments {
    fn clone(&self) -> Self {
        Self {
            attachments: self.attachments.clone(),
            tasks: HashMap::new(),
        }
    }
    fn clone_from(&mut self, source: &Self) {
        self.attachments.clone_from(&source.attachments);
        self.tasks.clear();
    }
}

impl PartialEq for ModelAttachments {
    fn eq(&self, other: &Self) -> bool {
        self.attachments == other.attachments
    }
}

impl Eq for ModelAttachments {}

impl ModelAttachments {
    pub fn ui<'a>(
        &mut self,
        shared: &mut SettingsShared,
        ui: &mut Ui,
        model: &Ulid,
        options: impl Iterator<Item = &'a str>,
    ) {
        for option in options {
            ui.horizontal(|ui| {
                ui.label(option);

                if let Some(task) = self.tasks.get(option) {
                    ui.add(Spinner::new());

                    if task.is_finished()
                        && let Some(task) = self.tasks.remove(option)
                    {
                        match shared.runtime.block_on(task) {
                            Ok(true) => {
                                self.attachments.insert(option.to_string());
                            }
                            Ok(false) => {
                                self.attachments.remove(option);
                            }
                            Err(error) => {
                                error!("Background task failed: {:?}", error);
                                shared.toasts.error("Background task failed");
                            }
                        }
                    }
                } else {
                    if self.attachments.contains(option) {
                        if ui
                            .button("\u{E334}")
                            .on_hover_text("Replace attachment")
                            .clicked()
                        {
                            // TODO
                        }
                        if ui
                            .button("\u{E18E}")
                            .on_hover_text("Remove attachment")
                            .clicked()
                        {
                            // TODO
                        }
                    } else {
                        if ui.button("\u{E12d}").on_hover_text("Attach file").clicked() {
                            // TODO
                        }
                    }
                }
            });
        }
    }
    pub fn contains(&self, name: &str) -> bool {
        self.attachments.contains(name)
    }
}

pub fn attachment_root(mut storage_dir: PathBuf, model: &Ulid) -> PathBuf {
    storage_dir.push("models");
    storage_dir.push(format!("{model}"));

    storage_dir
}
