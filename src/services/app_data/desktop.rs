use std::path::Path;

use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Connection, SqliteConnection};

use super::SpellingSettings;

pub struct SettingsStore(SqliteConnection);

impl SettingsStore {
    pub async fn open() -> Result<(Self, SpellingSettings), String> {
        let dir = dirs::config_dir()
            .ok_or("No configuration directory")?
            .join("markdown-x-ray");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        Self::open_at(&dir.join("settings.sqlite3"))
            .await
            .map_err(|e| e.to_string())
    }

    async fn open_at(path: &Path) -> sqlx::Result<(Self, SpellingSettings)> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true);
        let mut db = SqliteConnection::connect_with(&options).await?;
        sqlx::query(include_str!("../../../sql/init_db.sql"))
            .execute(&mut db)
            .await?;
        let row = sqlx::query_as::<_, (Option<String>, bool, String)>(
            "SELECT language, skip_uppercase, ignored_words FROM spelling WHERE id = 1",
        )
        .fetch_optional(&mut db)
        .await?;
        let settings = row
            .map(
                |(language, skip_uppercase, ignored_words)| SpellingSettings {
                    language,
                    skip_uppercase,
                    ignored_words,
                },
            )
            .unwrap_or_default();
        Ok((Self(db), settings))
    }

    pub async fn save(&mut self, settings: &SpellingSettings) -> Result<(), String> {
        sqlx::query(
            "INSERT OR REPLACE INTO spelling (id, language, skip_uppercase, ignored_words)
            VALUES (1, ?, ?, ?)",
        )
        .bind(&settings.language)
        .bind(settings.skip_uppercase)
        .bind(&settings.ignored_words)
        .execute(&mut self.0)
        .await
        .map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[tokio::test]
async fn settings_survive_reopen_and_reset() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.sqlite3");
    let (mut store, initial) = SettingsStore::open_at(&path).await.unwrap();
    assert_eq!(initial, SpellingSettings::default());
    let mut custom = SpellingSettings {
        language: Some("en_AU".into()),
        skip_uppercase: true,
        ignored_words: "Dioxus\nO'Brien".into(),
    };
    store.save(&custom).await.unwrap();
    drop(store);
    let (mut store, loaded) = SettingsStore::open_at(&path).await.unwrap();
    assert_eq!(loaded, custom);
    custom.language = None;
    store.save(&custom).await.unwrap();
    assert_eq!(SettingsStore::open_at(&path).await.unwrap().1, custom);
}
