use crate::settings::Settings;

mod v0_13;

pub fn try_legacy_formats(data: &str) -> ron::error::SpannedResult<Settings> {
    todo!()
}
