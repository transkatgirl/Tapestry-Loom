#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::{
    collections::HashSet,
    mem,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use eframe::{
    CreationContext, NativeOptions, SurfaceConfig, WgpuConfiguration,
    egui::{
        self, CentralPanel, Context, CornerRadius, FontData, FontFamily, FontInsert, FontPriority,
        FontTweak, IconData, Id, InsertFontFamily, Memory, Rangef, Ui, ViewportBuilder,
        ViewportCommand, WidgetText, style::ScrollAnimation,
    },
    wgpu::PresentMode,
};
use egui_notify::{Toast, Toasts};
use egui_tiles::{Tiles, Tree};
use env_logger::Env;
use log::{debug, error, trace};
use mimalloc::MiMalloc;
use parking_lot::Mutex;
use tokio::runtime::{self, Runtime};

use crate::{
    common::view::{View, ViewContainer},
    editor::{Editor, preload::EditorPreloadHandle},
    files::FileManager,
    inference::InferenceEngine,
    settings::{
        Settings, SettingsView,
        shortcuts::{GlobalShortcuts, Shortcuts},
    },
};

mod common;
mod editor;
mod files;
mod inference;
mod settings;

const APP_NAME: &str = "Tapestry Loom";
const DEFAULT_LOG_FILTER: &str = "debug,tapestry_loom=trace,tapestry_loom::inference::polyparser=debug,winit=info,naga=info,wgpu_hal=info";

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

fn main() -> Result<(), anyhow::Error> {
    env_logger::Builder::from_env(Env::default().default_filter_or(DEFAULT_LOG_FILTER)).init();

    debug!("Initalizing...");

    let storage_dir = eframe::storage_dir(crate::APP_NAME).unwrap();
    let runtime = Arc::new(runtime::Builder::new_multi_thread().enable_all().build()?);
    eframe::run_native(
        APP_NAME,
        NativeOptions {
            #[cfg(target_os = "macos")]
            viewport: ViewportBuilder::default()
                .with_fullscreen(true)
                .with_icon(Arc::new(IconData::default())),
            #[cfg(not(target_os = "macos"))]
            viewport: ViewportBuilder::default()
                .with_maximized(true)
                .with_icon(Arc::new(IconData::default())),
            persist_window: true,
            persistence_path: Some(storage_dir.join("app.ron")),
            #[cfg(feature = "system-fonts")]
            system_font_fallback: true,
            #[cfg(not(feature = "system-fonts"))]
            system_font_fallback: false,
            wgpu_options: WgpuConfiguration::default().with_surface_config(SurfaceConfig {
                present_mode: PresentMode::AutoNoVsync,
                desired_maximum_frame_latency: Some(1),
            }),
            ..Default::default()
        },
        Box::new(|cc| {
            let ctrlc_context = cc.egui_ctx.clone();
            ctrlc::set_handler(move || {
                // Hack to work around eframe's lack of signal handling
                ctrlc_context.send_viewport_cmd(ViewportCommand::Close);
            })?;

            Ok(Box::new(App::new(cc, runtime.clone(), storage_dir)?))
        }),
    )?;

    debug!("Shutting down async runtime...");

    Arc::try_unwrap(runtime)
        .unwrap()
        .shutdown_timeout(Duration::from_secs(600));

    debug!("Async runtime terminated");

    Ok(())
}

struct App {
    container: ViewContainer<AppShared, Pane>,
    new_panes: Vec<Pane>,
    frame_start: Instant,
    frame_discarded: u8,
}

impl App {
    fn new(
        cc: &CreationContext<'_>,
        runtime: Arc<Runtime>,
        storage_dir: PathBuf,
    ) -> Result<Self, anyhow::Error> {
        cc.egui_ctx.memory_mut(|memory| {
            *memory = Memory::default();
        });
        cc.egui_ctx.options_mut(|options| {
            options.theme_preference = egui::ThemePreference::Dark;
            options.zoom_factor = 1.25;
            options.zoom_with_keyboard = false;
        });
        cc.egui_ctx.all_styles_mut(|style| {
            style.animation_time = 0.0;
            style.scroll_animation = ScrollAnimation {
                points_per_second: f32::MAX,
                duration: Rangef {
                    min: 0.0,
                    max: f32::MAX,
                },
            };
            style.visuals.widgets.noninteractive.corner_radius = CornerRadius::same(2);
            style.visuals.widgets.inactive.corner_radius = CornerRadius::same(2);
            style.visuals.widgets.hovered.corner_radius = CornerRadius::same(2);
            style.visuals.widgets.active.corner_radius = CornerRadius::same(2);
            style.visuals.widgets.open.corner_radius = CornerRadius::same(2);
            style.visuals.widgets.noninteractive.bg_stroke.width = 1.0;
            style.visuals.widgets.inactive.bg_stroke.width = 1.0;
            style.visuals.widgets.hovered.bg_stroke.width = 1.0;
            style.visuals.widgets.active.bg_stroke.width = 1.0;
            style.visuals.widgets.open.bg_stroke.width = 1.0;
        });
        cc.egui_ctx.add_font(FontInsert {
            name: "hack".to_owned(),
            data: FontData::from_static(include_bytes!("../fonts/Hack-Regular.ttf")),
            families: vec![
                InsertFontFamily {
                    family: FontFamily::Monospace,
                    priority: FontPriority::Highest,
                },
                InsertFontFamily {
                    family: FontFamily::Name("MonospaceUI".into()),
                    priority: FontPriority::Highest,
                },
            ],
        });
        cc.egui_ctx.add_font(FontInsert {
            name: "ubuntu-light".to_owned(),
            data: FontData::from_static(include_bytes!("../fonts/Ubuntu-Light.ttf")),
            families: vec![
                InsertFontFamily {
                    family: FontFamily::Proportional,
                    priority: FontPriority::Highest,
                },
                InsertFontFamily {
                    family: FontFamily::Monospace,
                    priority: FontPriority::Lowest,
                },
                InsertFontFamily {
                    family: FontFamily::Name("MonospaceUI".into()),
                    priority: FontPriority::Lowest,
                },
            ],
        });
        cc.egui_ctx.add_font(FontInsert {
            name: "lucide".to_owned(),
            data: FontData::from_static(include_bytes!("../fonts/icons/Lucide.ttf")).tweak(
                FontTweak {
                    y_offset_factor: 0.15,
                    ..Default::default()
                },
            ),
            families: vec![
                InsertFontFamily {
                    family: FontFamily::Proportional,
                    priority: FontPriority::Lowest,
                },
                InsertFontFamily {
                    family: FontFamily::Name("MonospaceUI".into()),
                    priority: FontPriority::Lowest,
                },
            ],
        });
        #[cfg(not(feature = "system-fonts"))]
        cc.egui_ctx.add_font(FontInsert {
            name: "noto-color-emoji".to_owned(),
            data: FontData::from_static(include_bytes!("../fonts/NotoColorEmoji-Regular.ttf")),
            families: vec![
                InsertFontFamily {
                    family: FontFamily::Proportional,
                    priority: FontPriority::Lowest,
                },
                InsertFontFamily {
                    family: FontFamily::Monospace,
                    priority: FontPriority::Lowest,
                },
                InsertFontFamily {
                    family: FontFamily::Name("MonospaceUI".into()),
                    priority: FontPriority::Lowest,
                },
            ],
        });
        #[cfg(not(feature = "system-fonts"))]
        cc.egui_ctx.add_font(FontInsert {
            name: "unifontex".to_owned(),
            data: FontData::from_static(include_bytes!("../fonts/UnifontExMono.ttf")),
            families: vec![
                InsertFontFamily {
                    family: FontFamily::Proportional,
                    priority: FontPriority::Lowest,
                },
                InsertFontFamily {
                    family: FontFamily::Monospace,
                    priority: FontPriority::Lowest,
                },
                InsertFontFamily {
                    family: FontFamily::Name("MonospaceUI".into()),
                    priority: FontPriority::Lowest,
                },
            ],
        });
        cc.egui_ctx.request_repaint();

        let mut tiles = Tiles::default();

        let tabs = vec![
            tiles.insert_pane(Pane::FileManager(FileManager::default())),
            tiles.insert_pane(Pane::Settings(SettingsView::default())),
        ];

        let root = tiles.insert_tab_tile(tabs);

        let app = Self {
            container: ViewContainer::new(
                Tree::new(Id::unique("global-tree"), root, tiles),
                AppShared::new(runtime, storage_dir, Toasts::new(), cc.storage.unwrap())?,
                Some(Box::new(|shared| Pane::Editor(Editor::new(None, shared)))),
            ),
            new_panes: Vec::with_capacity(1),
            frame_start: Instant::now(),
            frame_discarded: 0,
        };

        debug!("Initialized application context");

        Ok(app)
    }
}

impl eframe::App for App {
    fn auto_save_interval(&self) -> Duration {
        if self
            .container
            .behavior
            .shared
            .shortcuts
            .global
            .contains(GlobalShortcuts::Save)
        {
            Duration::ZERO
        } else {
            self.container
                .behavior
                .shared
                .settings
                .documents
                .save_interval
        }
    }
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if !ctx.will_discard() {
            self.frame_start = Instant::now();
        }

        self.new_panes.clear();

        self.container.behavior.shared.logic(ctx, |pane| {
            self.new_panes.push(pane);
        });
        for pane in self.new_panes.drain(..) {
            self.container.add_pane(pane);
        }
        self.container.logic(ctx);

        if ctx.input(|i| i.viewport().close_requested()) {
            debug!("Closing views...");

            if !self.container.close() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
        }

        if self.container.is_empty() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let refresh_rate = ui.input(|input| {
            input
                .viewport()
                .monitor_refresh_rate
                .filter(|r| *r >= 20.0)
                .unwrap_or(60.0)
        });

        if ui.input(|input| !input.events.is_empty()) {
            // Always repainting after user interaction drastically simplifies UI logic and might(?) reduce input latency
            ui.request_repaint();
        }

        self.container.behavior.shared.ui(ui);
        if self.container.modals(ui)
            && let Some(window) = frame.winit_window()
        {
            window.focus_window();
        }

        CentralPanel::default()
            .frame(egui::Frame::central_panel(ui.style()).inner_margin(0.0))
            .show(ui, |ui| {
                self.container.ui(ui);
            });

        self.container.behavior.shared.post_ui(ui);

        if ui.output(|output| !output.events.is_empty()) {
            let threshold = Duration::from_secs_f32(0.25 / refresh_rate);

            if ui.current_pass_index() == 0 {
                if self.frame_discarded == 0 {
                    if self.frame_start.elapsed() <= threshold {
                        // Discard the frame to allow same-frame feedback (lower input latency)
                        ui.request_discard("UI Interaction");
                        self.frame_discarded = 2;
                    } else {
                        trace!(
                            "frame logic took > {}ms, falling back to request_repaint()",
                            threshold.as_millis()
                        );
                        ui.request_repaint();
                    }
                } else {
                    trace!("last frame discarded, falling back to request_repaint()");
                    ui.request_repaint();
                }
            } else {
                trace!("current_pass_index > 0, falling back to request_repaint()");
                ui.request_repaint();
            }
        }

        if !ui.will_discard() {
            self.frame_discarded = self.frame_discarded.saturating_sub(1);
        }
    }
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.container.save();
        self.container.behavior.shared.save(storage);
    }
}

struct AppShared {
    runtime: Arc<Runtime>,
    storage_dir: PathBuf,
    async_toasts: Arc<Mutex<Vec<Toast>>>,

    inference: InferenceEngine,
    toasts: Toasts,
    settings: Settings,
    shortcuts: Shortcuts,

    open_documents: HashSet<PathBuf>,
    open_documents_updated: bool,
    load_document_queue: Vec<PathBuf>,

    queued_preload_document: Option<PathBuf>,
    preloaded_document: Option<(PathBuf, EditorPreloadHandle)>,

    fs_needs_refresh: bool,
}

impl AppShared {
    fn new(
        runtime: Arc<Runtime>,
        storage_dir: PathBuf,
        mut toasts: Toasts,
        storage: &dyn eframe::Storage,
    ) -> Result<Self, anyhow::Error> {
        let settings = if let Some(data) = storage.get_string("settings") {
            match Settings::deserialize(&data) {
                Ok(settings) => settings,
                Err(error) => {
                    toasts.error("Settings deserialization failed");
                    error!("Settings deserialization failed: {error:#?}");
                    Settings::default()
                }
            }
        } else {
            Settings::default()
        };

        let async_toasts = Arc::new(Mutex::new(Vec::with_capacity(8)));
        let inference = InferenceEngine::new(
            runtime.clone(),
            storage_dir.clone(),
            settings.inference.clone(),
            async_toasts.clone(),
        )?;

        Ok(Self {
            runtime,
            storage_dir,
            async_toasts,
            toasts,
            inference,
            settings,
            shortcuts: Shortcuts::default(),

            open_documents: HashSet::with_capacity(8),
            open_documents_updated: false,
            load_document_queue: Vec::with_capacity(1),

            queued_preload_document: None,
            preloaded_document: None,

            fs_needs_refresh: false,
        })
    }
    fn logic(&mut self, ctx: &Context, mut add_pane: impl FnMut(Pane)) {
        if !self.load_document_queue.is_empty() {
            let queue = Vec::from_iter(self.load_document_queue.drain(..));

            for path in queue.into_iter() {
                if let Some((preloaded, handle)) = mem::take(&mut self.preloaded_document) {
                    if preloaded == path {
                        add_pane(Pane::Editor(handle.upgrade(self)));
                    } else {
                        self.preloaded_document = Some((preloaded, handle));
                        add_pane(Pane::Editor(Editor::new(Some(path), self)));
                    }
                } else {
                    add_pane(Pane::Editor(Editor::new(Some(path), self)));
                }
            }
        }

        if !self.open_documents.is_empty() && !ctx.has_requested_repaint() {
            ctx.request_repaint_after(self.settings.documents.save_interval);
        }
    }
    fn ui(&mut self, ui: &mut Ui) {
        for toast in self.async_toasts.lock().drain(..) {
            self.toasts.add(toast);
        }

        self.toasts.show(ui);
    }
    fn post_ui(&mut self, ctx: &Context) {
        if let Some(path) = self.queued_preload_document.take() {
            if !self.open_documents.contains(&path)
                && self
                    .preloaded_document
                    .as_ref()
                    .is_none_or(|(preloaded, _)| preloaded != &path)
            {
                self.preloaded_document =
                    Some((path.clone(), EditorPreloadHandle::new(path, self)));
            }
        } else if let Some((preloaded, _)) = &self.preloaded_document
            && !self.load_document_queue.contains(preloaded)
            && ctx.input(|input| !input.pointer.primary_down())
        {
            debug!("Discarding preload of {:?}", preloaded);
            self.preloaded_document = None;
        }
    }
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if self.shortcuts.global.contains(GlobalShortcuts::Save) {
            self.toasts.info("Saved data to disk");
        }

        match self.settings.serialize() {
            Ok(data) => {
                debug!("Saved settings to disk");
                storage.set_string("settings", data);
            }
            Err(error) => {
                self.toasts.error("Settings serialization failed");
                error!("Settings serialization failed: {error:#?}")
            }
        }
    }
}

#[allow(clippy::large_enum_variant)]
enum Pane {
    Settings(SettingsView),
    FileManager(FileManager),
    Editor(Editor),
}

impl View<AppShared> for Pane {
    fn title(&self, shared: &AppShared) -> WidgetText {
        match self {
            Self::Settings(view) => view.title(shared),
            Self::FileManager(view) => view.title(shared),
            Self::Editor(view) => view.title(shared),
        }
    }
    fn closable(&self, shared: &AppShared) -> bool {
        match self {
            Self::Settings(view) => view.closable(shared),
            Self::FileManager(view) => view.closable(shared),
            Self::Editor(view) => view.closable(shared),
        }
    }
    fn check_close(&mut self, shared: &mut AppShared) -> bool {
        match self {
            Self::Settings(view) => view.check_close(shared),
            Self::FileManager(view) => view.check_close(shared),
            Self::Editor(view) => view.check_close(shared),
        }
    }
    fn logic(&mut self, shared: &mut AppShared, force_close: impl FnOnce(), ctx: &Context) {
        match self {
            Self::Settings(view) => view.logic(shared, force_close, ctx),
            Self::FileManager(view) => view.logic(shared, force_close, ctx),
            Self::Editor(view) => view.logic(shared, force_close, ctx),
        }
    }
    fn modals(&mut self, shared: &mut AppShared, ctx: &Context) -> bool {
        match self {
            Self::Settings(view) => view.modals(shared, ctx),
            Self::FileManager(view) => view.modals(shared, ctx),
            Self::Editor(view) => view.modals(shared, ctx),
        }
    }
    fn ui(&mut self, shared: &mut AppShared, ui: &mut Ui) {
        match self {
            Self::Settings(view) => view.ui(shared, ui),
            Self::FileManager(view) => view.ui(shared, ui),
            Self::Editor(view) => view.ui(shared, ui),
        }
    }
    fn save(&mut self, shared: &mut AppShared) {
        match self {
            Self::Settings(view) => view.save(shared),
            Self::FileManager(view) => view.save(shared),
            Self::Editor(view) => view.save(shared),
        }
    }
    fn close(&mut self, shared: &mut AppShared) -> bool {
        match self {
            Self::Settings(view) => view.close(shared),
            Self::FileManager(view) => view.close(shared),
            Self::Editor(view) => view.close(shared),
        }
    }
}
