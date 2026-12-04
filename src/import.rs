use crate::think;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedMessage {
    pub role: String,
    pub content: String,
    pub reasoning: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedChat {
    pub title: String,
    pub system_prompt: String,
    pub messages: Vec<ImportedMessage>,
}

#[derive(serde::Deserialize)]
struct RawMessage {
    role: String,
    content: String,
}

pub fn parse_import(text: &str) -> Result<ImportedChat, String> {
    let text = text.trim_start_matches('\u{feff}').trim();
    if !text.starts_with('[') {
        return Err("Нужен JSON-массив сообщений".into());
    }

    let items: Vec<RawMessage> = serde_json::from_str(text)
        .map_err(|error| format!("Не удалось разобрать JSON: {error}"))?;
    if items.is_empty() {
        return Err("Массив пуст".into());
    }

    let mut systems = Vec::new();
    let mut messages = Vec::new();

    for (index, item) in items.into_iter().enumerate() {
        match item.role.as_str() {
            "system" => systems.push(item.content),
            "user" | "assistant" => {
                let (content, reasoning) = think::extract(&item.content);
                messages.push(ImportedMessage {
                    role: item.role,
                    content,
                    reasoning,
                });
            }
            other => {
                return Err(format!(
                    "Неизвестная роль «{other}» в элементе {index}"
                ));
            }
        }
    }

    let system_prompt = systems
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");

    let title = messages
        .iter()
        .find(|message| message.role == "user")
        .map(|message| title_from(&message.content))
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| "Импорт".into());

    Ok(ImportedChat {
        title,
        system_prompt,
        messages,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportTurn {
    pub role: String,
    pub content: String,
    pub reasoning: String,
}

/// JSON-массив в том виде, который принимает `parse_import`.
/// Рассуждение возвращается внутрь `<think>`, чтобы повторный импорт его разобрал.
pub fn export_chat(system_prompt: &str, messages: &[ExportTurn]) -> String {
    let mut items = Vec::new();
    let system = system_prompt.trim();
    if !system.is_empty() {
        items.push(serde_json::json!({
            "role": "system",
            "content": system,
        }));
    }
    for message in messages {
        if message.role != "user" && message.role != "assistant" {
            continue;
        }
        if message.content.is_empty() && message.reasoning.is_empty() {
            continue;
        }
        items.push(serde_json::json!({
            "role": message.role,
            "content": export_content(&message.content, &message.reasoning),
        }));
    }
    serde_json::to_string_pretty(&items).unwrap_or_else(|_| "[]".into())
}

fn export_content(content: &str, reasoning: &str) -> String {
    if reasoning.is_empty() {
        content.to_string()
    } else {
        format!("<think>{reasoning}</think>{content}")
    }
}

pub fn title_from(text: &str) -> String {
    let line = text
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("")
        .trim();
    let mut title: String = line.chars().take(48).collect();
    if line.chars().count() > 48 {
        title.push('…');
    }
    title
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn several_system_messages_become_one_prompt() {
        let imported = parse_import(
            r#"[
                {"role": "system", "content": "Первый"},
                {"role": "system", "content": "Второй"},
                {"role": "assistant", "content": "Ответ <think>мысль</think>готов"},
                {"role": "user", "content": "Вопрос"}
            ]"#,
        )
        .unwrap();

        assert_eq!(imported.system_prompt, "Первый\n\nВторой");
        assert_eq!(imported.title, "Вопрос");
        assert_eq!(imported.messages.len(), 2);
        assert_eq!(imported.messages[0].role, "assistant");
        assert_eq!(imported.messages[0].content, "Ответ готов");
        assert_eq!(imported.messages[0].reasoning, "мысль");
        assert_eq!(imported.messages[1].role, "user");
        assert!(imported.messages.iter().all(|message| message.role != "system"));
    }

    #[test]
    fn system_only_chat_is_allowed() {
        let imported = parse_import(r#"[{"role":"system","content":"Только промпт"}]"#).unwrap();
        assert_eq!(imported.title, "Импорт");
        assert_eq!(imported.system_prompt, "Только промпт");
        assert!(imported.messages.is_empty());
    }

    #[test]
    fn empty_array_is_rejected() {
        assert!(parse_import("[]").is_err());
    }

    #[test]
    fn unknown_role_is_rejected() {
        let error = parse_import(r#"[{"role":"tool","content":"x"}]"#).unwrap_err();
        assert!(error.contains("tool"));
    }

    #[test]
    fn export_roundtrip_keeps_prompt_and_reasoning() {
        let text = export_chat(
            "Будь краток",
            &[
                ExportTurn {
                    role: "user".into(),
                    content: "Вопрос".into(),
                    reasoning: String::new(),
                },
                ExportTurn {
                    role: "assistant".into(),
                    content: "Ответ".into(),
                    reasoning: "мысль".into(),
                },
                ExportTurn {
                    role: "assistant".into(),
                    content: String::new(),
                    reasoning: String::new(),
                },
            ],
        );
        let imported = parse_import(&text).unwrap();
        assert_eq!(imported.system_prompt, "Будь краток");
        assert_eq!(imported.title, "Вопрос");
        assert_eq!(imported.messages.len(), 2);
        assert_eq!(imported.messages[0].content, "Вопрос");
        assert_eq!(imported.messages[1].content, "Ответ");
        assert_eq!(imported.messages[1].reasoning, "мысль");
    }
}
