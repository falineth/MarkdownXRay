use super::SpellingSettings;

const KEY: &str = "markdown-x-ray.spelling.v1";

pub struct SettingsStore(web_sys::Storage);

impl SettingsStore {
    pub async fn open() -> Result<(Self, SpellingSettings), String> {
        let storage = web_sys::window()
            .ok_or("Browser unavailable")?
            .local_storage()
            .map_err(|e| format!("{e:?}"))?
            .ok_or("Storage unavailable")?;
        let settings = storage
            .get_item(KEY)
            .map_err(|e| format!("{e:?}"))?
            .map(|json| serde_json::from_str(&json))
            .transpose()
            .map_err(|e| e.to_string())?
            .unwrap_or_default();
        Ok((Self(storage), settings))
    }

    pub async fn save(&mut self, settings: &SpellingSettings) -> Result<(), String> {
        self.0
            .set_item(
                KEY,
                &serde_json::to_string(settings).map_err(|e| e.to_string())?,
            )
            .map_err(|e| format!("{e:?}"))
    }
}
