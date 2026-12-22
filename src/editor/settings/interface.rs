use eframe::egui::{
    Color32, ComboBox, Slider, Ui,
    color_picker::{Alpha, color_edit_button_srgba},
};
use flagset::FlagSet;
use serde::{Deserialize, Serialize};

use crate::{common::view::Edit, editor::settings::shortcuts::Shortcuts, settings::SettingsShared};

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
#[serde(default)]
pub struct InterfaceSettings {
    pub node_colors: NodeColors,
    pub model_color_override: Option<Color32>,
    pub user_color_override: Option<Color32>,
    pub token_colors: TokenColors,
    pub min_token_opacity: f32,
    pub collapsing_node_default: bool,
    pub auto_scroll: bool,
    pub node_sorting: NodeSorting,

    last_node_colors: Option<NodeColors>,
    last_token_colors: Option<TokenColors>,
}

impl Default for InterfaceSettings {
    fn default() -> Self {
        Self {
            node_colors: NodeColors::default(),
            model_color_override: None,
            user_color_override: None,
            token_colors: TokenColors::default(),
            min_token_opacity: 0.55,
            collapsing_node_default: false,
            auto_scroll: true,
            node_sorting: NodeSorting::default(),
            last_node_colors: None,
            last_token_colors: None,
        }
    }
}

impl InterfaceSettings {
    pub fn update(&mut self, shortcuts: FlagSet<Shortcuts>) {
        if shortcuts.contains(Shortcuts::ToggleColors) {
            if self.node_colors == NodeColors::None {
                self.node_colors = self.last_node_colors.take().unwrap_or_default();
            } else {
                self.last_node_colors = Some(self.node_colors);
                self.node_colors = NodeColors::None;
            }
        }

        if shortcuts.contains(Shortcuts::ToggleColorOverride) {
            self.node_colors = match self.node_colors {
                NodeColors::None => NodeColors::None,
                NodeColors::Creator => NodeColors::Override,
                NodeColors::Override => NodeColors::Creator,
            }
        }

        if shortcuts.contains(Shortcuts::ToggleProbabilities) {
            if self.token_colors == TokenColors::None {
                self.token_colors = self.last_token_colors.take().unwrap_or_default();
            } else {
                self.last_token_colors = Some(self.token_colors);
                self.token_colors = TokenColors::None;
            }
        }

        if shortcuts.contains(Shortcuts::ToggleAutoScroll) {
            self.auto_scroll = !self.auto_scroll;
        }
    }
}

#[derive(Serialize, Deserialize, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeColors {
    None,
    #[default]
    Creator,
    Override,
}

#[derive(Serialize, Deserialize, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenColors {
    None,
    Logprob,
    Confidence,
    #[default]
    HybridLogprobConfidence,
    Entropy,
}

#[derive(Serialize, Deserialize, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeSorting {
    #[default]
    None,
    Confidence,
    Metadata,
    Contents,
    Seriation,
}

impl Edit<SettingsShared<'_>> for InterfaceSettings {
    fn ui(&mut self, _shared: &mut SettingsShared, ui: &mut Ui) {
        ComboBox::from_label("Node colors")
            .selected_text(match self.node_colors {
                NodeColors::None => "Disabled",
                NodeColors::Creator => "From document",
                NodeColors::Override => "Override",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.node_colors, NodeColors::None, "Disabled");
                ui.selectable_value(&mut self.node_colors, NodeColors::Creator, "From document");
                ui.selectable_value(&mut self.node_colors, NodeColors::Override, "Override");
            });

        if self.node_colors == NodeColors::Override {
            let model_color = self
                .model_color_override
                .get_or_insert(ui.visuals().hyperlink_color);
            let user_color = self
                .user_color_override
                .get_or_insert(ui.visuals().widgets.inactive.text_color());

            ui.horizontal_wrapped(|ui| {
                let label = ui.label("Model color:").id;

                color_edit_button_srgba(ui, model_color, Alpha::Opaque).labelled_by(label);

                if ui.button("\u{E148}").on_hover_text("Reset color").clicked() {
                    *model_color = ui.visuals().hyperlink_color;
                }
            });

            ui.horizontal_wrapped(|ui| {
                let label = ui.label("User color").id;

                color_edit_button_srgba(ui, user_color, Alpha::Opaque).labelled_by(label);

                if ui.button("\u{E148}").on_hover_text("Reset color").clicked() {
                    *user_color = ui.visuals().widgets.inactive.text_color();
                }
            });
        }

        ComboBox::from_label("Token shading")
            .selected_text(match self.token_colors {
                TokenColors::None => "None",
                TokenColors::Logprob => "Logprob",
                TokenColors::Confidence => "Confidence",
                TokenColors::HybridLogprobConfidence => "Logprob + Confidence",
                TokenColors::Entropy => "Entropy",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.token_colors, TokenColors::None, "None");
                ui.selectable_value(&mut self.token_colors, TokenColors::Logprob, "Logprob");
                ui.selectable_value(
                    &mut self.token_colors,
                    TokenColors::Confidence,
                    "Confidence",
                );
                ui.selectable_value(
                    &mut self.token_colors,
                    TokenColors::HybridLogprobConfidence,
                    "Logprob + Confidence",
                );
                ui.selectable_value(&mut self.token_colors, TokenColors::Entropy, "Entropy");
            });

        if self.token_colors != TokenColors::None {
            let mut min_token_opacity = self.min_token_opacity * 100.0;

            if ui
                .add(
                    Slider::new(&mut min_token_opacity, 0.0..=80.0)
                        .suffix("%")
                        .text("Minimum token opacity"),
                )
                .changed()
            {
                self.min_token_opacity = min_token_opacity / 100.0;
            }
        }

        ui.checkbox(
            &mut self.collapsing_node_default,
            "Open collapsed nodes by default",
        );

        ui.checkbox(
            &mut self.auto_scroll,
            "Automatically adjust scroll position",
        );

        ComboBox::from_label("Generated node sorting")
            .selected_text(match self.node_sorting {
                NodeSorting::None => "Disabled",
                NodeSorting::Confidence => "Confidence",
                NodeSorting::Metadata => "Metadata",
                NodeSorting::Contents => "Contents",
                NodeSorting::Seriation => "Seriation",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.node_sorting, NodeSorting::None, "Disabled");
                ui.selectable_value(
                    &mut self.node_sorting,
                    NodeSorting::Confidence,
                    "Confidence",
                );
                ui.selectable_value(&mut self.node_sorting, NodeSorting::Metadata, "Metadata");
                ui.selectable_value(&mut self.node_sorting, NodeSorting::Contents, "Contents");
                ui.selectable_value(&mut self.node_sorting, NodeSorting::Seriation, "Seriation");
            })
            .response
            .on_hover_text("Changes how generated nodes are sorted.");
    }
}
