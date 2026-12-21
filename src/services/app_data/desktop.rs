use std::path::Path;

use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Connection, SqliteConnection};

use super::SpellingSettings;

pub struct SettingsStore(SqliteConnection);

impl SettingsStore {
    pub async fn connect() -> Result<Self, String> {
        let dir = dirs::config_dir()
            .ok_or("No configuration directory")?
            .join("markdown-x-ray");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        Self::open_at(&dir.join("settings.sqlite3"))
            .await
            .map_err(|e| e.to_string())
    }

    async fn open_at(path: &Path) -> sqlx::Result<Self> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true);
        let mut db = SqliteConnection::connect_with(&options).await?;
        sqlx::raw_sql(include_str!("../../../sql/init_db.sql"))
            .execute(&mut db)
            .await?;
        Ok(Self(db))
    }

    pub async fn open() -> Result<(Self, SpellingSettings), String> {
        let mut store = Self::connect().await?;
        let settings = store.spelling().await.map_err(|e| e.to_string())?;
        Ok((store, settings))
    }

    async fn spelling(&mut self) -> sqlx::Result<SpellingSettings> {
        let row = sqlx::query_as::<_, (Option<String>, bool, String)>(
            "SELECT language, skip_uppercase, ignored_words FROM spelling WHERE id = 1",
        )
        .fetch_optional(&mut self.0)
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
        Ok(settings)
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
    let mut store = SettingsStore::open_at(&path).await.unwrap();
    let initial = store.spelling().await.unwrap();
    assert_eq!(initial, SpellingSettings::default());
    let mut custom = SpellingSettings {
        language: Some("en_AU".into()),
        skip_uppercase: true,
        ignored_words: "Dioxus\nO'Brien".into(),
    };
    store.save(&custom).await.unwrap();
    drop(store);
    let mut store = SettingsStore::open_at(&path).await.unwrap();
    let loaded = store.spelling().await.unwrap();
    assert_eq!(loaded, custom);
    custom.language = None;
    store.save(&custom).await.unwrap();
    let mut store = SettingsStore::open_at(&path).await.unwrap();
    assert_eq!(store.spelling().await.unwrap(), custom);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum StartupAction {
    #[default]
    Recent,
    Continue,
    Specific,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct StartupSettings {
    pub action: StartupAction,
    pub folder: String,
    pub recent: Vec<String>,
}

impl StartupSettings {
    pub fn target(&self) -> Option<&str> {
        match self.action {
            StartupAction::Recent => None,
            StartupAction::Continue => self.recent.first().map(String::as_str),
            StartupAction::Specific => Some(self.folder.as_str()).filter(|path| !path.is_empty()),
        }
    }

    pub fn remember(&mut self, folder: String) {
        self.forget(&folder);
        self.recent.insert(0, folder);
        self.recent.truncate(5);
    }

    pub fn forget(&mut self, folder: &str) {
        self.recent.retain(|path| path != folder);
    }
}

impl SettingsStore {
    pub async fn startup(&mut self) -> Result<StartupSettings, String> {
        let saved = sqlx::query_scalar::<_, String>("SELECT settings FROM startup WHERE id = 1")
            .fetch_optional(&mut self.0)
            .await
            .map_err(|e| e.to_string())?;
        match saved {
            Some(json) => serde_json::from_str(&json).map_err(|e| e.to_string()),
            None => Ok(StartupSettings::default()),
        }
    }

    pub async fn save_startup(&mut self, settings: &StartupSettings) -> Result<(), String> {
        sqlx::query("INSERT OR REPLACE INTO startup (id, settings) VALUES (1, ?)")
            .bind(serde_json::to_string(settings).map_err(|e| e.to_string())?)
            .execute(&mut self.0)
            .await
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[tokio::test]
async fn startup_choices_and_recent_folders_survive_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.sqlite3");
    let mut store = SettingsStore::open_at(&path).await.unwrap();
    let mut settings = store.startup().await.unwrap();
    assert_eq!(settings.action, StartupAction::Recent);
    settings.action = StartupAction::Continue;
    assert_eq!(settings.target(), None);
    for folder in ["a", "b", "c", "d", "e", "f", "c"] {
        settings.remember(folder.into());
    }
    assert_eq!(settings.recent, ["c", "f", "e", "d", "b"]);
    assert_eq!(settings.target(), Some("c"));
    settings.action = StartupAction::Recent;
    assert_eq!(settings.target(), None);
    settings.action = StartupAction::Specific;
    assert_eq!(settings.target(), None);
    settings.folder = "/my notes".into();
    store.save_startup(&settings).await.unwrap();
    drop(store);
    let mut store = SettingsStore::open_at(&path).await.unwrap();
    let loaded = store.startup().await.unwrap();
    assert_eq!(loaded, settings);
    assert_eq!(loaded.target(), Some("/my notes"));
}

#[tokio::test]
async fn removing_recent_folders_updates_continue_without_deleting_folders() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.sqlite3");
    let folder = dir.path().display().to_string();
    let mut store = SettingsStore::open_at(&path).await.unwrap();
    let mut settings = StartupSettings {
        action: StartupAction::Continue,
        folder: folder.clone(),
        recent: vec![folder.clone(), "second".into(), "third".into()],
    };
    store.save_startup(&settings).await.unwrap();
    settings.forget(&folder);
    store.save_startup(&settings).await.unwrap();
    drop(store);

    let mut store = SettingsStore::open_at(&path).await.unwrap();
    let mut loaded = store.startup().await.unwrap();
    assert!(dir.path().is_dir());
    assert_eq!(loaded.folder, folder);
    assert_eq!(loaded.recent, ["second", "third"]);
    assert_eq!(loaded.target(), Some("second"));
    loaded.forget("third");
    loaded.forget("second");
    assert!(loaded.recent.is_empty());
    assert_eq!(loaded.target(), None);
}
