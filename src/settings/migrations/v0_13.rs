use std::{cell::RefCell, rc::Rc, time::Duration};

use eframe::egui::{Color32, ThemePreference};
use serde::Deserialize;
use tapestry_weave::universal_weave::indexmap::IndexMap;
use ulid::Ulid;

use crate::{
    editor::settings::{
        interface::{
            InterfaceSettings as NewEditorInterfaceSettings, NodeColors,
            NodeSorting as NewNodeSorting, TokenColors,
        },
        shortcuts::ShortcutSettings as EditorShortcutSettings,
    },
    inference::{
        InferenceEngineSettings, InferenceParameters,
        settings::{
            ClientConfig as NewClientConfig, EmbeddingEndpointConfig, EndpointConfig,
            InferenceModel as NewInferenceModel, ParameterPreset,
        },
    },
    settings::{
        Settings as NewSettings,
        document::DocumentSettings,
        interface::InterfaceSettings,
        shortcuts::{GlobalShortcutSettings, ShortcutSettings},
    },
};

#[derive(Deserialize, Debug)]
pub struct Settings {
    interface: UISettings,
    shortcuts: EditorShortcutSettings,
    documents: DocumentSettings,
    inference: InferenceSettings,
}

impl From<Settings> for NewSettings {
    fn from(value: Settings) -> Self {
        Self {
            interface: value.interface.into(),
            documents: value.documents,
            inference: Rc::new(RefCell::new(value.inference.into())),
            shortcuts: ShortcutSettings {
                global: GlobalShortcutSettings { save: None },
                editor: value.shortcuts,
            },
        }
    }
}

#[derive(Deserialize, Debug)]
struct UISettings {
    ui_scale: f32,
    ui_theme: UITheme,
    show_model_colors: bool,
    #[serde(default)]
    override_model_colors: bool,
    model_color_override: Option<Color32>,
    show_token_probabilities: bool,
    #[serde(default = "default_show_token_confidence")]
    show_token_confidence: bool,
    minimum_token_opacity: f32,
    #[serde(default)]
    opened_by_default: bool,
    auto_scroll: bool,
    #[serde(default)]
    node_sorting: NodeSorting,
}

impl From<UISettings> for InterfaceSettings {
    fn from(value: UISettings) -> Self {
        Self {
            theme: value.ui_theme.into(),
            scale: value.ui_scale,
            editor: {
                let mut editor = NewEditorInterfaceSettings::default();

                editor.node_colors = if value.show_model_colors {
                    if value.override_model_colors && value.model_color_override.is_some() {
                        NodeColors::Override
                    } else {
                        NodeColors::Creator
                    }
                } else {
                    NodeColors::None
                };
                editor.model_color_override = value.model_color_override;
                editor.user_color_override = None;
                editor.token_colors =
                    match (value.show_token_probabilities, value.show_token_confidence) {
                        (false, _) => TokenColors::None,
                        (true, false) => TokenColors::Logprob,
                        (true, true) => TokenColors::HybridLogprobConfidence,
                    };
                editor.min_token_opacity = (value.minimum_token_opacity * 0.85).round() / 100.0;
                editor.collapsing_node_default = value.opened_by_default;
                editor.auto_scroll = value.auto_scroll;
                editor.node_sorting = value.node_sorting.into();

                editor
            },
            ..Default::default()
        }
    }
}

fn default_show_token_confidence() -> bool {
    true
}

#[derive(Deserialize, Debug)]
enum UITheme {
    Dark,
    Light,
    SolarizedDark,
    SolarizedLight,
}

impl From<UITheme> for ThemePreference {
    fn from(value: UITheme) -> Self {
        match value {
            UITheme::Dark => Self::Dark,
            UITheme::Light => Self::Light,
            UITheme::SolarizedDark => Self::Dark,
            UITheme::SolarizedLight => Self::Light,
        }
    }
}

#[derive(Deserialize, Default, Debug)]
enum NodeSorting {
    None,
    #[default]
    Model,
    Confidence,
    Seriation,
}

impl From<NodeSorting> for NewNodeSorting {
    fn from(value: NodeSorting) -> Self {
        match value {
            NodeSorting::None => Self::None,
            NodeSorting::Model => Self::Metadata,
            NodeSorting::Confidence => Self::Confidence,
            NodeSorting::Seriation => Self::Seriation,
        }
    }
}

#[derive(Deserialize, Debug)]
struct InferenceSettings {
    client: ClientConfig,
    models: IndexMap<Ulid, InferenceModel>,
    #[serde(default)]
    embedding_model: EmbeddingEndpointConfig,
    default_parameters: InferenceParameters,
    #[serde(default)]
    parameter_presets: Vec<(String, Option<Color32>, InferenceParameters)>,
}

impl From<InferenceSettings> for InferenceEngineSettings {
    fn from(value: InferenceSettings) -> Self {
        let mut settings = Self::default();

        settings.client = value.client.into();
        settings.models = value
            .models
            .into_iter()
            .map(|(identifier, model)| {
                (
                    identifier,
                    NewInferenceModel {
                        label: model.label,
                        color: model.color,
                        endpoint: model.endpoint,
                        identifier,
                    },
                )
            })
            .collect();
        settings.embedding_model = value.embedding_model;
        settings.default_parameters = value.default_parameters;
        settings.parameter_presets = value
            .parameter_presets
            .into_iter()
            .map(|p| ParameterPreset {
                label: p.0,
                color: p.1,
                parameters: p.2,
            })
            .collect();

        settings
    }
}

#[derive(Deserialize, Debug)]
pub struct ClientConfig {
    accept_invalid_tls: bool,
    timeout_minutes: f32,
}

impl From<ClientConfig> for NewClientConfig {
    fn from(value: ClientConfig) -> Self {
        Self {
            accept_invalid_tls: value.accept_invalid_tls,
            request_timeout: Duration::try_from_secs_f32(
                value.timeout_minutes.clamp(1.0, 480.0) * 60.0,
            )
            .unwrap_or(NewClientConfig::default().request_timeout),
        }
    }
}

#[derive(Deserialize, Debug)]
struct InferenceModel {
    label: String,
    color: Option<Color32>,
    endpoint: EndpointConfig,
}
