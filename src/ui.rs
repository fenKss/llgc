use std::cell::Cell;

use iced::alignment::Horizontal;
use iced::keyboard::{self, key};
use iced::widget::{
    button, center, column, container, mouse_area, pick_list, row, rule, scrollable, slider, space,
    text, text_editor, text_input, toggler,
};
use iced::{Background, Border, Color, Element, Fill, Font, Length, Padding, Theme};

use crate::app::{
    can_retry_last, streaming_message, App, Message, PanelEdge, ProviderForm, Screen, UiMessage,
    CHAT_SCROLL,
};

thread_local! {
    static FACE: Cell<Font> = const { Cell::new(Font::DEFAULT) };
}

fn face() -> Font {
    FACE.get()
}

fn label<'a>(content: impl text::IntoFragment<'a>) -> text::Text<'a, Theme> {
    text(content).font(face())
}

pub fn view(app: &App) -> Element<'_, Message> {
    FACE.set(app.ui_font());
    if let Some(error) = &app.startup_error {
        return center(label(error).size(20)).padding(24).into();
    }

    match app.screen {
        Screen::Chat => chat_screen(app),
        Screen::Providers => providers_screen(app),
        Screen::Settings => appearance_screen(app),
    }
}

fn chat_screen(app: &App) -> Element<'_, Message> {
    row![
        sidebar(app),
        resize_handle(PanelEdge::Sidebar),
        conversation(app),
        resize_handle(PanelEdge::Settings),
        settings(app),
    ]
    .height(Fill)
    .width(Fill)
    .into()
}

fn resize_handle(edge: PanelEdge) -> Element<'static, Message> {
    mouse_area(
        container(space::horizontal().width(Fill))
            .width(6)
            .height(Fill)
            .style(resize_rail),
    )
    .interaction(iced::mouse::Interaction::ResizingHorizontally)
    .on_press(Message::ResizeStart(edge))
    .into()
}

fn sidebar(app: &App) -> Element<'_, Message> {
    let mut items: Vec<Element<'_, Message>> = vec![
        button(label("Новый чат").width(Fill))
            .on_press(Message::NewChat)
            .width(Fill)
            .padding(10)
            .style(rounded_primary)
            .into(),
        row![
            button(label("Импорт").width(Fill))
                .on_press(Message::ImportFile)
                .width(Fill)
                .padding(8)
                .style(rounded_secondary),
            button(label("Вставить").width(Fill))
                .on_press(Message::BeginPaste)
                .width(Fill)
                .padding(8)
                .style(rounded_secondary),
        ]
        .spacing(8)
        .into(),
        button(label("Провайдеры").width(Fill))
            .on_press(Message::ShowProviders)
            .width(Fill)
            .padding(8)
            .style(button::text)
            .into(),
        button(label("Настройки").width(Fill))
            .on_press(Message::ShowSettings)
            .width(Fill)
            .padding(8)
            .style(button::text)
            .into(),
        space::vertical().height(8).into(),
        muted("Чаты").into(),
    ];

    if app.chats.is_empty() {
        items.push(muted("Пока нет ни одного").into());
    }

    for chat in &app.chats {
        let active = app.active.as_ref().is_some_and(|open| open.id == chat.id);
        items.push(
            row![
                button(label(&chat.title).size(14))
                    .on_press(Message::OpenChat(chat.id))
                    .width(Fill)
                    .padding([8, 10])
                    .style(if active { rounded_primary } else { rounded_quiet }),
                button(label("×").size(14))
                    .on_press(Message::DeleteChat(chat.id))
                    .padding([8, 8])
                    .style(button::text),
            ]
            .spacing(2)
            .align_y(iced::Center)
            .into(),
        );
    }

    container(scrollable(column(items).spacing(8).padding(16)).height(Fill))
        .width(Length::Fixed(app.sidebar_width))
        .height(Fill)
        .style(panel)
        .into()
}

fn conversation(app: &App) -> Element<'_, Message> {
    let streaming = streaming_message(app);
    let retry_id = can_retry_last(app)
        .then(|| app.active.as_ref().and_then(|chat| chat.messages.last().map(|message| message.id)))
        .flatten();
    let mut body: Vec<Element<'_, Message>> = Vec::new();

    if let Some(chat) = &app.active {
        if chat.messages.is_empty() {
            body.push(empty_thread("Напишите первое сообщение"));
        }
        for message in &chat.messages {
            let draft = app.editing.as_ref().and_then(|edit| {
                (edit.message_id == message.id).then_some(&edit.draft)
            });
            body.push(message_view(
                message,
                streaming == Some(message.id),
                draft,
                retry_id == Some(message.id),
                app.pulse,
                &app.theme,
            ));
        }
    } else {
        body.push(empty_thread("Создайте чат слева"));
    }

    let history = scrollable(column(body).spacing(16).padding(20))
        .id(CHAT_SCROLL)
        .on_scroll(Message::ChatScrolled)
        .height(Fill)
        .width(Fill);

    let mut bottom: Vec<Element<'_, Message>> = Vec::new();
    if let Some(paste) = &app.paste {
        bottom.push(label("Вставьте JSON массива сообщений").size(14).into());
        bottom.push(
            text_editor(paste)
                .font(face())
                .placeholder("[{\"role\": \"user\", \"content\": \"...\"}]")
                .on_action(Message::Paste)
                .height(Length::Fixed(140.0))
                .padding(8)
                .into(),
        );
        bottom.push(
            row![
                button(label("Создать чат"))
                    .on_press(Message::ConfirmPaste)
                    .padding(10),
                button(label("Отмена"))
                    .on_press(Message::CancelPaste)
                    .padding(10)
                    .style(button::text),
            ]
            .spacing(8)
            .into(),
        );
    }
    if !app.error.is_empty() {
        bottom.push(status_text(&app.error, true));
    } else if !app.notice.is_empty() {
        bottom.push(status_text(&app.notice, false));
    }
    if streaming.is_some() {
        bottom.push(
            row![activity(app.pulse), muted("идёт ответ")]
                .spacing(8)
                .align_y(iced::Center)
                .into(),
        );
    }
    if app.last_exchange.is_some() {
        let exchange_label = if app.show_exchange {
            "Скрыть запрос"
        } else {
            "Запрос и ответ"
        };
        bottom.push(
            button(label(exchange_label).size(13))
                .on_press(Message::ToggleExchange)
                .padding([4, 8])
                .style(button::text)
                .into(),
        );
    }
    if app.show_exchange {
        if let Some(exchange) = &app.last_exchange {
            bottom.push(exchange_view(exchange));
        }
    }

    let editor = text_editor(&app.composer)
        .font(face())
        .placeholder("Сообщение")
        .on_action(Message::Composer)
        .key_binding(composer_binding)
        .style(composer_style)
        .height(Length::Fixed(96.0))
        .padding(12)
        .size(16);
    let action = if streaming.is_some() {
        button(label("Стоп"))
            .on_press(Message::Stop)
            .padding([12, 16])
            .style(rounded_danger)
    } else {
        button(label("Отправить"))
            .on_press(Message::Send)
            .padding([12, 16])
            .style(rounded_primary)
    };
    bottom.push(row![editor, action].spacing(10).align_y(iced::Bottom).into());
    bottom.push(muted("Enter отправляет, Shift+Enter переносит строку").into());

    column![
        history,
        rule::horizontal(1),
        column(bottom).spacing(8).padding(Padding {
            top: 12.0,
            right: 20.0,
            bottom: 16.0,
            left: 20.0,
        })
    ]
        .spacing(0)
        .height(Fill)
        .width(Fill)
        .into()
}

fn composer_binding(press: text_editor::KeyPress) -> Option<text_editor::Binding<Message>> {
    let plain_enter = press.key == keyboard::Key::Named(key::Named::Enter)
        && !press.modifiers.shift()
        && !press.modifiers.control()
        && !press.modifiers.alt()
        && !press.modifiers.command();
    if plain_enter && matches!(press.status, text_editor::Status::Focused { .. }) {
        return Some(text_editor::Binding::Custom(Message::Send));
    }
    text_editor::Binding::from_key_press(press)
}

fn message_view<'a>(
    message: &'a UiMessage,
    streaming: bool,
    draft: Option<&'a text_editor::Content>,
    can_retry: bool,
    pulse: u8,
    theme: &Theme,
) -> Element<'a, Message> {
    let is_user = message.role == "user";
    let role = if is_user { "Вы" } else { "Ассистент" };
    let mut head: Vec<Element<'a, Message>> = vec![muted(role).into(), space::horizontal().into()];
    if streaming {
        head.push(activity(pulse));
    } else if draft.is_none() {
        head.push(message_actions(message.id, can_retry));
    }

    let mut parts: Vec<Element<'a, Message>> =
        vec![row(head).spacing(8).align_y(iced::Center).width(Fill).into()];

    if !is_user && !message.reasoning.is_empty() {
        parts.push(thinking_card(message, streaming));
    }

    if let Some(draft) = draft {
        parts.push(draft_editor(draft));
    } else if message.content.is_empty() && streaming {
        parts.push(muted("ответ собирается").into());
    } else if !message.content.is_empty() {
        if is_user {
            parts.push(selectable_message(
                &message.content_view,
                message.id,
                16.0,
                true,
            ));
        } else {
            parts.push(
                iced::widget::markdown::view(
                    message.markdown.items(),
                    markdown_settings(theme),
                )
                .map(Message::OpenLink),
            );
        }
    }

    let card = container(column(parts).spacing(8).width(Fill))
        .padding(14)
        .width(Fill)
        .max_width(if is_user { 680 } else { 760 })
        .style(if is_user { user_bubble } else { assistant_card });

    if is_user {
        container(card).width(Fill).align_x(Horizontal::Right).into()
    } else {
        card.into()
    }
}

fn message_actions(id: i64, can_retry: bool) -> Element<'static, Message> {
    let mut actions: Vec<Element<'static, Message>> = Vec::new();
    if can_retry {
        actions.push(
            button(label("Повторить").size(12))
                .on_press(Message::RetryLast)
                .padding([2, 6])
                .style(button::text)
                .into(),
        );
    }
    actions.push(
        button(label("Копировать").size(12))
            .on_press(Message::CopyMessage(id))
            .padding([2, 6])
            .style(button::text)
            .into(),
    );
    actions.push(
        button(label("Изменить").size(12))
            .on_press(Message::BeginEdit(id))
            .padding([2, 6])
            .style(button::text)
            .into(),
    );
    actions.push(
        button(label("Удалить").size(12))
            .on_press(Message::DeleteMessage(id))
            .padding([2, 6])
            .style(button::text)
            .into(),
    );
    row(actions).spacing(2).into()
}

fn selectable_message<'a>(
    content: &'a text_editor::Content,
    id: i64,
    size: f32,
    user_bubble: bool,
) -> Element<'a, Message> {
    let style = if user_bubble {
        selectable_user_style
    } else {
        selectable_style
    };
    text_editor(content)
        .id(iced::widget::Id::from(format!("message-{id}")))
        .font(face())
        .size(size)
        .padding(4)
        .style(style)
        .key_binding(selectable_binding)
        .on_action(move |action| Message::BrowseMessage(id, action))
        .into()
}

fn selectable_reasoning<'a>(
    content: &'a text_editor::Content,
    id: i64,
) -> Element<'a, Message> {
    text_editor(content)
        .id(iced::widget::Id::from(format!("reasoning-{id}")))
        .font(face())
        .size(14)
        .padding(4)
        .style(selectable_style)
        .key_binding(selectable_binding)
        .on_action(move |action| Message::BrowseReasoning(id, action))
        .into()
}

fn markdown_settings(theme: &Theme) -> iced::widget::markdown::Settings {
    let mut settings = iced::widget::markdown::Settings::from(theme);
    settings.style.font = face();
    settings
}

fn selectable_binding(press: text_editor::KeyPress) -> Option<text_editor::Binding<Message>> {
    match text_editor::Binding::from_key_press(press)? {
        binding @ (text_editor::Binding::Copy
        | text_editor::Binding::Move(_)
        | text_editor::Binding::Select(_)
        | text_editor::Binding::SelectWord
        | text_editor::Binding::SelectLine
        | text_editor::Binding::SelectAll
        | text_editor::Binding::Unfocus) => Some(binding),
        _ => None,
    }
}

fn draft_editor(draft: &text_editor::Content) -> Element<'_, Message> {
    column![
        text_editor(draft)
            .font(face())
            .on_action(Message::Edit)
            .height(Length::Fixed(120.0))
            .padding(8),
        row![
            button(label("Сохранить"))
                .on_press(Message::SaveEdit)
                .padding([6, 12])
                .style(rounded_primary),
            button(label("Отмена"))
                .on_press(Message::CancelEdit)
                .padding([6, 12])
                .style(button::text),
        ]
        .spacing(8)
    ]
    .spacing(8)
    .into()
}

fn activity(pulse: u8) -> Element<'static, Message> {
    let step = pulse % 3;
    row((0..3).map(move |index| {
        let on = index == step;
        label("●").size(9).style(move |theme: &Theme| {
            let color = theme.extended_palette().primary.strong.color;
            text::Style {
                color: Some(color.scale_alpha(if on { 1.0 } else { 0.28 })),
            }
        }).into()
    }))
    .spacing(4)
    .align_y(iced::Center)
    .into()
}

fn exchange_view(exchange: &crate::openai::Exchange) -> Element<'_, Message> {
    scrollable(
        column![
            label("Запрос").size(13),
            label(&exchange.request)
                .font(Font::MONOSPACE)
                .size(12)
                .width(Fill),
            space::vertical().height(8),
            label("Ответ").size(13),
            label(&exchange.response)
                .font(Font::MONOSPACE)
                .size(12)
                .width(Fill),
        ]
        .spacing(4)
        .padding(4),
    )
    .height(Length::Fixed(180.0))
    .width(Fill)
    .into()
}

fn thinking_card(message: &UiMessage, streaming: bool) -> Element<'_, Message> {
    let title = if streaming && message.content.is_empty() {
        "Размышляет"
    } else {
        "Размышление"
    };
    let header = button(label(title).size(13))
        .on_press(Message::ToggleThinking(message.id))
        .padding([4, 8])
        .style(button::text);
    let body = thinking_body(message);
    container(column![header, body].spacing(4))
        .width(Fill)
        .padding(8)
        .style(thinking)
        .into()
}

fn thinking_body(message: &UiMessage) -> Element<'_, Message> {
    let body = selectable_reasoning(&message.reasoning_view, message.id);
    if message.thinking_open {
        body
    } else {
        scrollable(body).height(Length::Fixed(160.0)).into()
    }
}

fn settings(app: &App) -> Element<'_, Message> {
    let Some(chat) = &app.active else {
        return container(label("Нет открытого чата").size(16))
            .width(Length::Fixed(app.settings_width))
            .height(Fill)
            .padding(16)
            .into();
    };

    let provider_names = app
        .providers
        .iter()
        .map(|provider| provider.name.clone())
        .collect::<Vec<_>>();
    let selected_provider = chat.provider_id.and_then(|id| {
        app.providers
            .iter()
            .find(|provider| provider.id == id)
            .map(|provider| provider.name.clone())
    });

    let mut fields: Vec<Element<'_, Message>> = vec![
        label("Провайдер").size(13).into(),
        pick_list(provider_names, selected_provider, Message::PickProvider)
            .font(face())
            .placeholder("Выберите")
            .width(Fill)
            .into(),
        label("Модель").size(13).into(),
        text_input("имя модели", &chat.model)
            .font(face())
            .on_input(Message::ModelChanged)
            .padding(8)
            .width(Fill)
            .into(),
    ];
    if !app.models.is_empty() {
        fields.push(
            pick_list(app.models.clone(), Some(chat.model.clone()), Message::PickModel)
                .font(face())
                .placeholder("Список моделей")
                .width(Fill)
                .into(),
        );
    }
    fields.push(
        button(label("Обновить модели"))
            .on_press(Message::RefreshModels)
            .padding(8)
            .style(button::text)
            .into(),
    );
    fields.push(label("Системный промпт").size(13).into());
    fields.push(
        text_editor(&chat.system_prompt)
            .font(face())
            .placeholder("Как модели отвечать")
            .on_action(Message::SystemPrompt)
            .height(Length::Fixed(140.0))
            .padding(8)
            .into(),
    );
    fields.push(label("Сохранённые промпты").size(13).into());
    let preset_names = app
        .presets
        .iter()
        .map(|preset| preset.name.clone())
        .collect::<Vec<_>>();
    fields.push(
        pick_list(preset_names, app.selected_preset.clone(), Message::PickPreset)
            .font(face())
            .placeholder("Загрузить")
            .width(Fill)
            .into(),
    );
    fields.push(
        text_input("Имя промпта", &app.prompt_name)
            .font(face())
            .on_input(Message::PromptName)
            .padding(8)
            .into(),
    );
    fields.push(
        row![
            button(label("Сохранить"))
                .on_press(Message::SavePreset)
                .padding(8),
            button(label("Удалить"))
                .on_press(Message::DeletePreset)
                .padding(8)
                .style(button::text),
        ]
        .spacing(8)
        .into(),
    );
    fields.push(label(format!("Температура {:.2}", chat.temperature)).size(13).into());
    fields.push(
        slider(0.0f32..=2.0, chat.temperature as f32, |value| {
            Message::Temperature(f64::from(value))
        })
        .step(0.01_f32)
        .into(),
    );
    fields.push(label(format!("top_p {:.2}", chat.top_p)).size(13).into());
    fields.push(
        slider(0.0f32..=1.0, chat.top_p as f32, |value| {
            Message::TopP(f64::from(value))
        })
        .step(0.01_f32)
        .into(),
    );
    fields.push(label("max tokens").size(13).into());
    fields.push(
        text_input("пусто — без лимита", &chat.max_tokens_text)
            .font(face())
            .on_input(Message::MaxTokens)
            .padding(8)
            .into(),
    );
    fields.push(
        toggler(chat.stream)
            .font(face())
            .label("Поток")
            .on_toggle(Message::Stream)
            .into(),
    );
    fields.push(label("Сообщений в запрос").size(13).into());
    fields.push(
        text_input("40", &chat.history_limit_text)
            .font(face())
            .on_input(Message::HistoryLimit)
            .padding(8)
            .into(),
    );
    fields.push(muted("Считаются с конца истории, без системного промпта").into());

    container(scrollable(column(fields).spacing(10).padding(16)).height(Fill))
        .width(Length::Fixed(app.settings_width))
        .height(Fill)
        .style(panel)
        .into()
}

fn appearance_screen(app: &App) -> Element<'_, Message> {
    let theme = match app.theme_choice.as_str() {
        "light" => "Светлая",
        "dark" => "Тёмная",
        _ => "Как в системе",
    };
    let themes = ["Как в системе", "Светлая", "Тёмная"]
        .map(str::to_string)
        .to_vec();
    let mut fonts = vec!["По умолчанию".to_string()];
    fonts.extend(app.fonts.iter().map(|name| (*name).to_string()));
    let selected_font = if app.font_name.is_empty() {
        "По умолчанию".to_string()
    } else {
        app.font_name.clone()
    };

    let form = column![
        button(label("К чатам"))
            .on_press(Message::ShowChat)
            .padding([8, 10])
            .style(button::text),
        label("Настройки").size(26),
        muted("Шрифт, размер и тема запоминаются"),
        space::vertical().height(12),
        label("Тема").size(14),
        pick_list(themes, Some(theme.to_string()), Message::PickTheme)
            .width(Fill)
            .font(face()),
        label("Шрифт").size(14),
        pick_list(fonts, Some(selected_font), Message::PickFont)
            .width(Fill)
            .font(face()),
        label(format!("Размер {}", app.text_size as u8)).size(14),
        slider(12.0f32..=24.0, app.text_size, Message::TextSize).step(1.0_f32),
        space::vertical().height(8),
        container(
            column![
                label("Съешь ещё этих мягких французских булок, да выпей чаю.").size(16),
                muted("Образец. Размер меняет весь интерфейс"),
            ]
            .spacing(6),
        )
        .padding(16)
        .width(Fill)
        .style(assistant_card),
    ]
    .spacing(10)
    .padding(Padding {
        top: 8.0,
        right: 8.0,
        bottom: 28.0,
        left: 8.0,
    })
    .width(Length::Fixed(520.0));

    container(scrollable(form).height(Fill))
        .width(Fill)
        .height(Fill)
        .align_x(Horizontal::Center)
        .padding(Padding {
            top: 28.0,
            right: 24.0,
            bottom: 24.0,
            left: 24.0,
        })
        .into()
}

fn providers_screen(app: &App) -> Element<'_, Message> {
    let mut list: Vec<Element<'_, Message>> = vec![
        button(label("К чатам"))
            .on_press(Message::ShowChat)
            .padding(10)
            .style(button::text)
            .into(),
        button(label("Новый провайдер"))
            .on_press(Message::NewProvider)
            .padding(10)
            .into(),
    ];
    for provider in &app.providers {
        let selected = app.form.id == Some(provider.id);
        let style = if selected { button::primary } else { button::text };
        list.push(
            button(label(&provider.name).size(14))
                .on_press(Message::SelectProvider(provider.id))
                .width(Fill)
                .padding(10)
                .style(style)
                .into(),
        );
    }

    let form = provider_form(&app.form, &app.error, &app.notice);
    row![
        container(scrollable(column(list).spacing(8).padding(12)).height(Fill))
            .width(260)
            .height(Fill)
            .style(panel),
        rule::vertical(1),
        scrollable(form).height(Fill).width(Fill),
    ]
    .height(Fill)
    .width(Fill)
    .into()
}

fn provider_form<'a>(
    form: &'a ProviderForm,
    error: &'a str,
    notice: &'a str,
) -> Element<'a, Message> {
    let mut fields: Vec<Element<'a, Message>> = vec![
        label("Провайдер").size(22).into(),
        label("Имя").size(13).into(),
        text_input("Локальный", &form.name)
            .font(face())
            .on_input(Message::FormName)
            .padding(8)
            .into(),
        label("Адрес").size(13).into(),
        text_input("http://localhost:1234/v1", &form.base_url)
            .font(face())
            .on_input(Message::FormUrl)
            .padding(8)
            .into(),
        label("Токен").size(13).into(),
        text_input("необязательно для локального сервера", &form.api_key)
            .font(face())
            .on_input(Message::FormKey)
            .secure(true)
            .padding(8)
            .into(),
        row![
            button(label("Сохранить"))
                .on_press(Message::SaveProvider)
                .padding(10),
            button(label("Проверить"))
                .on_press(Message::CheckProvider)
                .padding(10)
                .style(button::secondary),
            button(label("Удалить"))
                .on_press(Message::DeleteProvider)
                .padding(10)
                .style(button::text),
        ]
        .spacing(8)
        .into(),
    ];
    if !error.is_empty() {
        fields.push(status_text(error, true));
    } else if !notice.is_empty() {
        fields.push(status_text(notice, false));
    }
    column(fields).spacing(8).padding(20).max_width(560).into()
}

fn status_text(value: &str, danger: bool) -> Element<'_, Message> {
    label(value).size(14).style(move |theme: &Theme| text::Style {
        color: Some(if danger {
            theme.extended_palette().danger.base.color
        } else {
            theme.extended_palette().primary.base.color
        }),
    }).into()
}

fn empty_thread<'a>(caption: &'a str) -> Element<'a, Message> {
    container(
        column![label("Пустой чат").size(22), muted(caption)]
            .spacing(6)
            .align_x(Horizontal::Center),
    )
    .width(Fill)
    .padding([48, 0])
    .align_x(Horizontal::Center)
    .into()
}

fn muted(value: &str) -> text::Text<'_, Theme> {
    label(value).size(12).style(|theme: &Theme| text::Style {
        color: Some(theme.extended_palette().background.base.text.scale_alpha(0.62)),
    })
}

fn composer_style(theme: &Theme, status: text_editor::Status) -> text_editor::Style {
    let mut style = text_editor::default(theme, status);
    style.border.radius = 12.0.into();
    style
}

fn selectable_style(theme: &Theme, status: text_editor::Status) -> text_editor::Style {
    let palette = theme.extended_palette();
    let mut style = text_editor::default(theme, status);
    style.background = Background::Color(Color::TRANSPARENT);
    style.border = Border {
        color: Color::TRANSPARENT,
        width: 0.0,
        radius: 0.0.into(),
    };
    style.value = palette.background.base.text;
    style.selection = palette.primary.strong.color;
    style
}

fn selectable_user_style(theme: &Theme, status: text_editor::Status) -> text_editor::Style {
    let palette = theme.extended_palette();
    let mut style = selectable_style(theme, status);
    style.value = palette.primary.weak.text;
    // Фон пузыря = primary.weak, поэтому выделение берём контрастнее
    style.selection = palette.primary.base.color;
    style
}

fn rounded_primary(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = button::primary(theme, status);
    style.border.radius = 10.0.into();
    style
}

fn rounded_secondary(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = button::secondary(theme, status);
    style.border.radius = 10.0.into();
    style
}

fn rounded_danger(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = button::danger(theme, status);
    style.border.radius = 10.0.into();
    style
}

fn rounded_quiet(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = button::text(theme, status);
    style.border.radius = 10.0.into();
    if matches!(status, button::Status::Hovered) {
        let palette = theme.extended_palette();
        style.background = Some(palette.background.strong.color.into());
    }
    style
}

fn panel(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(theme.extended_palette().background.weak.color.into()),
        ..Default::default()
    }
}

fn resize_rail(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(theme.extended_palette().background.strong.color.into()),
        ..Default::default()
    }
}

fn user_bubble(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.primary.weak.color.into()),
        text_color: Some(palette.primary.weak.text),
        border: Border {
            radius: 16.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn assistant_card(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.weak.color.into()),
        border: Border {
            radius: 16.0.into(),
            width: 1.0,
            color: palette.background.strong.color,
        },
        ..Default::default()
    }
}

fn thinking(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.weak.color.into()),
        text_color: Some(palette.background.weak.text),
        border: Border {
            radius: 12.0.into(),
            width: 3.0,
            color: palette.primary.weak.color,
        },
        ..Default::default()
    }
}
