use std::time::Duration;

use futures_util::StreamExt;
use serde_json::Value;
use sipper::Sipper;

use crate::think::{Split, ThinkSplit};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Content(String),
    Reasoning(String),
    /// Имя модели из тела ответа API (`model`).
    Model(String),
}

#[derive(Debug, Clone)]
pub struct ApiMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct CompletionRequest {
    pub base_url: String,
    pub api_key: String,
    pub model: String,
    pub messages: Vec<ApiMessage>,
    pub temperature: f64,
    /// `None` — ключ `top_p` в JSON не попадает.
    pub top_p: Option<f64>,
    pub max_tokens: Option<i64>,
    pub stream: bool,
}

/// Пауза между чанками, после которой поток считается зависшим.
/// Общего лимита на длину ответа нет: долгая генерация с живым потоком проходит.
const IDLE_TIMEOUT: Duration = Duration::from_secs(60);

pub fn join_url(base: &str, path: &str) -> String {
    let base = base.trim().trim_end_matches('/');
    let path = path.trim().trim_start_matches('/');
    format!("{base}/{path}")
}

#[derive(Debug, Clone)]
pub struct Exchange {
    pub request: String,
    pub response: String,
}

#[derive(Debug, Clone)]
pub struct CallResult {
    pub error: Option<String>,
    pub exchange: Exchange,
}

pub fn complete(request: CompletionRequest) -> impl Sipper<CallResult, Piece> {
    sipper::sipper(move |mut sender| async move { run(&mut sender, request).await })
}

async fn run(sender: &mut sipper::Sender<Piece>, request: CompletionRequest) -> CallResult {
    let url = join_url(&request.base_url, "chat/completions");
    let mut exchange = Exchange {
        request: format!("POST {url}"),
        response: "ответ не получен".into(),
    };

    let client = match reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .build()
    {
        Ok(client) => client,
        Err(error) => return failed(exchange, error.to_string()),
    };

    let payload = request.body();
    let payload_text =
        serde_json::to_string_pretty(&payload).unwrap_or_else(|_| payload.to_string());
    let mut call = client.post(&url).json(&payload);
    if !request.api_key.is_empty() {
        call = call.bearer_auth(&request.api_key);
    }
    let http = match call.build() {
        Ok(http) => http,
        Err(error) => return failed(exchange, error.to_string()),
    };
    exchange.request = request_log(&http, &payload_text);

    let response = match client.execute(http).await {
        Ok(response) => response,
        Err(error) => {
            exchange.response = format!("ответ не получен\n{error}");
            return failed(exchange, error.to_string());
        }
    };

    let status = response.status();
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .to_owned();
    exchange.response = describe_response(&response);

    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        append_body(&mut exchange.response, &body);
        let error = if body.is_empty() {
            format!("HTTP {status}")
        } else {
            format!("HTTP {status}: {}", clip(&body))
        };
        return failed(exchange, error);
    }

    if !request.stream || content_type.contains("application/json") {
        let text = match response.text().await {
            Ok(text) => text,
            Err(error) => return failed(exchange, error.to_string()),
        };
        let mut raw = RawLog::new();
        raw.push(&text);
        match decode_body(&text) {
            Ok(pieces) => {
                for piece in pieces {
                    sender.send(piece).await;
                }
                append_logged(&mut exchange.response, &raw);
                CallResult {
                    error: None,
                    exchange,
                }
            }
            Err(error) => {
                append_logged(&mut exchange.response, &raw);
                failed(exchange, error)
            }
        }
    } else {
        let mut decoder = SseDecoder::new();
        let mut raw = RawLog::new();
        let mut stream = response.bytes_stream();
        loop {
            let chunk = match tokio::time::timeout(IDLE_TIMEOUT, stream.next()).await {
                Ok(Some(chunk)) => chunk,
                Ok(None) => break,
                Err(_elapsed) => {
                    append_logged(&mut exchange.response, &raw);
                    exchange
                        .response
                        .push_str("\n\nпоток прервался\nнет данных 60 с");
                    return failed(exchange, "Нет данных от провайдера 60 с".into());
                }
            };
            let chunk = match chunk {
                Ok(chunk) => chunk,
                Err(error) => {
                    append_logged(&mut exchange.response, &raw);
                    exchange
                        .response
                        .push_str(&format!("\n\nпоток прервался\n{error}"));
                    return failed(exchange, error.to_string());
                }
            };
            let text = String::from_utf8_lossy(&chunk);
            raw.push(&text);
            for piece in decoder.push(&text) {
                sender.send(piece).await;
            }
        }
        match decoder.finish() {
            Ok(pieces) => {
                for piece in pieces {
                    sender.send(piece).await;
                }
                append_logged(&mut exchange.response, &raw);
                CallResult {
                    error: None,
                    exchange,
                }
            }
            Err(error) => {
                append_logged(&mut exchange.response, &raw);
                exchange
                    .response
                    .push_str(&format!("\n\nпоток прервался\n{error}"));
                failed(exchange, error)
            }
        }
    }
}

fn failed(exchange: Exchange, error: String) -> CallResult {
    CallResult {
        error: Some(error),
        exchange,
    }
}

fn describe_request(request: &reqwest::Request) -> String {
    let mut lines = vec![format!("{} {}", request.method(), request.url())];
    lines.extend(format_headers(request.headers()));
    lines.join("\n")
}

fn request_log(request: &reqwest::Request, body: &str) -> String {
    let mut text = describe_request(request);
    append_body(&mut text, body);
    text
}

fn describe_response(response: &reqwest::Response) -> String {
    let mut lines = vec![format!("HTTP {}", response.status())];
    lines.extend(format_headers(response.headers()));
    lines.join("\n")
}

fn format_headers(headers: &reqwest::header::HeaderMap) -> Vec<String> {
    let mut lines: Vec<String> = headers
        .iter()
        .map(|(name, value)| format!("{name}: {}", header_value(name, value)))
        .collect();
    lines.sort();
    lines
}

fn header_value(name: &reqwest::header::HeaderName, value: &reqwest::header::HeaderValue) -> String {
    let text = value.to_str().unwrap_or("");
    if name == reqwest::header::AUTHORIZATION {
        match text.split_once(' ') {
            Some((scheme, _)) => format!("{scheme} ••••"),
            None => "••••".into(),
        }
    } else {
        text.to_string()
    }
}

fn append_body(response: &mut String, body: &str) {
    response.push_str("\n\n");
    response.push_str(&clip(body));
}

/// Сырой ответ в журнале: не длиннее `clip`, с пометкой, если хвост отброшен.
struct RawLog {
    text: String,
    chars: usize,
    truncated: bool,
}

impl RawLog {
    fn new() -> Self {
        Self {
            text: String::new(),
            chars: 0,
            truncated: false,
        }
    }

    fn push(&mut self, chunk: &str) {
        if self.truncated {
            return;
        }
        const LIMIT: usize = 8_000;
        let room = LIMIT.saturating_sub(self.chars);
        if room == 0 {
            self.truncated = true;
            return;
        }
        let mut count = 0;
        for (index, _) in chunk.char_indices() {
            if count == room {
                self.text.push_str(&chunk[..index]);
                self.chars += count;
                self.truncated = true;
                return;
            }
            count += 1;
        }
        self.text.push_str(chunk);
        self.chars += count;
    }
}

fn append_logged(target: &mut String, raw: &RawLog) {
    target.push_str("\n\n");
    target.push_str(&raw.text);
    if raw.truncated {
        target.push_str("\n…обрезано");
    }
}

fn clip(text: &str) -> String {
    const LIMIT: usize = 8_000;
    let mut end = text.len();
    let mut count = 0;
    for (index, _) in text.char_indices() {
        if count == LIMIT {
            end = index;
            break;
        }
        count += 1;
    }
    if end < text.len() {
        format!("{}\n…обрезано", &text[..end])
    } else {
        text.to_string()
    }
}

pub async fn list_models(base_url: String, api_key: String) -> Result<Vec<String>, String> {
    let url = join_url(&base_url, "models");
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|error| error.to_string())?;

    let mut call = client.get(&url);
    if !api_key.is_empty() {
        call = call.bearer_auth(&api_key);
    }

    let response = call.send().await.map_err(|error| error.to_string())?;
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(if body.is_empty() {
            format!("HTTP {status}")
        } else {
            format!("HTTP {status}: {body}")
        });
    }

    let value: Value = response
        .json()
        .await
        .map_err(|error| format!("Не удалось разобрать список моделей: {error}"))?;
    let Some(data) = value.get("data").and_then(Value::as_array) else {
        return Err("В ответе нет списка моделей".into());
    };

    let mut ids = Vec::new();
    for item in data {
        if let Some(id) = item.get("id").and_then(Value::as_str) {
            if !id.is_empty() {
                ids.push(id.to_string());
            }
        }
    }
    ids.sort();
    ids.dedup();
    Ok(ids)
}

impl CompletionRequest {
    fn body(&self) -> Value {
        let messages = self
            .messages
            .iter()
            .map(|message| {
                serde_json::json!({
                    "role": message.role,
                    "content": message.content,
                })
            })
            .collect::<Vec<_>>();

        let mut body = serde_json::json!({
            "model": self.model,
            "messages": messages,
            "temperature": self.temperature,
            "stream": self.stream,
        });
        if let Some(top_p) = self.top_p {
            body["top_p"] = serde_json::json!(top_p);
        }
        if let Some(max_tokens) = self.max_tokens {
            body["max_tokens"] = serde_json::json!(max_tokens);
        }
        body
    }
}

pub struct SseDecoder {
    buf: String,
    pending: String,
    think: ThinkSplit,
    json_mode: bool,
    saw_data: bool,
    done: bool,
    error: Option<String>,
}

impl SseDecoder {
    pub fn new() -> Self {
        Self {
            buf: String::new(),
            pending: String::new(),
            think: ThinkSplit::new(),
            json_mode: false,
            saw_data: false,
            done: false,
            error: None,
        }
    }

    pub fn push(&mut self, chunk: &str) -> Vec<Piece> {
        if self.done {
            return Vec::new();
        }
        self.buf.push_str(chunk);
        if self.json_mode {
            return Vec::new();
        }
        if !self.saw_data && self.buf.trim_start().starts_with('{') {
            self.json_mode = true;
            return Vec::new();
        }

        let mut pieces = Vec::new();
        while let Some(pos) = self.buf.find('\n') {
            let mut line: String = self.buf.drain(..=pos).collect();
            if line.ends_with('\n') {
                line.pop();
            }
            if line.ends_with('\r') {
                line.pop();
            }
            pieces.extend(self.on_line(&line));
            if self.done || self.json_mode {
                break;
            }
        }
        pieces
    }

    pub fn finish(&mut self) -> Result<Vec<Piece>, String> {
        if let Some(error) = self.error.take() {
            return Err(error);
        }
        if self.json_mode || (!self.saw_data && self.buf.trim_start().starts_with('{')) {
            let body = std::mem::take(&mut self.buf);
            return decode_completion_json(&body);
        }

        let mut pieces = Vec::new();
        if !self.buf.is_empty() && !self.done {
            let line = std::mem::take(&mut self.buf);
            pieces.extend(self.on_line(line.trim_end_matches(['\n', '\r'])));
        }
        if let Some(error) = self.error.take() {
            return Err(error);
        }
        pieces.extend(pieces_of(self.think.finish(&mut self.pending)));
        Ok(pieces)
    }

    fn on_line(&mut self, line: &str) -> Vec<Piece> {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with(':') {
            return Vec::new();
        }
        let Some(payload) = trimmed.strip_prefix("data:") else {
            return Vec::new();
        };
        let payload = payload.trim();
        if payload.is_empty() {
            return Vec::new();
        }
        if payload == "[DONE]" {
            self.done = true;
            return Vec::new();
        }
        self.saw_data = true;
        match decode_event(payload, &mut self.think, &mut self.pending) {
            Ok(pieces) => pieces,
            Err(error) => {
                self.error = Some(error);
                self.done = true;
                Vec::new()
            }
        }
    }
}

pub fn decode_body(text: &str) -> Result<Vec<Piece>, String> {
    let trimmed = text.trim();
    if trimmed.starts_with('{') {
        decode_completion_json(trimmed)
    } else {
        let mut decoder = SseDecoder::new();
        let mut pieces = decoder.push(trimmed);
        pieces.extend(decoder.finish()?);
        Ok(pieces)
    }
}

pub fn decode_completion_json(text: &str) -> Result<Vec<Piece>, String> {
    let value: Value = serde_json::from_str(text)
        .map_err(|error| format!("Не удалось разобрать ответ: {error}"))?;
    if let Some(error) = value.get("error") {
        return Err(error_message(error));
    }
    let mut pieces = Vec::new();
    if let Some(model) = response_model(&value) {
        pieces.push(Piece::Model(model));
    }
    let Some(choice) = value.get("choices").and_then(|choices| choices.get(0)) else {
        return Ok(pieces);
    };
    let mut think = ThinkSplit::new();
    let mut pending = String::new();
    pieces.extend(decode_choice(choice, &mut think, &mut pending)?);
    pieces.extend(pieces_of(think.finish(&mut pending)));
    Ok(pieces)
}

fn decode_event(payload: &str, think: &mut ThinkSplit, pending: &mut String) -> Result<Vec<Piece>, String> {
    let value: Value = serde_json::from_str(payload)
        .map_err(|error| format!("Не удалось разобрать ответ: {error}"))?;
    if let Some(error) = value.get("error") {
        return Err(error_message(error));
    }
    let mut pieces = Vec::new();
    if let Some(model) = response_model(&value) {
        pieces.push(Piece::Model(model));
    }
    if let Some(choice) = value.get("choices").and_then(|choices| choices.get(0)) {
        pieces.extend(decode_choice(choice, think, pending)?);
    }
    Ok(pieces)
}

fn response_model(value: &Value) -> Option<String> {
    value
        .get("model")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
}

fn decode_choice(choice: &Value, think: &mut ThinkSplit, pending: &mut String) -> Result<Vec<Piece>, String> {
    let node = if choice.get("delta").is_some_and(Value::is_object) {
        &choice["delta"]
    } else if choice.get("message").is_some_and(Value::is_object) {
        &choice["message"]
    } else {
        choice
    };
    Ok(apply_node(node, think, pending))
}

fn apply_node(node: &Value, think: &mut ThinkSplit, pending: &mut String) -> Vec<Piece> {
    let mut pieces = Vec::new();
    if let Some(reasoning) = first_string(node, &["reasoning_content", "reasoning"]) {
        if !reasoning.is_empty() {
            think.saw_field();
            pieces.push(Piece::Reasoning(reasoning));
        }
    }
    if let Some(content) = json_string(node, "content") {
        pieces.extend(pieces_of(think.push(pending, &content)));
    }
    pieces
}

fn pieces_of(split: Split) -> Vec<Piece> {
    let mut pieces = Vec::new();
    if !split.reasoning.is_empty() {
        pieces.push(Piece::Reasoning(split.reasoning));
    }
    if !split.content.is_empty() {
        pieces.push(Piece::Content(split.content));
    }
    pieces
}

fn json_string(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_string)
}

fn first_string(value: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| json_string(value, key))
}

fn error_message(error: &Value) -> String {
    if let Some(message) = error.get("message").and_then(Value::as_str) {
        return message.to_string();
    }
    if let Some(message) = error.as_str() {
        return message.to_string();
    }
    error.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_url_without_adding_v1() {
        assert_eq!(
            join_url("http://localhost:1234/v1/", "/chat/completions"),
            "http://localhost:1234/v1/chat/completions"
        );
        assert_eq!(
            join_url("http://localhost:1234/v1", "models"),
            "http://localhost:1234/v1/models"
        );
    }

    #[test]
    fn decodes_sse_until_done() {
        let text = concat!(
            "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"дум\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"Привет\"}}]}\n\n",
            "data: [DONE]\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"лишнее\"}}]}\n",
        );
        let pieces = decode_body(text).unwrap();
        assert_eq!(
            pieces,
            vec![
                Piece::Reasoning("дум".into()),
                Piece::Content("Привет".into()),
            ]
        );
    }

    #[test]
    fn decodes_single_json_and_prefers_reasoning_field() {
        let text = r#"{
            "model": "nemorton-3-ultra",
            "choices": [{
                "message": {
                    "content": "<think>скрыто</think>Ответ",
                    "reasoning_content": "поле"
                }
            }]
        }"#;
        let pieces = decode_completion_json(text).unwrap();
        assert_eq!(
            pieces,
            vec![
                Piece::Model("nemorton-3-ultra".into()),
                Piece::Reasoning("поле".into()),
                Piece::Content("Ответ".into()),
            ]
        );
    }

    #[test]
    fn decodes_json_body_that_arrived_instead_of_sse() {
        let mut decoder = SseDecoder::new();
        let mut pieces = decoder.push(r#"{"choices":[{"message":{"content":"Привет"}}]}"#);
        pieces.extend(decoder.finish().unwrap());
        assert_eq!(pieces, vec![Piece::Content("Привет".into())]);
    }

    #[test]
    fn think_tag_split_between_sse_events() {
        let mut decoder = SseDecoder::new();
        let mut pieces = decoder.push(
            "data: {\"choices\":[{\"delta\":{\"content\":\"<thi\"}}]}\n",
        );
        pieces.extend(decoder.push(
            "data: {\"choices\":[{\"delta\":{\"content\":\"nk>мысль</thi\"}}]}\n",
        ));
        pieces.extend(decoder.push(
            "data: {\"choices\":[{\"delta\":{\"content\":\"nk>ответ\"}}]}\n",
        ));
        pieces.extend(decoder.push("data: [DONE]\n"));
        pieces.extend(decoder.finish().unwrap());

        let reasoning: String = pieces
            .iter()
            .filter_map(|piece| match piece {
                Piece::Reasoning(text) => Some(text.as_str()),
                _ => None,
            })
            .collect();
        let content: String = pieces
            .iter()
            .filter_map(|piece| match piece {
                Piece::Content(text) => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(reasoning, "мысль");
        assert_eq!(content, "ответ");
    }

    #[test]
    fn hides_the_authorization_value() {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(
            reqwest::header::AUTHORIZATION,
            reqwest::header::HeaderValue::from_static("Bearer secret-token"),
        );
        headers.insert(
            reqwest::header::CONTENT_TYPE,
            reqwest::header::HeaderValue::from_static("application/json"),
        );
        let lines = format_headers(&headers);
        let text = lines.join("\n");
        assert!(text.contains("authorization: Bearer ••••"));
        assert!(text.contains("content-type: application/json"));
        assert!(!text.contains("secret-token"));
    }

    #[test]
    fn request_log_includes_body_and_hides_the_key() {
        let body = serde_json::json!({"model": "demo", "messages": []});
        let body_text = serde_json::to_string_pretty(&body).unwrap();
        let http = reqwest::Client::new()
            .post("http://127.0.0.1/v1/chat/completions")
            .bearer_auth("secret-token")
            .body(body_text.clone())
            .build()
            .unwrap();
        let text = request_log(&http, &body_text);
        assert!(text.contains("POST http://127.0.0.1/v1/chat/completions"));
        assert!(text.contains("authorization: Bearer ••••"));
        assert!(text.contains("\"model\": \"demo\""));
        assert!(!text.contains("secret-token"));
    }

    #[test]
    fn omits_top_p_when_unset() {
        let request = CompletionRequest {
            base_url: "http://127.0.0.1/v1".into(),
            api_key: String::new(),
            model: "demo".into(),
            messages: Vec::new(),
            temperature: 0.7,
            top_p: None,
            max_tokens: Some(32),
            stream: true,
        };
        let body = request.body();
        assert!(body.get("top_p").is_none());
        assert_eq!(body["max_tokens"], 32);
        assert_eq!(body["temperature"], 0.7);
    }

    #[test]
    fn includes_top_p_when_set() {
        let request = CompletionRequest {
            base_url: "http://127.0.0.1/v1".into(),
            api_key: String::new(),
            model: "demo".into(),
            messages: Vec::new(),
            temperature: 0.7,
            top_p: Some(0.9),
            max_tokens: None,
            stream: true,
        };
        let body = request.body();
        assert_eq!(body["top_p"], serde_json::json!(0.9));
        assert!(body.get("max_tokens").is_none());
    }
}
