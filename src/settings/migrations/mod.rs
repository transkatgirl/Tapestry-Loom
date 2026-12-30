use crate::settings::Settings;

mod v0_13;

pub fn try_legacy_formats(data: &str) -> ron::error::SpannedResult<Settings> {
    Ok(ron::from_str::<v0_13::Settings>(data)?.into())
}
