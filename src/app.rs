use std::collections::BTreeSet;

use iced::widget::{scrollable, text_editor};
use iced::{Event, Element, Font, Subscription, Task, Theme};

use crate::db::{
    Appearance, ChatRecord, ChatSummary, Db, NewChat, Preset, Provider, StoredMessage,
};
use std::collections::HashMap;
use crate::import::{self, ImportedChat};
use crate::openai::{self, ApiMessage, CallResult, CompletionRequest, Piece};
use crate::think;

pub(crate) const CHAT_SCROLL: &str = "chat-scroll";
pub(crate) const COMPOSER: &str = "composer";
pub(crate) const CHAT_TITLE: &str = "chat-title";

pub(crate) struct App {
    pub db: Option<Db>,
    pub startup_error: Option<String>,
    pub screen: Screen,
    pub chats: Vec<ChatSummary>,
    pub providers: Vec<Provider>,
    pub presets: Vec<Preset>,
    pub quick_phrases: Vec<String>,
    pub quick_phrase_draft: String,
    pub models: Vec<String>,
    pub active: Option<ActiveChat>,
    /// Chats opened in this session that are not currently displayed.
    /// Keeps composer drafts and in-flight streaming messages alive while
    /// the user switches between chats.
    cached: HashMap<i64, ActiveChat>,
    pub chat_title: Option<String>,
    pub composer: text_editor::Content,
    pub prompt_name: String,
    pub form: ProviderForm,
    pub paste: Option<text_editor::Content>,
    pub error: String,
    pub notice: String,
    pub theme: Theme,
    pub theme_choice: String,
    system_mode: iced::theme::Mode,
    pub font_name: String,
    pub fonts: Vec<&'static str>,
    pub text_size: f32,
    pub pulse: u8,
    pub editing: Option<MessageEdit>,
    pub last_exchange: Option<openai::Exchange>,
    pub show_exchange: bool,
    pub show_request_body: bool,
    pub show_response_body: bool,
    pub show_inspector: bool,
    pub system_prompt_expanded: bool,
    pub stick_to_bottom: bool,
    pub sidebar_width: f32,
    pub settings_width: f32,
    resizing: Option<PanelResize>,
    live: LiveMap,
    next_generation: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PanelEdge {
    Sidebar,
    Settings,
}

struct PanelResize {
    edge: PanelEdge,
    origin_x: Option<f32>,
    origin_width: f32,
}

pub(crate) struct MessageEdit {
    pub message_id: i64,
    pub draft: text_editor::Content,
}

pub(crate) struct ActiveChat {
    pub id: i64,
    pub title: String,
    pub provider_id: Option<i64>,
    pub model: String,
    pub system_prompt: text_editor::Content,
    /// Заготовка, загруженная в этот чат в текущей сессии. В базу не пишется.
    pub selected_preset: Option<String>,
    pub temperature: f64,
    pub top_p: f64,
    pub top_p_enabled: bool,
    pub max_tokens: Option<i64>,
    pub max_tokens_text: String,
    pub stream: bool,
    pub history_limit: i64,
    pub history_limit_text: String,
    pub messages: Vec<UiMessage>,
    pub composer: text_editor::Content,
}

pub(crate) struct UiMessage {
    pub id: i64,
    pub role: String,
    pub content: String,
    pub reasoning: String,
    pub model: String,
    pub content_view: text_editor::Content,
    pub reasoning_view: text_editor::Content,
    pub markdown: iced::widget::markdown::Content,
    pub thinking_open: bool,
    pub user_toggled: bool,
    pub show_raw: bool,
}

struct Live {
    generation: u64,
    chat_id: i64,
    message_id: i64,
    stored_content: String,
    stored_reasoning: String,
    stored_model: String,
    _handle: iced::task::Handle,
}

// Per-chat live generations for parallel generation support
type LiveMap = HashMap<i64, Live>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Screen {
    Chat,
    Providers,
    Settings,
}

pub(crate) struct ProviderForm {
    pub id: Option<i64>,
    pub name: String,
    pub base_url: String,
    pub api_key: String,
}

impl Default for ProviderForm {
    fn default() -> Self {
        Self {
            id: None,
            name: String::new(),
            base_url: String::new(),
            api_key: String::new(),
        }
    }
}

#[derive(Clone)]
pub(crate) enum Message {
    ThemeMode(iced::theme::Mode),
    Composer(text_editor::Action),
    SystemPrompt(text_editor::Action),
    Send,
    RetryLast,
    Stop,
    Pulse,
    BrowseMessage(i64, text_editor::Action),
    BrowseReasoning(i64, text_editor::Action),
    CopyMessage(i64),
    ChatScrolled(scrollable::Viewport),
    ResizeStart(PanelEdge),
    ResizeDrag(f32),
    ResizeEnd,
    HistoryLimit(String),
    Delta(u64, Piece),
    Done(u64, CallResult),
    BeginEdit(i64),
    Edit(text_editor::Action),
    SaveEdit,
    CancelEdit,
    DeleteMessage(i64),
    ToggleExchange,
    ToggleRequestBody,
    ToggleResponseBody,
    ToggleInspector,
    ToggleSystemPromptExpand,
    FillComposer(String),
    NewChat,
    OpenChat(i64),
    DeleteChat(i64),
    EditChatTitle,
    ChatTitle(String),
    SaveChatTitle,
    CancelChatTitle,
    ImportFile,
    ImportPicked(Result<Option<String>, String>),
    ExportChat,
    ExportSaved(Result<bool, String>),
    BeginPaste,
    Paste(text_editor::Action),
    ConfirmPaste,
    CancelPaste,
    ShowProviders,
    ShowChat,
    ShowSettings,
    PickTheme(String),
    PickFont(String),
    TextSize(f32),
    SelectProvider(i64),
    NewProvider,
    FormName(String),
    FormUrl(String),
    FormKey(String),
    SaveProvider,
    DeleteProvider,
    CheckProvider,
    ProviderChecked(Result<Vec<String>, String>),
    PickProvider(String),
    ModelChanged(String),
    PickModel(String),
    RefreshModels,
    ModelsReady(i64, Result<Vec<String>, String>),
    Temperature(f64),
    TopP(f64),
    TopPEnabled(bool),
    MaxTokens(String),
    Stream(bool),
    PromptName(String),
    PickPreset(String),
    SavePreset,
    DeletePreset,
    QuickPhraseDraft(String),
    AddQuickPhrase,
    DeleteQuickPhrase(usize),
    SendQuickPhrase(String),
    ToggleThinking(i64),
    ToggleRawView(i64),
    OpenLink(String),
}

impl App {
    pub fn boot() -> (Self, Task<Message>) {
        match Db::open_default() {
            Ok(db) => {
                let mut app = Self::ready(db);
                let open_id = app.chats.first().map(|chat| chat.id);
                let mut task = iced::system::theme().map(Message::ThemeMode);
                if let Some(id) = open_id {
                    task = Task::batch([task, app.open_chat(id)]);
                }
                (app, task)
            }
            Err(error) => (Self::failed(error), Task::none()),
        }
    }

    fn ready(db: Db) -> Self {
        let mut app = Self::empty(None);
        app.db = Some(db);
        app.fonts = system_fonts();
        app.load_appearance();
        app.load_quick_phrases();
        if let Err(error) = app.reload() {
            app.startup_error = Some(error);
        }
        app
    }

    fn failed(error: String) -> Self {
        let mut app = Self::empty(Some(error.clone()));
        app.error = error;
        app
    }

    fn empty(startup_error: Option<String>) -> Self {
        Self {
            db: None,
            startup_error,
            screen: Screen::Chat,
            chats: Vec::new(),
            providers: Vec::new(),
            presets: Vec::new(),
            quick_phrases: Vec::new(),
            quick_phrase_draft: String::new(),
            models: Vec::new(),
            active: None,
            cached: HashMap::new(),
            chat_title: None,
            composer: text_editor::Content::new(),
            prompt_name: String::new(),
            form: ProviderForm::default(),
            paste: None,
            error: String::new(),
            notice: String::new(),
            theme: crate::theme::light(),
            theme_choice: "system".into(),
            system_mode: iced::theme::Mode::Light,
            font_name: String::new(),
            fonts: Vec::new(),
            text_size: 16.0,
            pulse: 0,
            editing: None,
            last_exchange: None,
            show_exchange: false,
            show_request_body: false,
            show_response_body: false,
            show_inspector: true,
            system_prompt_expanded: false,
            stick_to_bottom: true,
            sidebar_width: 248.0,
            settings_width: 300.0,
            resizing: None,
            live: HashMap::new(),
            next_generation: 1,
        }
    }

    pub fn title(&self) -> String {
        match self.screen {
            Screen::Settings => "Настройки — llgc".into(),
            Screen::Chat => match &self.active {
                Some(chat) => format!("{} — llgc", chat.title),
                None => "llgc".into(),
            },
            Screen::Providers => "llgc".into(),
        }
    }

    pub fn theme(&self) -> Theme {
        self.theme.clone()
    }

    pub fn scale(&self) -> f32 {
        self.text_size / 16.0
    }

    pub(crate) fn ui_font(&self) -> Font {
        self.fonts
            .iter()
            .find(|name| **name == self.font_name)
            .map(|name| Font::with_name(name))
            .unwrap_or(Font::DEFAULT)
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![iced::system::theme_changes().map(Message::ThemeMode)];
        if !self.live.is_empty() {
            subs.push(iced::time::every(iced::time::milliseconds(420)).map(|_| Message::Pulse));
        }
        if self.resizing.is_some() {
            subs.push(iced::event::listen_with(resize_events));
        }
        Subscription::batch(subs)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ThemeMode(mode) => {
                // Light и None дают одну палитру. Если пересоздавать Theme на каждом
                // таком событии, окно начинает мигать (особенно при фокусе полей ввода).
                let before = normalize_mode(self.system_mode);
                let after = normalize_mode(mode);
                self.system_mode = mode;
                if self.theme_choice == "system" && before != after {
                    self.apply_theme();
                }
                Task::none()
            }
            Message::Composer(action) => {
                self.composer.perform(action);
                if let Some(chat) = &mut self.active {
                    chat.composer = self.composer.clone();
                }
                Task::none()
            }
            Message::SystemPrompt(action) => {
                let edit = action.is_edit();
                if let Some(chat) = &mut self.active {
                    chat.system_prompt.perform(action);
                    if edit {
                        chat.selected_preset = None;
                    }
                }
                if edit {
                    self.save_active();
                }
                Task::none()
            }
            Message::Send => self.send(),
            Message::RetryLast => self.retry_last(),
            Message::Stop => self.stop(),
            Message::Pulse => {
                self.pulse = self.pulse.wrapping_add(1);
                self.persist_live();
                Task::none()
            }
            Message::BrowseMessage(id, action) => {
                if !action.is_edit() {
                    if let Some(message) = self
                        .active
                        .as_mut()
                        .and_then(|chat| chat.messages.iter_mut().find(|message| message.id == id))
                    {
                        message.content_view.perform(action);
                    }
                }
                Task::none()
            }
            Message::BrowseReasoning(id, action) => {
                if !action.is_edit() {
                    if let Some(message) = self
                        .active
                        .as_mut()
                        .and_then(|chat| chat.messages.iter_mut().find(|message| message.id == id))
                    {
                        message.reasoning_view.perform(action);
                    }
                }
                Task::none()
            }
            Message::CopyMessage(id) => {
                let text = self.active.as_ref().and_then(|chat| {
                    chat.messages.iter().find(|message| message.id == id).map(|message| {
                        if message.reasoning.is_empty() {
                            message.content.clone()
                        } else {
                            format!("{}\n\n{}", message.reasoning, message.content)
                        }
                    })
                });
                if let Some(text) = text {
                    if !text.is_empty() {
                        self.notice = "Скопировано".into();
                        return iced::clipboard::write(text);
                    }
                }
                Task::none()
            }
            Message::ChatScrolled(viewport) => {
                self.stick_to_bottom = viewport_at_bottom(&viewport);
                Task::none()
            }
            Message::ResizeStart(edge) => {
                let origin_width = match edge {
                    PanelEdge::Sidebar => self.sidebar_width,
                    PanelEdge::Settings => self.settings_width,
                };
                self.resizing = Some(PanelResize {
                    edge,
                    origin_x: None,
                    origin_width,
                });
                Task::none()
            }
            Message::ResizeDrag(x) => {
                self.resize_drag(x);
                Task::none()
            }
            Message::ResizeEnd => {
                if self.resizing.take().is_some() {
                    self.save_appearance();
                }
                Task::none()
            }
            Message::HistoryLimit(text) => {
                if let Some(chat) = &mut self.active {
                    chat.history_limit_text = text;
                    match parse_history_limit(&chat.history_limit_text) {
                        Ok(value) => {
                            chat.history_limit = value;
                            self.error.clear();
                            self.save_active();
                        }
                        Err(error) => self.error = error,
                    }
                }
                Task::none()
            }
            Message::BeginEdit(id) => self.begin_edit(id),
            Message::Edit(action) => {
                if let Some(edit) = &mut self.editing {
                    edit.draft.perform(action);
                }
                Task::none()
            }
            Message::SaveEdit => self.save_edit(),
            Message::CancelEdit => {
                self.editing = None;
                Task::none()
            }
            Message::DeleteMessage(id) => self.delete_message(id),
            Message::ToggleExchange => {
                self.show_exchange = !self.show_exchange;
                Task::none()
            }
            Message::ToggleRequestBody => {
                self.show_request_body = !self.show_request_body;
                Task::none()
            }
            Message::ToggleResponseBody => {
                self.show_response_body = !self.show_response_body;
                Task::none()
            }
            Message::ToggleInspector => {
                self.show_inspector = !self.show_inspector;
                Task::none()
            }
            Message::ToggleSystemPromptExpand => {
                self.system_prompt_expanded = !self.system_prompt_expanded;
                Task::none()
            }
            Message::FillComposer(text) => {
                self.composer = text_editor::Content::with_text(&text);
                if let Some(chat) = &mut self.active {
                    chat.composer = self.composer.clone();
                }
                iced::widget::operation::focus(COMPOSER)
            }
            Message::Delta(generation, piece) => self.delta(generation, piece),
            Message::Done(generation, result) => self.done(generation, result),
            Message::NewChat => self.new_chat(),
            Message::OpenChat(id) => self.open_chat(id),
            Message::DeleteChat(id) => self.delete_chat(id),
            Message::EditChatTitle => {
                if let Some(chat) = &self.active {
                    self.chat_title = Some(chat.title.clone());
                }
                iced::widget::operation::focus(CHAT_TITLE)
            }
            Message::ChatTitle(text) => {
                self.chat_title = Some(text);
                Task::none()
            }
            Message::SaveChatTitle => {
                let Some(draft) = self.chat_title.take() else {
                    return Task::none();
                };
                let title = draft.trim().to_string();
                if title.is_empty() {
                    self.error = "Введите название чата".into();
                    return Task::none();
                }
                if let Some(chat) = &mut self.active {
                    chat.title = title.clone();
                }
                self.save_active();
                self.reload_ok();
                Task::none()
            }
            Message::CancelChatTitle => {
                self.chat_title = None;
                Task::none()
            }
            Message::ImportFile => Task::perform(pick_json(), Message::ImportPicked),
            Message::ExportChat => export_active(self),
            Message::ExportSaved(Ok(true)) => {
                self.notice = "Чат экспортирован".into();
                self.error.clear();
                Task::none()
            }
            Message::ExportSaved(Ok(false)) => Task::none(),
            Message::ExportSaved(Err(error)) => {
                self.error = error;
                Task::none()
            }
            Message::ImportPicked(Ok(None)) => Task::none(),
            Message::ImportPicked(Ok(Some(text))) => self.import_text(&text),
            Message::ImportPicked(Err(error)) => {
                self.error = error;
                self.paste = Some(text_editor::Content::new());
                self.screen = Screen::Chat;
                Task::none()
            }
            Message::BeginPaste => {
                self.paste = Some(text_editor::Content::new());
                self.screen = Screen::Chat;
                self.error.clear();
                Task::none()
            }
            Message::Paste(action) => {
                if let Some(paste) = &mut self.paste {
                    paste.perform(action);
                }
                Task::none()
            }
            Message::ConfirmPaste => {
                let text = self
                    .paste
                    .as_ref()
                    .map(text_editor::Content::text)
                    .unwrap_or_default();
                self.import_text(&text)
            }
            Message::CancelPaste => {
                self.paste = None;
                Task::none()
            }
            Message::ShowProviders => {
                self.screen = Screen::Providers;
                Task::none()
            }
            Message::ShowChat => {
                self.screen = Screen::Chat;
                Task::none()
            }
            Message::ShowSettings => {
                self.screen = Screen::Settings;
                Task::none()
            }
            Message::PickTheme(label) => {
                self.theme_choice = match label.as_str() {
                    "Светлая" => "light",
                    "Тёмная" => "dark",
                    _ => "system",
                }
                .into();
                self.apply_theme();
                self.save_appearance();
                Task::none()
            }
            Message::PickFont(name) => {
                self.font_name = if name == "По умолчанию" {
                    String::new()
                } else {
                    name
                };
                self.save_appearance();
                Task::none()
            }
            Message::TextSize(value) => {
                self.text_size = value.round().clamp(12.0, 24.0);
                self.save_appearance();
                Task::none()
            }
            Message::SelectProvider(id) => {
                if let Some(provider) = self.providers.iter().find(|provider| provider.id == id) {
                    self.form = ProviderForm {
                        id: Some(provider.id),
                        name: provider.name.clone(),
                        base_url: provider.base_url.clone(),
                        api_key: provider.api_key.clone(),
                    };
                }
                Task::none()
            }
            Message::NewProvider => {
                self.form = ProviderForm::default();
                Task::none()
            }
            Message::FormName(name) => {
                self.form.name = name;
                Task::none()
            }
            Message::FormUrl(url) => {
                self.form.base_url = url;
                Task::none()
            }
            Message::FormKey(key) => {
                self.form.api_key = key;
                Task::none()
            }
            Message::SaveProvider => self.save_provider(),
            Message::DeleteProvider => self.delete_provider(),
            Message::CheckProvider => self.check_provider(),
            Message::ProviderChecked(result) => {
                match result {
                    Ok(models) => {
                        self.notice = format!("Моделей: {}", models.len());
                        self.error.clear();
                        if self
                            .active
                            .as_ref()
                            .and_then(|chat| chat.provider_id)
                            .is_some_and(|id| Some(id) == self.form.id)
                        {
                            self.models = models;
                        }
                    }
                    Err(error) => self.error = error,
                }
                Task::none()
            }
            Message::PickProvider(name) => self.pick_provider(&name),
            Message::ModelChanged(model) => {
                if let Some(chat) = &mut self.active {
                    chat.model = model;
                }
                self.save_active();
                Task::none()
            }
            Message::PickModel(model) => {
                if let Some(chat) = &mut self.active {
                    chat.model = model;
                }
                self.save_active();
                Task::none()
            }
            Message::RefreshModels => self
                .active
                .as_ref()
                .and_then(|chat| chat.provider_id)
                .map(|id| self.fetch_models(id))
                .unwrap_or_else(Task::none),
            Message::ModelsReady(provider_id, result) => {
                let current = self.active.as_ref().and_then(|chat| chat.provider_id);
                if current == Some(provider_id) {
                    match result {
                        Ok(models) => {
                            self.models = models;
                            self.error.clear();
                        }
                        Err(error) => self.error = error,
                    }
                }
                Task::none()
            }
            Message::Temperature(value) => {
                if let Some(chat) = &mut self.active {
                    chat.temperature = value;
                }
                self.save_active();
                Task::none()
            }
            Message::TopP(value) => {
                if let Some(chat) = &mut self.active {
                    chat.top_p = value;
                }
                self.save_active();
                Task::none()
            }
            Message::TopPEnabled(enabled) => {
                if let Some(chat) = &mut self.active {
                    chat.top_p_enabled = enabled;
                }
                self.save_active();
                Task::none()
            }
            Message::MaxTokens(text) => {
                if let Some(chat) = &mut self.active {
                    chat.max_tokens_text = text;
                    match parse_max_tokens(&chat.max_tokens_text) {
                        Ok(value) => {
                            chat.max_tokens = value;
                            self.error.clear();
                            self.save_active();
                        }
                        Err(error) => self.error = error,
                    }
                }
                Task::none()
            }
            Message::Stream(enabled) => {
                if let Some(chat) = &mut self.active {
                    chat.stream = enabled;
                }
                self.save_active();
                Task::none()
            }
            Message::PromptName(name) => {
                self.prompt_name = name;
                Task::none()
            }
            Message::PickPreset(name) => self.load_preset(&name),
            Message::SavePreset => self.save_preset(),
            Message::DeletePreset => self.delete_preset(),
            Message::QuickPhraseDraft(text) => {
                self.quick_phrase_draft = text;
                Task::none()
            }
            Message::AddQuickPhrase => {
                self.add_quick_phrase();
                Task::none()
            }
            Message::DeleteQuickPhrase(index) => {
                self.delete_quick_phrase(index);
                Task::none()
            }
            Message::SendQuickPhrase(phrase) => self.send_quick_phrase(phrase),
            Message::ToggleThinking(id) => {
                if let Some(chat) = &mut self.active {
                    if let Some(message) = chat.messages.iter_mut().find(|message| message.id == id)
                    {
                        message.user_toggled = true;
                        message.thinking_open = !message.thinking_open;
                    }
                }
                Task::none()
            }
            Message::ToggleRawView(id) => {
                if let Some(chat) = &mut self.active {
                    if let Some(message) = chat.messages.iter_mut().find(|message| message.id == id)
                    {
                        message.show_raw = !message.show_raw;
                        if message.show_raw {
                            refresh_message_views(message);
                        }
                    }
                }
                Task::none()
            }
            Message::OpenLink(url) => {
                if url.starts_with("http://") || url.starts_with("https://") {
                    let _ = std::process::Command::new("xdg-open").arg(url).spawn();
                }
                Task::none()
            }
        }
    }

    fn reload(&mut self) -> Result<(), String> {
        let db = self.db.as_ref().ok_or("База недоступна")?;
        self.providers = db.providers()?;
        self.presets = db.presets()?;
        self.chats = db.chats()?;
        Ok(())
    }

    fn reload_ok(&mut self) {
        if let Err(error) = self.reload() {
            self.error = error;
        }
    }

    fn new_chat(&mut self) -> Task<Message> {
        // Save current composer to active chat before creating new one
        if let Some(chat) = &mut self.active {
            chat.composer = self.composer.clone();
        }
        // Use default system prompt (empty) for new chat, but keep other settings from active chat
        let draft = if let Some(chat) = &self.active {
            NewChat {
                title: "Новый чат".into(),
                provider_id: chat.provider_id,
                model: chat.model.clone(),
                system_prompt: String::new(), // Reset system prompt for new chat
                temperature: chat.temperature,
                top_p: chat.top_p,
                top_p_enabled: chat.top_p_enabled,
                max_tokens: chat.max_tokens,
                stream: chat.stream,
                history_limit: chat.history_limit,
            }
        } else {
            NewChat {
                title: "Новый чат".into(),
                ..NewChat::default()
            }
        };
        let Some(db) = &self.db else {
            return Task::none();
        };
        match db.create_chat(&draft) {
            Ok(id) => {
                self.reload_ok();
                self.open_chat(id)
            }
            Err(error) => {
                self.error = error;
                Task::none()
            }
        }
    }

    fn open_chat(&mut self, id: i64) -> Task<Message> {
        // Already showing this chat - nothing to swap.
        if self.active.as_ref().is_some_and(|chat| chat.id == id) {
            self.screen = Screen::Chat;
            return iced::widget::operation::snap_to_end(CHAT_SCROLL);
        }

        // Stash the current composer on the chat we are leaving, then move that
        // chat into the runtime cache so its drafts and streaming messages stay
        // alive while it is not visible.
        if let Some(chat) = &mut self.active {
            chat.composer = self.composer.clone();
        }
        if let Some(chat) = self.active.take() {
            self.cached.insert(chat.id, chat);
        }

        // Reuse an already-open chat (with its in-flight generation and draft).
        if let Some(chat) = self.cached.remove(&id) {
            let provider_id = chat.provider_id;
            self.composer = chat.composer.clone();
            self.active = Some(chat);
            self.screen = Screen::Chat;
            self.paste = None;
            self.editing = None;
            self.show_exchange = false;
            self.collapse_exchange();
            self.sync_prompt_name();
            self.stick_to_bottom = true;
            self.error.clear();
            let models = provider_id
                .map(|id| self.fetch_models(id))
                .unwrap_or_else(Task::none);
            return Task::batch([
                models,
                iced::widget::operation::snap_to_end(CHAT_SCROLL),
            ]);
        }

        // First time opening this chat in the session - load it from the DB.
        let loaded = self
            .db
            .as_ref()
            .and_then(|db| Some((db.load_chat(id), db.messages(id))));
        let Some((record, messages)) = loaded else {
            self.collapse_exchange();
            self.sync_prompt_name();
            return Task::none();
        };
        match (record, messages) {
            (Ok(Some(record)), Ok(messages)) => {
                let provider_id = record.provider_id;
                let active_chat = ActiveChat::from_parts(record, messages);
                self.composer = active_chat.composer.clone();
                self.active = Some(active_chat);
                self.screen = Screen::Chat;
                self.paste = None;
                self.editing = None;
                self.show_exchange = false;
                self.collapse_exchange();
                self.sync_prompt_name();
                self.stick_to_bottom = true;
                self.error.clear();
                let models = provider_id
                    .map(|id| self.fetch_models(id))
                    .unwrap_or_else(Task::none);
                Task::batch([
                    models,
                    iced::widget::operation::snap_to_end(CHAT_SCROLL),
                ])
            }
            (Ok(None), _) => {
                self.error = "Чат не найден".into();
                self.collapse_exchange();
                self.sync_prompt_name();
                Task::none()
            }
            (Err(error), _) | (_, Err(error)) => {
                self.error = error;
                self.collapse_exchange();
                self.sync_prompt_name();
                Task::none()
            }
        }
    }

    /// Mutable access to any open chat (the visible one or a cached one).
    fn chat_mut(&mut self, chat_id: i64) -> Option<&mut ActiveChat> {
        if let Some(chat) = self.active.as_mut() {
            if chat.id == chat_id {
                return Some(chat);
            }
        }
        self.cached.get_mut(&chat_id)
    }

    fn delete_chat(&mut self, id: i64) -> Task<Message> {
        self.live.remove(&id);
        self.cached.remove(&id);
        if let Some(db) = &self.db {
            if let Err(error) = db.delete_chat(id) {
                self.error = error;
                return Task::none();
            }
        }
        if self.active.as_ref().is_some_and(|chat| chat.id == id) {
            self.active = None;
            self.composer = text_editor::Content::new();
            self.sync_prompt_name();
        }
        self.reload_ok();
        if self.active.is_none() {
            if let Some(id) = self.chats.first().map(|chat| chat.id) {
                return self.open_chat(id);
            }
        }
        Task::none()
    }

    fn import_text(&mut self, text: &str) -> Task<Message> {
        match import::parse_import(text) {
            Ok(imported) => self.import_chat(imported),
            Err(error) => {
                self.error = error;
                Task::none()
            }
        }
    }

    fn import_chat(&mut self, imported: ImportedChat) -> Task<Message> {
        let mut draft = self.draft_from_active(&imported.title);
        draft.system_prompt = imported.system_prompt;
        let messages = imported
            .messages
            .into_iter()
            .map(|message| StoredMessage {
                id: 0,
                role: message.role,
                content: message.content,
                reasoning: message.reasoning,
                model: String::new(),
            })
            .collect::<Vec<_>>();
        let Some(db) = &self.db else {
            return Task::none();
        };
        match db.import_chat(&draft, &messages) {
            Ok(id) => {
                self.paste = None;
                self.reload_ok();
                self.open_chat(id)
            }
            Err(error) => {
                self.error = error;
                Task::none()
            }
        }
    }

    fn draft_from_active(&self, title: &str) -> NewChat {
        if let Some(chat) = &self.active {
            NewChat {
                title: title.into(),
                provider_id: chat.provider_id,
                model: chat.model.clone(),
                system_prompt: chat.system_prompt.text(),
                temperature: chat.temperature,
                top_p: chat.top_p,
                top_p_enabled: chat.top_p_enabled,
                max_tokens: chat.max_tokens,
                stream: chat.stream,
                history_limit: chat.history_limit,
            }
        } else {
            NewChat {
                title: title.into(),
                ..NewChat::default()
            }
        }
    }

    fn send(&mut self) -> Task<Message> {
        let Some(chat) = &self.active else {
            return Task::none();
        };
        let text = chat.composer.text();
        let text = text.trim();
        if text.is_empty() {
            return Task::none();
        }
        let text = text.to_string();
        self.send_text(text, true)
    }

    fn send_quick_phrase(&mut self, phrase: String) -> Task<Message> {
        self.send_text(phrase, false)
    }

    fn send_text(&mut self, text: String, clear_composer: bool) -> Task<Message> {
        let active_chat_id = self.active.as_ref().map(|c| c.id);
        if active_chat_id.is_some_and(|id| self.live.contains_key(&id)) || self.screen != Screen::Chat {
            return Task::none();
        }
        let text = text.trim().to_string();
        if text.is_empty() {
            return Task::none();
        }

        let Some(request) = self.completion_request(|chat| {
            let mut turns = conversation_turns(&chat.messages);
            turns.push(ApiMessage {
                role: "user".into(),
                content: text.clone(),
            });
            turns
        }) else {
            return Task::none();
        };

        let chat_id = request.chat_id;
        let rename = self.active.as_ref().is_some_and(|chat| {
            chat.title == "Новый чат" && !chat.messages.iter().any(|message| message.role == "user")
        });
        let title = import::title_from(&text);

        let Some(db) = &self.db else {
            return Task::none();
        };
        if rename && !title.is_empty() {
            if let Err(error) = db.rename_chat(chat_id, &title) {
                self.error = error;
                return Task::none();
            }
            if let Some(chat) = &mut self.active {
                chat.title = title;
            }
        }
        let user_id = match db.insert_message(chat_id, "user", &text, "") {
            Ok(id) => id,
            Err(error) => {
                self.error = error;
                return Task::none();
            }
        };
        let assistant_id = match db.insert_message(chat_id, "assistant", "", "") {
            Ok(id) => id,
            Err(error) => {
                self.error = error;
                return Task::none();
            }
        };

        if let Some(chat) = &mut self.active {
            chat.messages.push(ui_message(StoredMessage {
                id: user_id,
                role: "user".into(),
                content: text,
                reasoning: String::new(),
                model: String::new(),
            }));
            chat.messages.push(ui_message(StoredMessage {
                id: assistant_id,
                role: "assistant".into(),
                content: String::new(),
                reasoning: String::new(),
                model: String::new(),
            }));
            if clear_composer {
                // Clear the active chat's composer
                chat.composer = text_editor::Content::new();
            }
        }
        if clear_composer {
            // Also clear self.composer for consistency
            self.composer = text_editor::Content::new();
        }
        self.editing = None;
        self.show_exchange = false;
        self.error.clear();
        self.notice.clear();
        self.reload_ok();
        self.begin_live(request.request, chat_id, assistant_id)
    }

    fn retry_last(&mut self) -> Task<Message> {
        let active_chat_id = self.active.as_ref().map(|c| c.id);
        if active_chat_id.is_some_and(|id| self.live.contains_key(&id)) || self.screen != Screen::Chat {
            return Task::none();
        }
        let Some(chat) = &self.active else {
            return Task::none();
        };
        let Some(last) = chat.messages.last() else {
            return Task::none();
        };
        if last.role != "user" {
            return Task::none();
        }

        let Some(request) = self.completion_request(|chat| conversation_turns(&chat.messages))
        else {
            return Task::none();
        };
        let chat_id = request.chat_id;
        let Some(db) = &self.db else {
            return Task::none();
        };
        let assistant_id = match db.insert_message(chat_id, "assistant", "", "") {
            Ok(id) => id,
            Err(error) => {
                self.error = error;
                return Task::none();
            }
        };
        if let Some(chat) = &mut self.active {
            chat.messages.push(ui_message(StoredMessage {
                id: assistant_id,
                role: "assistant".into(),
                content: String::new(),
                reasoning: String::new(),
                model: String::new(),
            }));
        }
        self.editing = None;
        self.show_exchange = false;
        self.error.clear();
        self.notice.clear();
        self.begin_live(request.request, chat_id, assistant_id)
    }

    fn completion_request(
        &mut self,
        turns: impl FnOnce(&ActiveChat) -> Vec<ApiMessage>,
    ) -> Option<PreparedRequest> {
        let Some(chat) = &self.active else {
            self.error = "Сначала создайте чат".into();
            return None;
        };
        if chat.model.trim().is_empty() {
            self.error = "Укажите модель".into();
            return None;
        }
        let Some(provider_id) = chat.provider_id else {
            self.error = "Выберите провайдера".into();
            return None;
        };
        let Some(provider) = self
            .providers
            .iter()
            .find(|provider| provider.id == provider_id)
            .cloned()
        else {
            self.error = "Провайдер не найден".into();
            return None;
        };
        if provider.base_url.trim().is_empty() {
            self.error = "У провайдера пустой адрес".into();
            return None;
        }

        let chat_id = chat.id;
        let history_limit = chat.history_limit.max(1) as usize;
        let mut api_messages = Vec::new();
        let system_prompt = chat.system_prompt.text();
        let system_prompt = system_prompt.trim();
        if !system_prompt.is_empty() {
            api_messages.push(ApiMessage {
                role: "system".into(),
                content: system_prompt.to_string(),
            });
        }
        let turns = turns(chat);
        api_messages.extend(take_recent(turns, history_limit));

        Some(PreparedRequest {
            chat_id,
            request: CompletionRequest {
                base_url: provider.base_url,
                api_key: provider.api_key,
                model: chat.model.trim().to_string(),
                messages: api_messages,
                temperature: chat.temperature,
                top_p: chat.top_p_enabled.then_some(chat.top_p),
                max_tokens: chat.max_tokens,
                stream: chat.stream,
            },
        })
    }

    fn begin_live(
        &mut self,
        request: CompletionRequest,
        chat_id: i64,
        assistant_id: i64,
    ) -> Task<Message> {
        let generation = self.next_generation;
        self.next_generation = self.next_generation.wrapping_add(1);
        let (task, handle) = Task::sip(
            openai::complete(request),
            move |piece| Message::Delta(generation, piece),
            move |result| Message::Done(generation, result),
        )
        .abortable();
        self.live.insert(
            chat_id,
            Live {
                generation,
                chat_id,
                message_id: assistant_id,
                stored_content: String::new(),
                stored_reasoning: String::new(),
                stored_model: String::new(),
                _handle: handle.abort_on_drop(),
            },
        );
        self.stick_to_bottom = true;
        Task::batch([task, iced::widget::operation::snap_to_end(CHAT_SCROLL)])
    }

    fn stop(&mut self) -> Task<Message> {
        let Some(chat_id) = self.active.as_ref().map(|chat| chat.id) else {
            return Task::none();
        };
        let Some(live) = self.live.remove(&chat_id) else {
            return Task::none();
        };
        self.settle_message(chat_id, live.message_id);
        Task::none()
    }

    fn delta(&mut self, generation: u64, piece: Piece) -> Task<Message> {
        // Find the generation by id, not by the currently visible chat: the
        // generation may belong to a chat that is cached in the background.
        let Some((chat_id, message_id)) = self
            .live
            .values()
            .find(|live| live.generation == generation)
            .map(|live| (live.chat_id, live.message_id))
        else {
            return Task::none();
        };

        let mut changed = false;
        if let Some(chat) = self.chat_mut(chat_id) {
            if let Some(message) = chat
                .messages
                .iter_mut()
                .find(|message| message.id == message_id)
            {
                match piece {
                    Piece::Content(text) => {
                        if !text.is_empty() {
                            let starting = message.content.is_empty();
                            message.content.push_str(&text);
                            message.markdown.push_str(&text);
                            if starting && !message.user_toggled {
                                message.thinking_open = false;
                            }
                            changed = true;
                        }
                    }
                    Piece::Reasoning(text) => {
                        if !text.is_empty() {
                            let starting =
                                message.reasoning.is_empty() && message.content.is_empty();
                            message.reasoning.push_str(&text);
                            if starting && !message.user_toggled {
                                message.thinking_open = true;
                            }
                            changed = true;
                        }
                    }
                    Piece::Model(name) => {
                        if !name.is_empty() && message.model != name {
                            message.model = name;
                            changed = true;
                        }
                    }
                }
            }
        }

        // Only auto-scroll when the generating chat is the one on screen.
        let is_active = self.active.as_ref().is_some_and(|chat| chat.id == chat_id);
        if changed && is_active {
            self.scroll_chat_if_sticky()
        } else {
            Task::none()
        }
    }

    fn scroll_chat_if_sticky(&self) -> Task<Message> {
        if self.stick_to_bottom {
            iced::widget::operation::snap_to_end(CHAT_SCROLL)
        } else {
            Task::none()
        }
    }

    fn done(&mut self, generation: u64, result: CallResult) -> Task<Message> {
        // Match the generation by id so completions from background chats are
        // still persisted instead of being dropped.
        let Some(chat_id) = self
            .live
            .values()
            .find(|live| live.generation == generation)
            .map(|live| live.chat_id)
        else {
            return Task::none();
        };
        let Some(live) = self.live.remove(&chat_id) else {
            return Task::none();
        };
        let message_id = live.message_id;

        // Only surface the exchange/error for the chat the user is looking at.
        if self.active.as_ref().is_some_and(|chat| chat.id == chat_id) {
            self.last_exchange = Some(result.exchange);
            self.collapse_exchange();
            if let Some(error) = result.error {
                self.error = error;
                self.show_exchange = true;
            }
        }

        self.settle_message(chat_id, message_id);
        Task::none()
    }

    fn begin_edit(&mut self, id: i64) -> Task<Message> {
        if streaming_message(self) == Some(id) {
            return Task::none();
        }
        let Some(content) = self.active.as_ref().and_then(|chat| {
            chat.messages
                .iter()
                .find(|message| message.id == id)
                .map(|message| message.content.clone())
        }) else {
            return Task::none();
        };
        self.editing = Some(MessageEdit {
            message_id: id,
            draft: text_editor::Content::with_text(&content),
        });
        Task::none()
    }

    fn save_edit(&mut self) -> Task<Message> {
        let Some(edit) = self.editing.take() else {
            return Task::none();
        };
        let mut text = edit.draft.text();
        if text.ends_with('\n') {
            text.pop();
        }
        if let Some(chat) = &mut self.active {
            if let Some(message) = chat
                .messages
                .iter_mut()
                .find(|message| message.id == edit.message_id)
            {
                if message.role == "assistant" {
                    let (content, reasoning) = think::extract(&text);
                    message.content = content;
                    if !reasoning.is_empty() {
                        message.reasoning = reasoning;
                        message.thinking_open = true;
                    }
                } else {
                    message.content = text;
                }
                message.content_view = text_editor::Content::with_text(&message.content);
                message.reasoning_view = text_editor::Content::with_text(&message.reasoning);
                message.markdown = iced::widget::markdown::Content::parse(&message.content);
            }
        }
        if let Some(chat_id) = self.active.as_ref().map(|chat| chat.id) {
            self.persist_message(chat_id, edit.message_id);
        }
        Task::none()
    }

    fn delete_message(&mut self, id: i64) -> Task<Message> {
        if streaming_message(self) == Some(id) {
            return Task::none();
        }
        if self
            .editing
            .as_ref()
            .is_some_and(|edit| edit.message_id == id)
        {
            self.editing = None;
        }
        if let Some(chat) = &mut self.active {
            chat.messages.retain(|message| message.id != id);
        }
        if let Some(db) = &self.db {
            if let Err(error) = db.delete_message(id) {
                self.error = error;
            }
        }
        Task::none()
    }

    fn settle_message(&mut self, chat_id: i64, id: i64) {
        let empty = self
            .chat_mut(chat_id)
            .and_then(|chat| chat.messages.iter().find(|message| message.id == id))
            .map(|message| message.content.is_empty() && message.reasoning.is_empty());
        if empty == Some(true) {
            if let Some(chat) = self.chat_mut(chat_id) {
                chat.messages.retain(|message| message.id != id);
            }
            if let Some(db) = &self.db {
                if let Err(error) = db.delete_message(id) {
                    self.error = error;
                }
            }
            return;
        }
        if let Some(chat) = self.chat_mut(chat_id) {
            if let Some(message) = chat.messages.iter_mut().find(|message| message.id == id) {
                refresh_message_views(message);
            }
        }
        self.persist_message(chat_id, id);
    }

    /// Пока идёт генерация, пишет уже пришедший текст, не дожидаясь Done.
    fn persist_live(&mut self) {
        let ids: Vec<(i64, i64)> = self
            .live
            .values()
            .map(|live| (live.chat_id, live.message_id))
            .collect();
        for (chat_id, message_id) in ids {
            let Some((content, reasoning, model)) = self.chat_mut(chat_id).and_then(|chat| {
                chat.messages
                    .iter()
                    .find(|message| message.id == message_id)
                    .map(|message| {
                        (
                            message.content.clone(),
                            message.reasoning.clone(),
                            message.model.clone(),
                        )
                    })
            }) else {
                continue;
            };
            let unchanged = self.live.get(&chat_id).is_some_and(|live| {
                live.stored_content == content
                    && live.stored_reasoning == reasoning
                    && live.stored_model == model
            });
            if unchanged || (content.is_empty() && reasoning.is_empty() && model.is_empty()) {
                continue;
            }
            self.persist_message(chat_id, message_id);
            if let Some(live) = self.live.get_mut(&chat_id) {
                live.stored_content = content;
                live.stored_reasoning = reasoning;
                live.stored_model = model;
            }
        }
    }

    fn persist_message(&mut self, chat_id: i64, id: i64) {
        let Some((content, reasoning, model)) = self.chat_mut(chat_id).and_then(|chat| {
            chat.messages
                .iter()
                .find(|message| message.id == id)
                .map(|message| {
                    (
                        message.content.clone(),
                        message.reasoning.clone(),
                        message.model.clone(),
                    )
                })
        }) else {
            return;
        };
        if let Some(db) = &self.db {
            if let Err(error) = db.update_message(id, &content, &reasoning, &model) {
                self.error = error;
            }
        }
    }

    fn save_active(&mut self) {
        let Some(chat) = &self.active else {
            return;
        };
        let record = ChatRecord {
            id: chat.id,
            title: chat.title.clone(),
            provider_id: chat.provider_id,
            model: chat.model.clone(),
            system_prompt: chat.system_prompt.text(),
            temperature: chat.temperature,
            top_p: chat.top_p,
            top_p_enabled: chat.top_p_enabled,
            max_tokens: chat.max_tokens,
            stream: chat.stream,
            history_limit: chat.history_limit,
        };
        if let Some(db) = &self.db {
            if let Err(error) = db.update_chat(&record) {
                self.error = error;
            }
        }
    }

    fn save_provider(&mut self) -> Task<Message> {
        let name = self.form.name.trim().to_string();
        let base_url = self.form.base_url.trim().to_string();
        if name.is_empty() {
            self.error = "Введите имя провайдера".into();
            return Task::none();
        }
        if base_url.is_empty() {
            self.error = "Введите адрес".into();
            return Task::none();
        }
        if self
            .providers
            .iter()
            .any(|provider| provider.name == name && Some(provider.id) != self.form.id)
        {
            self.error = "Провайдер с таким именем уже есть".into();
            return Task::none();
        }
        let provider = Provider {
            id: self.form.id.unwrap_or(0),
            name: name.clone(),
            base_url,
            api_key: self.form.api_key.clone(),
        };
        let Some(db) = &self.db else {
            return Task::none();
        };
        match db.save_provider(&provider) {
            Ok(id) => {
                self.form.id = Some(id);
                self.form.name = name;
                self.error.clear();
                self.notice = "Провайдер сохранён".into();
                self.reload_ok();
            }
            Err(error) => self.error = error,
        }
        Task::none()
    }

    fn delete_provider(&mut self) -> Task<Message> {
        let Some(id) = self.form.id else {
            self.form = ProviderForm::default();
            return Task::none();
        };
        if let Some(db) = &self.db {
            if let Err(error) = db.delete_provider(id) {
                self.error = error;
                return Task::none();
            }
        }
        if self
            .active
            .as_ref()
            .is_some_and(|chat| chat.provider_id == Some(id))
        {
            if let Some(chat) = &mut self.active {
                chat.provider_id = None;
            }
            self.models.clear();
            self.save_active();
        }
        self.form = ProviderForm::default();
        self.notice = "Провайдер удалён".into();
        self.reload_ok();
        Task::none()
    }

    fn check_provider(&mut self) -> Task<Message> {
        let url = self.form.base_url.trim().to_string();
        if url.is_empty() {
            self.error = "Введите адрес".into();
            return Task::none();
        }
        let key = self.form.api_key.clone();
        Task::perform(openai::list_models(url, key), Message::ProviderChecked)
    }

    fn pick_provider(&mut self, name: &str) -> Task<Message> {
        let Some(provider) = self
            .providers
            .iter()
            .find(|provider| provider.name == name)
            .cloned()
        else {
            return Task::none();
        };
        if let Some(chat) = &mut self.active {
            chat.provider_id = Some(provider.id);
        }
        self.models.clear();
        self.save_active();
        self.fetch_models(provider.id)
    }

    fn fetch_models(&self, provider_id: i64) -> Task<Message> {
        let Some(provider) = self
            .providers
            .iter()
            .find(|provider| provider.id == provider_id)
        else {
            return Task::none();
        };
        let url = provider.base_url.clone();
        let key = provider.api_key.clone();
        Task::perform(openai::list_models(url, key), move |result| {
            Message::ModelsReady(provider_id, result)
        })
    }

    fn load_preset(&mut self, name: &str) -> Task<Message> {
        let Some(preset) = self.presets.iter().find(|preset| preset.name == name) else {
            return Task::none();
        };
        let body = preset.body.clone();
        if let Some(chat) = &mut self.active {
            chat.system_prompt = text_editor::Content::with_text(&body);
            chat.selected_preset = Some(name.to_string());
        } else {
            return Task::none();
        }
        self.prompt_name = name.to_string();
        self.save_active();
        Task::none()
    }

    fn save_preset(&mut self) -> Task<Message> {
        let name = self.prompt_name.trim().to_string();
        if name.is_empty() {
            self.error = "Введите имя промпта".into();
            return Task::none();
        }
        let Some(body) = self.active.as_ref().map(|chat| chat.system_prompt.text()) else {
            self.error = "Нет открытого чата".into();
            return Task::none();
        };
        let Some(db) = &self.db else {
            return Task::none();
        };
        match db.save_preset(&name, &body) {
            Ok(()) => {
                if let Some(chat) = &mut self.active {
                    chat.selected_preset = Some(name.clone());
                }
                self.prompt_name = name;
                self.error.clear();
                self.notice = "Промпт сохранён".into();
                self.reload_ok();
            }
            Err(error) => self.error = error,
        }
        Task::none()
    }

    fn delete_preset(&mut self) -> Task<Message> {
        let Some(name) = self
            .active
            .as_ref()
            .and_then(|chat| chat.selected_preset.clone())
            .or_else(|| {
                let name = self.prompt_name.trim();
                if name.is_empty() {
                    None
                } else {
                    Some(name.to_string())
                }
            })
        else {
            self.error = "Выберите промпт".into();
            return Task::none();
        };
        let Some(db) = &self.db else {
            return Task::none();
        };
        if let Err(error) = db.delete_preset(&name) {
            self.error = error;
            return Task::none();
        }
        self.forget_preset(&name);
        self.sync_prompt_name();
        self.notice = "Промпт удалён".into();
        self.reload_ok();
        Task::none()
    }

    fn sync_prompt_name(&mut self) {
        self.prompt_name = self
            .active
            .as_ref()
            .and_then(|chat| chat.selected_preset.clone())
            .unwrap_or_default();
    }

    fn forget_preset(&mut self, name: &str) {
        if let Some(chat) = &mut self.active {
            if chat.selected_preset.as_deref() == Some(name) {
                chat.selected_preset = None;
            }
        }
        for chat in self.cached.values_mut() {
            if chat.selected_preset.as_deref() == Some(name) {
                chat.selected_preset = None;
            }
        }
    }

    fn add_quick_phrase(&mut self) {
        let phrase = self.quick_phrase_draft.trim().to_string();
        self.quick_phrase_draft.clear();
        if phrase.is_empty()
            || self
                .quick_phrases
                .iter()
                .any(|existing| existing == &phrase)
        {
            return;
        }
        self.quick_phrases.push(phrase);
        self.save_quick_phrases();
    }

    fn delete_quick_phrase(&mut self, index: usize) {
        if index >= self.quick_phrases.len() {
            return;
        }
        self.quick_phrases.remove(index);
        self.save_quick_phrases();
    }

    fn collapse_exchange(&mut self) {
        self.show_request_body = false;
        self.show_response_body = false;
    }
}

impl ActiveChat {
    fn from_parts(record: ChatRecord, messages: Vec<StoredMessage>) -> Self {
        Self {
            id: record.id,
            title: record.title,
            provider_id: record.provider_id,
            model: record.model,
            system_prompt: text_editor::Content::with_text(&record.system_prompt),
            selected_preset: None,
            temperature: record.temperature,
            top_p: record.top_p,
            top_p_enabled: record.top_p_enabled,
            max_tokens: record.max_tokens,
            max_tokens_text: record
                .max_tokens
                .map(|value| value.to_string())
                .unwrap_or_default(),
            stream: record.stream,
            history_limit: record.history_limit,
            history_limit_text: record.history_limit.to_string(),
            messages: messages.into_iter().map(ui_message).collect(),
            composer: text_editor::Content::new(),
        }
    }
}

struct PreparedRequest {
    chat_id: i64,
    request: CompletionRequest,
}

fn refresh_message_views(message: &mut UiMessage) {
    message.content_view = text_editor::Content::with_text(&message.content);
    message.reasoning_view = text_editor::Content::with_text(&message.reasoning);
}

fn ui_message(message: StoredMessage) -> UiMessage {
    let thinking_open = message.content.is_empty() && !message.reasoning.is_empty();
    UiMessage {
        content_view: text_editor::Content::with_text(&message.content),
        reasoning_view: text_editor::Content::with_text(&message.reasoning),
        markdown: iced::widget::markdown::Content::parse(&message.content),
        id: message.id,
        role: message.role,
        content: message.content,
        reasoning: message.reasoning,
        model: message.model,
        thinking_open,
        user_toggled: false,
        show_raw: false,
    }
}

fn conversation_turns(messages: &[UiMessage]) -> Vec<ApiMessage> {
    messages
        .iter()
        .filter(|message| {
            message.role == "user" || (message.role == "assistant" && !message.content.is_empty())
        })
        .map(|message| ApiMessage {
            role: message.role.clone(),
            content: message.content.clone(),
        })
        .collect()
}

fn take_recent(mut turns: Vec<ApiMessage>, limit: usize) -> Vec<ApiMessage> {
    if turns.len() <= limit {
        return turns;
    }
    turns.drain(0..turns.len() - limit);
    turns
}

fn viewport_at_bottom(viewport: &scrollable::Viewport) -> bool {
    let max_y = (viewport.content_bounds().height - viewport.bounds().height).max(0.0);
    if max_y <= 1.0 {
        return true;
    }
    viewport.absolute_offset().y >= max_y - 24.0
}

fn parse_history_limit(text: &str) -> Result<i64, String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Укажите число сообщений".into());
    }
    let value: i64 = text
        .parse()
        .map_err(|_| "Число сообщений должно быть целым".to_string())?;
    if value <= 0 {
        return Err("Число сообщений должно быть больше нуля".into());
    }
    Ok(value)
}

#[cfg(test)]
mod history_tests {
    use super::{take_recent, ApiMessage};

    #[test]
    fn keeps_only_the_newest_messages() {
        let turns = (1..=5)
            .map(|index| ApiMessage {
                role: "user".into(),
                content: index.to_string(),
            })
            .collect::<Vec<_>>();
        let kept = take_recent(turns, 2);
        assert_eq!(kept.len(), 2);
        assert_eq!(kept[0].content, "4");
        assert_eq!(kept[1].content, "5");
    }
}

#[cfg(test)]
mod persist_tests {
    use super::*;

    #[test]
    fn pulse_saves_partial_reply_before_done() {
        let dir = std::env::temp_dir().join(format!(
            "llgc-partial-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let db = Db::open_path(&dir.join("llgc.db")).unwrap();
        let chat_id = db.create_chat(&NewChat::default()).unwrap();
        let assistant_id = db.insert_message(chat_id, "assistant", "", "").unwrap();
        let record = db.load_chat(chat_id).unwrap().unwrap();
        let stored = db.messages(chat_id).unwrap();

        let mut app = App::empty(None);
        app.db = Some(db);
        app.active = Some(ActiveChat::from_parts(record, stored));
        let (_task, handle) = Task::<Message>::none().abortable();
        app.live.insert(
            chat_id,
            Live {
                generation: 1,
                chat_id,
                message_id: assistant_id,
                stored_content: String::new(),
                stored_reasoning: String::new(),
                stored_model: String::new(),
                _handle: handle.abort_on_drop(),
            },
        );

        app.persist_live();
        let still_empty = app.db.as_ref().unwrap().messages(chat_id).unwrap();
        assert_eq!(still_empty[0].content, "");

        if let Some(message) = app
            .active
            .as_mut()
            .and_then(|chat| chat.messages.iter_mut().find(|message| message.id == assistant_id))
        {
            message.content = "частично".into();
            message.reasoning = "ход".into();
        }
        app.persist_live();

        let saved = app.db.as_ref().unwrap().messages(chat_id).unwrap();
        assert_eq!(saved[0].content, "частично");
        assert_eq!(saved[0].reasoning, "ход");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod quick_phrase_tests {
    use super::*;

    #[test]
    fn trims_deduplicates_and_persists() {
        let dir = std::env::temp_dir().join(format!(
            "llgc-quick-phrases-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let db = Db::open_path(&dir.join("llgc.db")).unwrap();

        let mut app = App::empty(None);
        app.db = Some(db);

        app.quick_phrase_draft = "  Привет  ".into();
        app.add_quick_phrase();
        assert_eq!(app.quick_phrases, vec!["Привет".to_string()]);
        assert!(app.quick_phrase_draft.is_empty());

        app.quick_phrase_draft = "Привет".into();
        app.add_quick_phrase();
        assert_eq!(app.quick_phrases.len(), 1);

        app.quick_phrase_draft = "Как дела?".into();
        app.add_quick_phrase();
        app.delete_quick_phrase(0);

        assert_eq!(app.quick_phrases, vec!["Как дела?".to_string()]);
        assert_eq!(
            app.db.as_ref().unwrap().quick_phrases().unwrap(),
            vec!["Как дела?".to_string()]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

fn parse_max_tokens(text: &str) -> Result<Option<i64>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let value: i64 = text
        .parse()
        .map_err(|_| "max tokens должен быть целым числом".to_string())?;
    if value <= 0 {
        return Err("max tokens должен быть больше нуля".into());
    }
    Ok(Some(value))
}

impl App {
    fn load_appearance(&mut self) {
        let Some(saved) = self.db.as_ref().and_then(|db| db.appearance().ok()) else {
            return;
        };
        self.theme_choice = saved.theme;
        self.font_name = saved.font.trim().to_string();
        self.text_size = saved.text_size;
        self.sidebar_width = saved.sidebar_width;
        self.settings_width = saved.settings_width;
        if !self.font_name.is_empty() && !self.fonts.iter().any(|name| *name == self.font_name) {
            let leaked: &'static str = Box::leak(self.font_name.clone().into_boxed_str());
            self.fonts.push(leaked);
            self.fonts.sort_unstable();
        }
        self.apply_theme();
    }

    fn load_quick_phrases(&mut self) {
        let Some(db) = &self.db else {
            return;
        };
        match db.quick_phrases() {
            Ok(phrases) => self.quick_phrases = phrases,
            Err(error) => self.error = error,
        }
    }

    fn save_quick_phrases(&mut self) {
        if let Some(db) = &self.db {
            if let Err(error) = db.save_quick_phrases(&self.quick_phrases) {
                self.error = error;
            }
        }
    }

    fn apply_theme(&mut self) {
        self.theme = match self.theme_choice.as_str() {
            "light" => crate::theme::light(),
            "dark" => crate::theme::dark(),
            _ => theme_from(self.system_mode),
        };
    }

    fn save_appearance(&mut self) {
        let appearance = Appearance {
            theme: self.theme_choice.clone(),
            font: self.font_name.clone(),
            text_size: self.text_size,
            sidebar_width: self.sidebar_width,
            settings_width: self.settings_width,
        };
        if let Some(db) = &self.db {
            if let Err(error) = db.save_appearance(&appearance) {
                self.error = error;
            }
        }
    }

    fn resize_drag(&mut self, x: f32) {
        let Some(resize) = &self.resizing else {
            return;
        };
        let Some(origin_x) = resize.origin_x else {
            if let Some(resize) = &mut self.resizing {
                resize.origin_x = Some(x);
            }
            return;
        };
        let edge = resize.edge;
        let origin_width = resize.origin_width;
        let delta = x - origin_x;
        match edge {
            PanelEdge::Sidebar => {
                self.sidebar_width = (origin_width + delta).clamp(180.0, 480.0);
            }
            PanelEdge::Settings => {
                self.settings_width = (origin_width - delta).clamp(220.0, 560.0);
            }
        }
    }
}

fn resize_events(
    event: Event,
    _status: iced::event::Status,
    _window: iced::window::Id,
) -> Option<Message> {
    match event {
        Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
            Some(Message::ResizeDrag(position.x))
        }
        Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)) => {
            Some(Message::ResizeEnd)
        }
        _ => None,
    }
}

fn system_fonts() -> Vec<&'static str> {
    let mut names = fc_families(":lang=ru");
    if names.is_empty() {
        names = fc_families("");
        names.retain(|name| usable_family(name));
    }
    names
        .into_iter()
        .map(|name| &*Box::leak(name.into_boxed_str()))
        .collect()
}

fn fc_families(pattern: &str) -> Vec<String> {
    let mut command = std::process::Command::new("fc-list");
    if !pattern.is_empty() {
        command.arg(pattern);
    }
    let output = command
        .args(["--format", "%{family[0]}\n"])
        .output();
    let Ok(output) = output else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut names = BTreeSet::new();
    for line in text.lines() {
        let name = line.trim();
        if !name.is_empty() {
            names.insert(name.to_string());
        }
    }
    names.into_iter().collect()
}

fn usable_family(name: &str) -> bool {
    let lower = name.to_lowercase();
    !lower.contains("emoji")
        && !lower.contains("rotated")
        && !lower.contains("vertical")
        && !lower.contains("icons")
}

pub fn saved_font() -> Font {
    Db::open_default()
        .ok()
        .and_then(|db| db.appearance().ok())
        .map(|appearance| font_from_name(&appearance.font))
        .unwrap_or(Font::DEFAULT)
}

pub fn font_from_name(name: &str) -> Font {
    let name = name.trim();
    if name.is_empty() {
        Font::DEFAULT
    } else {
        Font::with_name(Box::leak(name.to_string().into_boxed_str()))
    }
}

fn normalize_mode(mode: iced::theme::Mode) -> iced::theme::Mode {
    match mode {
        iced::theme::Mode::Dark => iced::theme::Mode::Dark,
        iced::theme::Mode::Light | iced::theme::Mode::None => iced::theme::Mode::Light,
    }
}

fn theme_from(mode: iced::theme::Mode) -> Theme {
    match normalize_mode(mode) {
        iced::theme::Mode::Dark => crate::theme::dark(),
        _ => crate::theme::light(),
    }
}

pub fn streaming_message(app: &App) -> Option<i64> {
    let active_chat_id = app.active.as_ref().map(|c| c.id)?;
    app.live.get(&active_chat_id).map(|live| live.message_id)
}

pub fn is_chat_generating(app: &App, chat_id: i64) -> bool {
    app.live.contains_key(&chat_id)
}

pub fn can_retry_last(app: &App) -> bool {
    let Some(active_chat_id) = app.active.as_ref().map(|c| c.id) else {
        return false;
    };
    !app.live.contains_key(&active_chat_id)
        && app.active.as_ref().is_some_and(|chat| {
            chat.messages
                .last()
                .is_some_and(|message| message.role == "user")
        })
}

fn export_active(app: &mut App) -> Task<Message> {
    let Some(chat) = &app.active else {
        app.error = "Сначала откройте чат".into();
        return Task::none();
    };
    let turns = chat
        .messages
        .iter()
        .filter(|message| message.role == "user" || message.role == "assistant")
        .map(|message| import::ExportTurn {
            role: message.role.clone(),
            content: message.content.clone(),
            reasoning: message.reasoning.clone(),
        })
        .collect::<Vec<_>>();
    let text = import::export_chat(&chat.system_prompt.text(), &turns);
    let title = chat.title.clone();
    app.error.clear();
    Task::perform(save_json(title, text), Message::ExportSaved)
}

fn export_file_name(title: &str) -> String {
    let name: String = title
        .chars()
        .map(|ch| {
            if ch.is_control() || matches!(ch, '/' | '\\' | ':') {
                '_'
            } else {
                ch
            }
        })
        .collect();
    let name = name.trim();
    if name.is_empty() {
        "chat.json".into()
    } else {
        format!("{name}.json")
    }
}

async fn save_json(title: String, text: String) -> Result<bool, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Экспорт чата")
        .set_file_name(export_file_name(&title))
        .add_filter("JSON", &["json"])
        .save_file()
        .await
    else {
        return Ok(false);
    };
    file.write(text.as_bytes())
        .await
        .map(|()| true)
        .map_err(|error| error.to_string())
}

async fn pick_json() -> Result<Option<String>, String> {
    let Some(file) = rfd::AsyncFileDialog::new()
        .set_title("Импорт JSON")
        .add_filter("JSON", &["json"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    let bytes = file.read().await;
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| "Файл не в UTF-8".into())
}

impl App {
    pub fn view(&self) -> Element<'_, Message> {
        crate::ui::view(self)
    }
}
