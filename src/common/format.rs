pub mod optional_hex_color {
    use eframe::egui::Color32;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(
        color: &Option<Color32>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        color.map(|color| color.to_hex()).serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Color32>, D::Error> {
        Ok(Option::<String>::deserialize(deserializer)?
            .and_then(|color| Color32::from_hex(&color).ok()))
    }
}
