use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};

#[derive(Debug, Clone)]
pub struct Provider {
    pub id: i64,
    pub name: String,
    pub base_url: String,
    pub api_key: String,
}

#[derive(Debug, Clone)]
pub struct Preset {
    pub name: String,
    pub body: String,
}

#[derive(Debug, Clone)]
pub struct ChatSummary {
    pub id: i64,
    pub title: String,
}

#[derive(Debug, Clone)]
pub struct ChatRecord {
    pub id: i64,
    pub title: String,
    pub provider_id: Option<i64>,
    pub model: String,
    pub system_prompt: String,
    pub temperature: f64,
    pub top_p: f64,
    pub top_p_enabled: bool,
    pub max_tokens: Option<i64>,
    pub stream: bool,
    pub history_limit: i64,
}

#[derive(Debug, Clone)]
pub struct StoredMessage {
    pub id: i64,
    pub role: String,
    pub content: String,
    pub reasoning: String,
    pub model: String,
}

#[derive(Debug, Clone)]
pub struct NewChat {
    pub title: String,
    pub provider_id: Option<i64>,
    pub model: String,
    pub system_prompt: String,
    pub temperature: f64,
    pub top_p: f64,
    pub top_p_enabled: bool,
    pub max_tokens: Option<i64>,
    pub stream: bool,
    pub history_limit: i64,
}

impl Default for NewChat {
    fn default() -> Self {
        Self {
            title: "Новый чат".into(),
            provider_id: None,
            model: String::new(),
            system_prompt: String::new(),
            temperature: 0.7,
            top_p: 1.0,
            top_p_enabled: true,
            stream: true,
            max_tokens: None,
            history_limit: 40,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Appearance {
    pub theme: String,
    pub font: String,
    pub text_size: f32,
    pub sidebar_width: f32,
    pub settings_width: f32,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: "system".into(),
            font: String::new(),
            text_size: 16.0,
            sidebar_width: 272.0,
            settings_width: 320.0,
        }
    }
}

pub struct Db {
    conn: Connection,
}

impl Db {
    pub fn open_default() -> Result<Self, String> {
        let dir = data_dir();
        fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
        restrict(&dir, 0o700)?;
        Self::open_path(&dir.join("llgc.db"))
    }

    pub fn open_path(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            restrict(parent, 0o700)?;
        }
        let conn = Connection::open(path).map_err(|error| error.to_string())?;
        restrict(path, 0o600)?;
        let db = Self { conn };
        db.prepare()?;
        Ok(db)
    }

    fn prepare(&self) -> Result<(), String> {
        self.conn
            .busy_timeout(std::time::Duration::from_secs(2))
            .map_err(|error| error.to_string())?;
        self.conn
            .pragma_update(None, "foreign_keys", "ON")
            .map_err(|error| error.to_string())?;
        self.conn
            .execute_batch(
                "
                CREATE TABLE IF NOT EXISTS providers (
                    id INTEGER PRIMARY KEY,
                    name TEXT NOT NULL,
                    base_url TEXT NOT NULL,
                    api_key TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS prompts (
                    id INTEGER PRIMARY KEY,
                    name TEXT NOT NULL UNIQUE,
                    body TEXT NOT NULL,
                    updated_at INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS chats (
                    id INTEGER PRIMARY KEY,
                    title TEXT NOT NULL,
                    provider_id INTEGER REFERENCES providers(id) ON DELETE SET NULL,
                    model TEXT NOT NULL DEFAULT '',
                    system_prompt TEXT NOT NULL DEFAULT '',
                    temperature REAL NOT NULL DEFAULT 0.7,
                    top_p REAL NOT NULL DEFAULT 1.0,
                    max_tokens INTEGER,
                    stream INTEGER NOT NULL DEFAULT 1,
                    updated_at INTEGER NOT NULL
                );
                CREATE TABLE IF NOT EXISTS messages (
                    id INTEGER PRIMARY KEY,
                    chat_id INTEGER NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
                    role TEXT NOT NULL,
                    content TEXT NOT NULL,
                    reasoning TEXT NOT NULL DEFAULT '',
                    position INTEGER NOT NULL
                );
                CREATE INDEX IF NOT EXISTS messages_chat_idx ON messages(chat_id, position);
                CREATE TABLE IF NOT EXISTS settings (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );
                ",
            )
            .map_err(|error| error.to_string())?;
        self.ensure_column("chats", "history_limit", "INTEGER NOT NULL DEFAULT 40")?;
        self.ensure_column("chats", "top_p_enabled", "INTEGER NOT NULL DEFAULT 1")?;
        self.ensure_column("messages", "model", "TEXT NOT NULL DEFAULT ''")
    }

    fn ensure_column(&self, table: &str, column: &str, definition: &str) -> Result<(), String> {
        let mut statement = self
            .conn
            .prepare(&format!("PRAGMA table_info({table})"))
            .map_err(|error| error.to_string())?;
        let names = statement
            .query_map([], |row| row.get::<_, String>(1))
            .map_err(|error| error.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?;
        if names.iter().any(|name| name == column) {
            return Ok(());
        }
        self.conn
            .execute(
                &format!("ALTER TABLE {table} ADD COLUMN {column} {definition}"),
                [],
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn providers(&self) -> Result<Vec<Provider>, String> {
        let mut statement = self
            .conn
            .prepare("SELECT id, name, base_url, api_key FROM providers ORDER BY name COLLATE NOCASE, id")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok(Provider {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    base_url: row.get(2)?,
                    api_key: row.get(3)?,
                })
            })
            .map_err(|error| error.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())
    }

    pub fn save_provider(&self, provider: &Provider) -> Result<i64, String> {
        if provider.id == 0 {
            self.conn
                .execute(
                    "INSERT INTO providers (name, base_url, api_key) VALUES (?1, ?2, ?3)",
                    params![provider.name, provider.base_url, provider.api_key],
                )
                .map_err(|error| error.to_string())?;
            Ok(self.conn.last_insert_rowid())
        } else {
            self.conn
                .execute(
                    "UPDATE providers SET name = ?1, base_url = ?2, api_key = ?3 WHERE id = ?4",
                    params![provider.name, provider.base_url, provider.api_key, provider.id],
                )
                .map_err(|error| error.to_string())?;
            Ok(provider.id)
        }
    }

    pub fn delete_provider(&self, id: i64) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM providers WHERE id = ?1", params![id])
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn presets(&self) -> Result<Vec<Preset>, String> {
        let mut statement = self
            .conn
            .prepare("SELECT name, body FROM prompts ORDER BY name COLLATE NOCASE, id")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok(Preset {
                    name: row.get(0)?,
                    body: row.get(1)?,
                })
            })
            .map_err(|error| error.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())
    }

    pub fn save_preset(&self, name: &str, body: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO prompts (name, body, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(name) DO UPDATE SET body = excluded.body, updated_at = excluded.updated_at",
                params![name, body, now_secs()],
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn delete_preset(&self, name: &str) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM prompts WHERE name = ?1", params![name])
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn chats(&self) -> Result<Vec<ChatSummary>, String> {
        let mut statement = self
            .conn
            .prepare("SELECT id, title FROM chats ORDER BY updated_at DESC, id DESC")
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map([], |row| {
                Ok(ChatSummary {
                    id: row.get(0)?,
                    title: row.get(1)?,
                })
            })
            .map_err(|error| error.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())
    }

    pub fn load_chat(&self, id: i64) -> Result<Option<ChatRecord>, String> {
        self.conn
            .query_row(
                "SELECT id, title, provider_id, model, system_prompt, temperature, top_p, max_tokens, stream, history_limit, top_p_enabled
                 FROM chats WHERE id = ?1",
                params![id],
                |row| {
                    Ok(ChatRecord {
                        id: row.get(0)?,
                        title: row.get(1)?,
                        provider_id: row.get(2)?,
                        model: row.get(3)?,
                        system_prompt: row.get(4)?,
                        temperature: row.get(5)?,
                        top_p: row.get(6)?,
                        top_p_enabled: row.get::<_, i64>(10)? != 0,
                        max_tokens: row.get(7)?,
                        stream: row.get::<_, i64>(8)? != 0,
                        history_limit: row.get(9)?,
                    })
                },
            )
            .optional()
            .map_err(|error| error.to_string())
    }

    pub fn messages(&self, chat_id: i64) -> Result<Vec<StoredMessage>, String> {
        let mut statement = self
            .conn
            .prepare(
                "SELECT id, role, content, reasoning, model FROM messages
                 WHERE chat_id = ?1 ORDER BY position, id",
            )
            .map_err(|error| error.to_string())?;
        let rows = statement
            .query_map(params![chat_id], |row| {
                Ok(StoredMessage {
                    id: row.get(0)?,
                    role: row.get(1)?,
                    content: row.get(2)?,
                    reasoning: row.get(3)?,
                    model: row.get(4)?,
                })
            })
            .map_err(|error| error.to_string())?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())
    }

    pub fn create_chat(&self, chat: &NewChat) -> Result<i64, String> {
        self.conn
            .execute(
                "INSERT INTO chats (
                    title, provider_id, model, system_prompt, temperature, top_p, max_tokens, stream, history_limit, top_p_enabled, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    chat.title,
                    chat.provider_id,
                    chat.model,
                    chat.system_prompt,
                    chat.temperature,
                    chat.top_p,
                    chat.max_tokens,
                    if chat.stream { 1 } else { 0 },
                    chat.history_limit,
                    if chat.top_p_enabled { 1 } else { 0 },
                    now_secs(),
                ],
            )
            .map_err(|error| error.to_string())?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn update_chat(&self, chat: &ChatRecord) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE chats SET
                    title = ?1,
                    provider_id = ?2,
                    model = ?3,
                    system_prompt = ?4,
                    temperature = ?5,
                    top_p = ?6,
                    max_tokens = ?7,
                    stream = ?8,
                    history_limit = ?9,
                    top_p_enabled = ?10,
                    updated_at = ?11
                 WHERE id = ?12",
                params![
                    chat.title,
                    chat.provider_id,
                    chat.model,
                    chat.system_prompt,
                    chat.temperature,
                    chat.top_p,
                    chat.max_tokens,
                    if chat.stream { 1 } else { 0 },
                    chat.history_limit,
                    if chat.top_p_enabled { 1 } else { 0 },
                    now_secs(),
                    chat.id,
                ],
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn rename_chat(&self, id: i64, title: &str) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE chats SET title = ?1, updated_at = ?2 WHERE id = ?3",
                params![title, now_secs(), id],
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn touch_chat(&self, id: i64) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE chats SET updated_at = ?1 WHERE id = ?2",
                params![now_secs(), id],
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn delete_chat(&self, id: i64) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM chats WHERE id = ?1", params![id])
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn import_chat(&self, chat: &NewChat, messages: &[StoredMessage]) -> Result<i64, String> {
        let tx = self
            .conn
            .unchecked_transaction()
            .map_err(|error| error.to_string())?;
        tx.execute(
            "INSERT INTO chats (
                title, provider_id, model, system_prompt, temperature, top_p, max_tokens, stream, history_limit, top_p_enabled, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                chat.title,
                chat.provider_id,
                chat.model,
                chat.system_prompt,
                chat.temperature,
                chat.top_p,
                chat.max_tokens,
                if chat.stream { 1 } else { 0 },
                chat.history_limit,
                if chat.top_p_enabled { 1 } else { 0 },
                now_secs(),
            ],
        )
        .map_err(|error| error.to_string())?;
        let chat_id = tx.last_insert_rowid();
        for (position, message) in messages.iter().enumerate() {
            tx.execute(
                "INSERT INTO messages (chat_id, role, content, reasoning, model, position)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    chat_id,
                    message.role,
                    message.content,
                    message.reasoning,
                    message.model,
                    position as i64
                ],
            )
            .map_err(|error| error.to_string())?;
        }
        tx.commit().map_err(|error| error.to_string())?;
        Ok(chat_id)
    }

    pub fn insert_message(
        &self,
        chat_id: i64,
        role: &str,
        content: &str,
        reasoning: &str,
    ) -> Result<i64, String> {
        let position: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(MAX(position), -1) + 1 FROM messages WHERE chat_id = ?1",
                params![chat_id],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;
        self.conn
            .execute(
                "INSERT INTO messages (chat_id, role, content, reasoning, model, position)
                 VALUES (?1, ?2, ?3, ?4, '', ?5)",
                params![chat_id, role, content, reasoning, position],
            )
            .map_err(|error| error.to_string())?;
        self.touch_chat(chat_id)?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn delete_message(&self, id: i64) -> Result<(), String> {
        self.conn
            .execute("DELETE FROM messages WHERE id = ?1", params![id])
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn appearance(&self) -> Result<Appearance, String> {
        let theme = self.setting("theme")?.unwrap_or_else(|| "system".into());
        let theme = match theme.as_str() {
            "light" | "dark" | "system" => theme,
            _ => "system".into(),
        };
        let font = self.setting("font")?.unwrap_or_default();
        let text_size = self
            .setting("text_size")?
            .and_then(|value| value.parse::<f32>().ok())
            .filter(|value| (12.0..=24.0).contains(value))
            .unwrap_or(16.0);
        let sidebar_width = self
            .setting("sidebar_width")?
            .and_then(|value| value.parse::<f32>().ok())
            .filter(|value| (180.0..=480.0).contains(value))
            .unwrap_or(272.0);
        let settings_width = self
            .setting("settings_width")?
            .and_then(|value| value.parse::<f32>().ok())
            .filter(|value| (220.0..=560.0).contains(value))
            .unwrap_or(320.0);
        Ok(Appearance {
            theme,
            font,
            text_size,
            sidebar_width,
            settings_width,
        })
    }

    pub fn save_appearance(&self, appearance: &Appearance) -> Result<(), String> {
        self.set_setting("theme", &appearance.theme)?;
        self.set_setting("font", &appearance.font)?;
        self.set_setting("text_size", &format!("{:.0}", appearance.text_size))?;
        self.set_setting("sidebar_width", &format!("{:.0}", appearance.sidebar_width))?;
        self.set_setting(
            "settings_width",
            &format!("{:.0}", appearance.settings_width),
        )?;
        Ok(())
    }

    pub fn quick_phrases(&self) -> Result<Vec<String>, String> {
        let raw = self.setting("quick_phrases")?.unwrap_or_default();
        if raw.trim().is_empty() {
            return Ok(Vec::new());
        }
        Ok(serde_json::from_str(&raw).unwrap_or_default())
    }

    pub fn save_quick_phrases(&self, phrases: &[String]) -> Result<(), String> {
        let raw = serde_json::to_string(phrases).map_err(|error| error.to_string())?;
        self.set_setting("quick_phrases", &raw)
    }

    fn setting(&self, key: &str) -> Result<Option<String>, String> {
        self.conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| error.to_string())
    }

    fn set_setting(&self, key: &str, value: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn update_message(
        &self,
        id: i64,
        content: &str,
        reasoning: &str,
        model: &str,
    ) -> Result<(), String> {
        self.conn
            .execute(
                "UPDATE messages SET content = ?1, reasoning = ?2, model = ?3 WHERE id = ?4",
                params![content, reasoning, model, id],
            )
            .map_err(|error| error.to_string())?;
        Ok(())
    }
}

pub fn data_dir() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return PathBuf::from(xdg).join("llgc");
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".local/share/llgc")
}

fn now_secs() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

fn restrict(path: &Path, mode: u32) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn roundtrip_and_private_files() {
        let dir = std::env::temp_dir().join(format!(
            "llgc-test-{}-{}",
            std::process::id(),
            now_secs()
        ));
        let _ = fs::remove_dir_all(&dir);
        let db = Db::open_path(&dir.join("llgc.db")).unwrap();

        let mode = fs::metadata(dir.join("llgc.db")).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let dir_mode = fs::metadata(&dir).unwrap().permissions().mode() & 0o777;
        assert_eq!(dir_mode, 0o700);

        let provider_id = db
            .save_provider(&Provider {
                id: 0,
                name: "Локальный".into(),
                base_url: "http://localhost:1234/v1".into(),
                api_key: "secret".into(),
            })
            .unwrap();
        db.save_preset("Кратко", "Отвечай коротко").unwrap();
        db.save_preset("Кратко", "Ещё короче").unwrap();

        let chat_id = db
            .create_chat(&NewChat {
                title: "Новый чат".into(),
                provider_id: Some(provider_id),
                model: "demo".into(),
                system_prompt: "Ещё короче".into(),
                temperature: 0.4,
                top_p: 0.9,
                top_p_enabled: true,
                max_tokens: None,
                stream: false,
                history_limit: 40,
            })
            .unwrap();
        let chat = db.load_chat(chat_id).unwrap().unwrap();
        assert_eq!(chat.history_limit, 40);
        let user_id = db
            .insert_message(chat_id, "user", "Привет", "")
            .unwrap();
        let assistant_id = db
            .insert_message(chat_id, "assistant", "Здравствуйте", "думал")
            .unwrap();
        db.update_message(assistant_id, "Здравствуйте!", "думал дольше", "demo-model")
            .unwrap();
        db.rename_chat(chat_id, "Привет").unwrap();

        let providers = db.providers().unwrap();
        assert_eq!(providers[0].api_key, "secret");
        assert_eq!(db.presets().unwrap()[0].body, "Ещё короче");

        let chat = db.load_chat(chat_id).unwrap().unwrap();
        assert_eq!(chat.title, "Привет");
        assert!(!chat.stream);
        assert_eq!(chat.temperature, 0.4);
        assert!(chat.top_p_enabled);
        assert_eq!(chat.top_p, 0.9);
        let mut disabled = chat.clone();
        disabled.top_p_enabled = false;
        db.update_chat(&disabled).unwrap();
        let chat = db.load_chat(chat_id).unwrap().unwrap();
        assert!(!chat.top_p_enabled);
        assert_eq!(chat.top_p, 0.9);
        let messages = db.messages(chat_id).unwrap();
        assert_eq!(messages[0].id, user_id);
        assert_eq!(messages[1].content, "Здравствуйте!");
        assert_eq!(messages[1].reasoning, "думал дольше");
        assert_eq!(messages[1].model, "demo-model");

        db.save_appearance(&Appearance {
            theme: "dark".into(),
            font: "Hack".into(),
            text_size: 18.0,
            sidebar_width: 240.0,
            settings_width: 360.0,
        })
        .unwrap();
        assert_eq!(
            db.appearance().unwrap(),
            Appearance {
                theme: "dark".into(),
                font: "Hack".into(),
                text_size: 18.0,
                sidebar_width: 240.0,
                settings_width: 360.0,
            }
        );

        db.delete_preset("Кратко").unwrap();
        assert!(db.presets().unwrap().is_empty());

        db.save_quick_phrases(&["Привет".into(), "Как дела?".into()])
            .unwrap();
        assert_eq!(
            db.quick_phrases().unwrap(),
            vec!["Привет".to_string(), "Как дела?".to_string()]
        );
        db.save_quick_phrases(&[]).unwrap();
        assert!(db.quick_phrases().unwrap().is_empty());

        db.delete_chat(chat_id).unwrap();
        assert!(db.messages(chat_id).unwrap().is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
