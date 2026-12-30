use std::{
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
    sync::Arc,
};

use eframe::egui::{Spinner, Ui};
use egui_notify::Toast;
use log::{debug, error, warn};
use parking_lot::Mutex;
use rfd::FileDialog;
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
        options: impl Iterator<Item = AttachmentOption<'a>>,
    ) -> bool {
        for option in options {
            ui.horizontal(|ui| {
                ui.label(option.filename);

                if let Some(task) = self.tasks.get(option.filename) {
                    ui.add(Spinner::new());

                    if task.is_finished()
                        && let Some(task) = self.tasks.remove(option.filename)
                    {
                        match shared.runtime.block_on(task) {
                            Ok(true) => {
                                self.attachments.insert(option.filename.to_string());
                            }
                            Ok(false) => {
                                self.attachments.remove(option.filename);
                            }
                            Err(error) => {
                                error!("Background task failed: {:?}", error);
                                shared.toasts.error("Background task failed");
                            }
                        }
                    }
                } else {
                    if self.attachments.contains(option.filename) {
                        if ui
                            .button("\u{E334}")
                            .on_hover_text("Replace attachment")
                            .clicked()
                            && let Some(picked) = option.dialog().pick_file()
                        {
                            self.spawn_task(
                                shared,
                                model,
                                option.filename.to_string(),
                                move |path, toasts| match fs::remove_file(&path) {
                                    Ok(_) => match fs::copy(&picked, &path) {
                                        Ok(_) => true,
                                        Err(error) => {
                                            toasts.lock().push(Toast::error(format!(
                                                "Unable to import {:?}",
                                                picked
                                            )));
                                            warn!(
                                                "Unable to copy file {:?} to {:?}: {:?}",
                                                picked, path, error
                                            );
                                            false
                                        }
                                    },
                                    Err(error) => {
                                        toasts.lock().push(Toast::error(format!(
                                            "Unable to detach {:?}",
                                            path
                                        )));
                                        warn!("Unable to remove file {:?}: {:?}", path, error);
                                        true
                                    }
                                },
                            );
                        }
                        if ui
                            .button("\u{E18E}")
                            .on_hover_text("Remove attachment")
                            .clicked()
                        {
                            self.spawn_task(
                                shared,
                                model,
                                option.filename.to_string(),
                                move |path, toasts| match fs::remove_file(&path) {
                                    Ok(_) => false,
                                    Err(error) => {
                                        toasts.lock().push(Toast::error(format!(
                                            "Unable to detach {:?}",
                                            path
                                        )));
                                        warn!("Unable to remove file {:?}: {:?}", path, error);
                                        true
                                    }
                                },
                            );
                        }
                    } else {
                        if ui.button("\u{E12d}").on_hover_text("Attach file").clicked()
                            && let Some(picked) = option.dialog().pick_file()
                        {
                            self.spawn_task(
                                shared,
                                model,
                                option.filename.to_string(),
                                move |path, toasts| match fs::copy(&picked, &path) {
                                    Ok(_) => true,
                                    Err(error) => {
                                        toasts.lock().push(Toast::error(format!(
                                            "Unable to import {:?}",
                                            picked
                                        )));
                                        warn!(
                                            "Unable to copy file {:?} to {:?}: {:?}",
                                            picked, path, error
                                        );
                                        false
                                    }
                                },
                            );
                        }
                    }
                }
            });
        }

        !self.tasks.is_empty()
    }
    fn spawn_task(
        &mut self,
        shared: &mut SettingsShared,
        model: &Ulid,
        filename: String,
        func: impl FnOnce(PathBuf, Arc<Mutex<Vec<Toast>>>) -> bool + Send + 'static,
    ) {
        let mut path = attachment_root(shared.storage_dir.clone(), model);

        let toasts = shared.async_toasts.clone();

        self.tasks.insert(
            filename.clone(),
            shared.runtime.spawn_blocking(move || {
                match fs::exists(&path) {
                    Ok(true) => {}
                    Ok(false) => {
                        if let Err(error) = fs::create_dir_all(&path) {
                            toasts
                                .lock()
                                .push(Toast::error("Unable to create attachment directory"));
                            warn!("Unable to create directory at {:?}: {:?}", path, error);
                        }
                    }
                    Err(error) => {
                        toasts.lock().push(Toast::error(
                            "Unable to check if attachment directory exists",
                        ));
                        error!("Unable to check if {:?} exists: {:?}", path, error);
                    }
                }

                path.push(filename);

                func(path, toasts)
            }),
        );
    }
    pub fn contains(&self, name: &str) -> bool {
        self.attachments.contains(name) && !self.tasks.contains_key(name)
    }
}

pub struct AttachmentOption<'a> {
    pub filename: &'a str,
    pub filter: Option<(&'a str, &'a [&'a str])>,
}

impl AttachmentOption<'_> {
    fn dialog(&self) -> FileDialog {
        let mut dialog = FileDialog::new()
            .set_file_name(self.filename)
            .set_can_create_directories(true);

        if let Some((name, extensions)) = self.filter {
            dialog = dialog.add_filter(name, extensions);
        }

        dialog
    }
}

pub fn cleanup_attachments(
    mut storage_dir: PathBuf,
    mut model_exists: impl FnMut(Ulid) -> bool,
) -> Result<(), anyhow::Error> {
    storage_dir.push("models");

    if !fs::exists(&storage_dir)? {
        return Ok(());
    }

    for item in fs::read_dir(storage_dir)? {
        let item = item?;

        if item.file_type()?.is_dir()
            && let Ok(id) = Ulid::from_string(&item.file_name().to_string_lossy())
            && !model_exists(id)
        {
            debug!("Removed attachments for {id}");
            fs::remove_dir_all(item.path())?;
        }
    }

    Ok(())
}

pub fn attachment_root(mut storage_dir: PathBuf, model: &Ulid) -> PathBuf {
    storage_dir.push("models");
    storage_dir.push(format!("{model}"));

    storage_dir
}
