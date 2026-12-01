use std::cell::Cell;

use iced::alignment::Horizontal;
use iced::keyboard::{self, key};
use iced::widget::{
    button, center, column, container, mouse_area, pick_list, row, rule, scrollable, slider, space,
    text, text_editor, text_input, toggler, tooltip,
};
use iced::{
    Background, Border, Color, Element, Fill, Font, Length, Padding, Theme,
};

use crate::app::{
    can_retry_last, streaming_message, App, Message, PanelEdge, ProviderForm, Screen, UiMessage,
    CHAT_SCROLL, COMPOSER,
};

// Единая сетка отступов и радиусов: интерфейс выглядит собранным и предсказуемым.
const RADIUS_SM: f32 = 8.0;
const RADIUS_MD: f32 = 10.0;
const RADIUS_LG: f32 = 14.0;
const RADIUS_XL: f32 = 18.0;
const THREAD_MAX_WIDTH: f32 = 920.0;
const BUBBLE_MAX_WIDTH: f32 = 700.0;

thread_local! {
    static FACE: Cell<Font> = const { Cell::new(Font::DEFAULT) };
}

fn face() -> Font {
    FACE.get()
}

fn semibold() -> Font {
    Font {
        weight: iced::font::Weight::Semibold,
        ..face()
    }
}

fn bold() -> Font {
    Font {
        weight: iced::font::Weight::Bold,
        ..face()
    }
}

fn label<'a>(content: impl text::IntoFragment<'a>) -> text::Text<'a, Theme> {
    text(content).font(face())
}

pub fn view(app: &App) -> Element<'_, Message> {
    FACE.set(app.ui_font());
    if let Some(error) = &app.startup_error {
        return startup_error(error);
    }

    match app.screen {
        Screen::Chat => chat_screen(app),
        Screen::Providers => providers_screen(app),
        Screen::Settings => appearance_screen(app),
    }
}

fn startup_error(error: &str) -> Element<'_, Message> {
    center(
        container(
            column![
                label("Не удалось открыть хранилище")
                    .size(20)
                    .font(semibold()),
                muted(error),
                muted("Проверьте права на каталог данных и запустите приложение заново."),
            ]
            .spacing(8)
            .max_width(560),
        )
        .padding(24)
        .style(card),
    )
    .padding(24)
    .into()
}

fn chat_screen(app: &App) -> Element<'_, Message> {
    let mut panels: Vec<Element<'_, Message>> = vec![
        sidebar(app),
        resize_handle(PanelEdge::Sidebar),
        conversation(app),
    ];
    if app.show_inspector {
        panels.push(resize_handle(PanelEdge::Settings));
        panels.push(settings(app));
    }
    row(panels).height(Fill).width(Fill).into()
}

fn resize_handle(edge: PanelEdge) -> Element<'static, Message> {
    let line = container(space::horizontal().width(Fill))
        .width(1)
        .height(Fill)
        .style(divider_line);
    mouse_area(
        container(line)
            .width(6)
            .height(Fill)
            .center_x(6)
            .style(resize_rail),
    )
    .interaction(iced::mouse::Interaction::ResizingHorizontally)
    .on_press(Message::ResizeStart(edge))
    .into()
}

fn sidebar(app: &App) -> Element<'_, Message> {
    let brand = row![
        logo_tile("L", 36.0, 17.0),
        column![
            label("llgc").size(17).font(semibold()),
            muted("локальный чат"),
        ]
        .spacing(1),
    ]
    .spacing(10)
    .align_y(iced::Center);

    let new_chat = button(
        row![
            label("+").size(17).font(semibold()),
            label("Новый чат").size(14).font(semibold()),
        ]
        .spacing(8)
        .align_y(iced::Center),
    )
    .on_press(Message::NewChat)
    .width(Fill)
    .padding([10, 14])
    .style(primary_button);

    let import_actions = row![
        button(label("Импорт").size(13))
            .on_press(Message::ImportFile)
            .width(Fill)
            .padding([8, 10])
            .style(secondary_button),
        button(label("Вставить").size(13))
            .on_press(Message::BeginPaste)
            .width(Fill)
            .padding([8, 10])
            .style(secondary_button),
    ]
    .spacing(8);

    let navigation = column![
        nav_button("Провайдеры", Message::ShowProviders, false),
        nav_button("Настройки", Message::ShowSettings, false),
    ]
    .spacing(2);

    let mut chat_items: Vec<Element<'_, Message>> = Vec::new();
    if app.chats.is_empty() {
        chat_items.push(
            container(
                column![
                    muted("Здесь появятся ваши беседы."),
                    muted("Начните с кнопки «Новый чат»."),
                ]
                .spacing(2)
                .padding([10, 8]),
            )
            .width(Fill)
            .into(),
        );
    }

    for chat in &app.chats {
        let active = app.active.as_ref().is_some_and(|open| open.id == chat.id);
        chat_items.push(
            row![
                button(label(&chat.title).size(13).width(Fill))
                    .on_press(Message::OpenChat(chat.id))
                    .width(Fill)
                    .padding([8, 10])
                    .style(move |theme, status| list_item(theme, status, active)),
                tooltip(
                    button(label("×").size(15))
                        .on_press(Message::DeleteChat(chat.id))
                        .padding([6, 8])
                        .style(delete_button),
                    container(label("Удалить чат").size(11))
                        .padding([5, 8])
                        .style(tooltip_bubble),
                    tooltip::Position::Top,
                ),
            ]
            .spacing(2)
            .align_y(iced::Center)
            .into(),
        );
    }

    let chat_list = scrollable(column(chat_items).spacing(2).padding([2, 0]))
        .direction(scroll_direction())
        .style(subtle_scroll)
        .height(Fill);

    container(column![
        container(
            column![brand, new_chat, import_actions, navigation]
                .spacing(10)
                .width(Fill),
        )
        .padding(Padding {
            top: 16.0,
            right: 12.0,
            bottom: 12.0,
            left: 12.0,
        })
        .width(Fill),
        rule::horizontal(1),
        container(
            column![
                row![
                    label("Чаты")
                        .size(11)
                        .font(semibold())
                        .style(caption_style),
                    space::horizontal(),
                    count_badge(app.chats.len()),
                ]
                .align_y(iced::Center),
                chat_list,
            ]
            .spacing(8)
            .width(Fill),
        )
        .padding(Padding {
            top: 12.0,
            right: 8.0,
            bottom: 12.0,
            left: 8.0,
        })
        .width(Fill)
        .height(Fill),
    ])
    .width(Length::Fixed(app.sidebar_width))
    .height(Fill)
    .style(panel)
    .into()
}

fn nav_button<'a>(title: &'a str, message: Message, active: bool) -> Element<'a, Message> {
    button(label(title).size(13))
        .on_press(message)
        .width(Fill)
        .padding([9, 10])
        .style(move |theme, status| nav_item(theme, status, active))
        .into()
}

fn conversation(app: &App) -> Element<'_, Message> {
    let streaming = streaming_message(app);
    let retry_id = can_retry_last(app)
        .then(|| {
            app.active
                .as_ref()
                .and_then(|chat| chat.messages.last().map(|message| message.id))
        })
        .flatten();
    let mut body: Vec<Element<'_, Message>> = Vec::new();

    if let Some(chat) = &app.active {
        for message in &chat.messages {
            let draft = app
                .editing
                .as_ref()
                .and_then(|edit| (edit.message_id == message.id).then_some(&edit.draft));
            body.push(message_view(
                message,
                streaming == Some(message.id),
                draft,
                retry_id == Some(message.id),
                app.pulse,
                &app.theme,
            ));
        }
    }

    let history: Element<'_, Message> = if body.is_empty() {
        container(empty_thread(app.active.is_some()))
            .width(Fill)
            .height(Fill)
            .align_x(Horizontal::Center)
            .align_y(iced::Center)
            .padding(Padding {
                top: 24.0,
                right: 24.0,
                bottom: 32.0,
                left: 24.0,
            })
            .into()
    } else {
        let thread = container(column(body).spacing(18).width(Fill))
            .width(Fill)
            .max_width(THREAD_MAX_WIDTH);
        scrollable(
            container(thread)
                .width(Fill)
                .align_x(Horizontal::Center)
                .padding(Padding {
                    top: 24.0,
                    right: 24.0,
                    bottom: 32.0,
                    left: 24.0,
                }),
        )
        .id(CHAT_SCROLL)
        .on_scroll(Message::ChatScrolled)
        .direction(scroll_direction())
        .style(subtle_scroll)
        .height(Fill)
        .width(Fill)
        .into()
    };

    let mut bottom: Vec<Element<'_, Message>> = Vec::new();
    if let Some(paste) = &app.paste {
        bottom.push(paste_card(paste));
    }
    if !app.error.is_empty() {
        bottom.push(status_banner(&app.error, true));
    } else if !app.notice.is_empty() {
        bottom.push(status_banner(&app.notice, false));
    }
    if app.last_exchange.is_some() {
        let exchange_label = if app.show_exchange {
            "Скрыть журнал"
        } else {
            "Запрос и ответ"
        };
        let mut exchange_row: Vec<Element<'_, Message>> = vec![
            button(label(exchange_label).size(12))
                .on_press(Message::ToggleExchange)
                .padding([6, 10])
                .style(ghost_button)
                .into(),
            space::horizontal().into(),
        ];
        if streaming.is_none() {
            exchange_row.push(muted("Ответ сохранён в чате").into());
        }
        bottom.push(
            row(exchange_row)
                .spacing(8)
                .align_y(iced::Center)
                .into(),
        );
    }
    if app.show_exchange {
        if let Some(exchange) = &app.last_exchange {
            bottom.push(exchange_view(exchange));
        }
    }

    let text = app.composer.text();
    let editor_height = composer_height(&text);
    let can_send = streaming.is_none() && app.active.is_some() && !text.trim().is_empty();
    let action: Element<'_, Message> = if streaming.is_some() {
        button(label("Стоп").size(14))
            .on_press(Message::Stop)
            .padding([10, 18])
            .style(danger_button)
            .into()
    } else if can_send {
        button(label("Отправить").size(14).font(semibold()))
            .on_press(Message::Send)
            .padding([10, 18])
            .style(primary_button)
            .into()
    } else {
        button(label("Отправить").size(14).font(semibold()))
            .padding([10, 18])
            .style(primary_button)
            .into()
    };

    let hint: Element<'_, Message> = if streaming.is_some() {
        row![activity(app.pulse), muted("Ассистент печатает…")]
            .spacing(8)
            .align_y(iced::Center)
            .into()
    } else {
        label("Enter — отправить · Shift+Enter — перенос строки")
            .size(11)
            .style(caption_style)
            .into()
    };

    let editor = text_editor(&app.composer)
        .id(COMPOSER)
        .font(face())
        .placeholder("Напишите сообщение…")
        .on_action(Message::Composer)
        .key_binding(composer_binding)
        .style(composer_editor_style)
        .height(Length::Fixed(editor_height))
        .padding(Padding {
            top: 8.0,
            right: 4.0,
            bottom: 8.0,
            left: 4.0,
        })
        .size(15);

    let composer = container(
        column![
            editor,
            row![hint, space::horizontal(), action]
                .spacing(10)
                .align_y(iced::Center),
        ]
        .spacing(6),
    )
    .padding(10)
    .width(Fill)
    .style(composer_card);

    // Composer всегда последний и вне условных баннеров — иначе при
    // появлении notice/error дерево виджетов сдвигается и focus text_editor
    // начинает мигать/ломаться.
    let bottom_column = if bottom.is_empty() {
        column![composer].spacing(8).width(Fill)
    } else {
        column![column(bottom).spacing(8).width(Fill), composer]
            .spacing(8)
            .width(Fill)
    };

    let bottom_bar = container(
        container(bottom_column)
            .width(Fill)
            .max_width(THREAD_MAX_WIDTH + 40.0),
    )
    .width(Fill)
    .align_x(Horizontal::Center)
    .padding(Padding {
        top: 12.0,
        right: 20.0,
        bottom: 16.0,
        left: 20.0,
    });

    column![
        chat_header(app),
        rule::horizontal(1),
        history,
        rule::horizontal(1),
        bottom_bar,
    ]
    .spacing(0)
    .height(Fill)
    .width(Fill)
    .into()
}

fn chat_header(app: &App) -> Element<'_, Message> {
    let Some(chat) = &app.active else {
        return container(
            column![
                label("llgc").size(19).font(semibold()),
                muted("Выберите чат или создайте новый"),
            ]
            .spacing(3)
            .width(Fill),
        )
        .padding(Padding {
            top: 12.0,
            right: 20.0,
            bottom: 12.0,
            left: 22.0,
        })
        .width(Fill)
        .style(header)
        .into();
    };

    let provider = chat
        .provider_id
        .and_then(|id| {
            app.providers
                .iter()
                .find(|provider| provider.id == id)
                .map(|provider| provider.name.clone())
        })
        .unwrap_or_else(|| "Провайдер не выбран".into());
    let model = if chat.model.trim().is_empty() {
        "Модель не выбрана".to_string()
    } else {
        chat.model.clone()
    };

    container(
        row![
            column![
                label(&chat.title).size(19).font(semibold()),
                row![pill(provider), pill(model)].spacing(6),
            ]
            .spacing(6)
            .width(Fill),
            button(label("Новый чат").size(12))
                .on_press(Message::NewChat)
                .padding([7, 12])
                .style(secondary_button),
            button(label(if app.show_inspector {
                "Скрыть панель"
            } else {
                "Параметры"
            })
            .size(12))
            .on_press(Message::ToggleInspector)
            .padding([7, 12])
            .style(ghost_button),
        ]
        .spacing(8)
        .align_y(iced::Center),
    )
    .padding(Padding {
        top: 12.0,
        right: 20.0,
        bottom: 12.0,
        left: 22.0,
    })
    .width(Fill)
    .style(header)
    .into()
}

fn empty_thread(has_chat: bool) -> Element<'static, Message> {
    if !has_chat {
        return container(
            column![
                logo_tile("L", 52.0, 23.0),
                label("Начните разговор").size(22).font(semibold()),
                muted("Создайте чат и задайте первый вопрос — история сохранится."),
                button(label("Новый чат").size(14).font(semibold()))
                    .on_press(Message::NewChat)
                    .padding([10, 18])
                    .style(primary_button),
            ]
            .spacing(14)
            .align_x(Horizontal::Center),
        )
        .width(Fill)
        .padding([56, 24])
        .align_x(Horizontal::Center)
        .into();
    }

    container(
        column![
            logo_tile("L", 46.0, 20.0),
            label("Чем помочь?").size(22).font(semibold()),
            muted("Начните с подсказки или напишите своё сообщение."),
            column![
                row![
                    suggestion("Объясни простыми словами…"),
                    suggestion("Помоги с кодом…"),
                ]
                .spacing(8),
                row![
                    suggestion("Переведи текст…"),
                    suggestion("Составь план…"),
                ]
                .spacing(8),
            ]
            .spacing(8)
            .align_x(Horizontal::Center),
        ]
        .spacing(14)
        .align_x(Horizontal::Center),
    )
    .width(Fill)
    .padding([56, 24])
    .align_x(Horizontal::Center)
    .into()
}

fn suggestion<'a>(title: &'a str) -> Element<'a, Message> {
    button(label(title).size(12))
        .on_press(Message::FillComposer(title.to_string()))
        .padding([8, 13])
        .style(chip_button)
        .into()
}

fn paste_card(paste: &text_editor::Content) -> Element<'_, Message> {
    container(
        column![
            row![
                label("Импорт из JSON").size(14).font(semibold()),
                space::horizontal(),
                button(label("Отмена").size(12))
                    .on_press(Message::CancelPaste)
                    .padding([5, 8])
                    .style(ghost_button),
            ]
            .align_y(iced::Center),
            muted("Вставьте массив сообщений: роль и содержимое."),
            text_editor(paste)
                .font(face())
                .placeholder("[{\"role\": \"user\", \"content\": \"...\"}]")
                .on_action(Message::Paste)
                .style(editor_style)
                .height(Length::Fixed(132.0))
                .padding(10),
            row![
                button(label("Создать чат").size(13).font(semibold()))
                    .on_press(Message::ConfirmPaste)
                    .padding([8, 14])
                    .style(primary_button),
                button(label("Очистить").size(13))
                    .on_press(Message::BeginPaste)
                    .padding([8, 14])
                    .style(secondary_button),
            ]
            .spacing(8),
        ]
        .spacing(8),
    )
    .padding(12)
    .width(Fill)
    .style(card)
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

fn composer_height(text: &str) -> f32 {
    // Высота должна уверенно вмещать одну строку + padding, иначе text_editor
    // при фокусе начинает скроллить к курсору и дёргать layout.
    let lines = text.lines().count().max(1);
    (64.0 + lines.saturating_sub(1).min(6) as f32 * 22.0).clamp(88.0, 208.0)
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
    let role = if is_user {
        "Вы".to_string()
    } else if message.model.trim().is_empty() {
        "Ассистент".to_string()
    } else {
        format!("Ассистент - {}", message.model.trim())
    };
    let mut head: Vec<Element<'a, Message>> = vec![
        role_dot(is_user).into(),
        label(role).size(12).font(semibold()).style(caption_style).into(),
    ];
    head.push(space::horizontal().into());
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
    } else if message.content.is_empty() && streaming && message.reasoning.is_empty() {
        parts.push(muted("ответ собирается…").into());
    } else if !message.content.is_empty() {
        if is_user {
            parts.push(selectable_message(
                &message.content_view,
                message.id,
                15.0,
                true,
            ));
        } else {
            parts.push(
                iced::widget::markdown::view(message.markdown.items(), markdown_settings(theme))
                    .map(Message::OpenLink),
            );
        }
    }

    let card = container(column(parts).spacing(8).width(Fill))
        .padding(if is_user { 12 } else { 14 })
        .width(Fill)
        .max_width(if is_user {
            BUBBLE_MAX_WIDTH
        } else {
            THREAD_MAX_WIDTH - 80.0
        })
        .style(if is_user { user_bubble } else { card });

    if is_user {
        container(card).width(Fill).align_x(Horizontal::Right).into()
    } else {
        card.into()
    }
}

fn role_dot(is_user: bool) -> Element<'static, Message> {
    container(space::horizontal())
        .width(8)
        .height(8)
        .style(move |theme: &Theme| {
            let palette = theme.extended_palette();
            container::Style {
                background: Some(
                    if is_user {
                        palette.primary.weak.color
                    } else {
                        palette.primary.base.color
                    }
                    .into(),
                ),
                border: Border {
                    radius: 999.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        })
        .into()
}

fn message_actions(id: i64, can_retry: bool) -> Element<'static, Message> {
    let mut actions: Vec<Element<'static, Message>> = Vec::new();
    if can_retry {
        actions.push(
            button(label("Повторить").size(11))
                .on_press(Message::RetryLast)
                .padding([3, 7])
                .style(ghost_button)
                .into(),
        );
    }
    actions.push(
        button(label("Копировать").size(11))
            .on_press(Message::CopyMessage(id))
            .padding([3, 7])
            .style(ghost_button)
            .into(),
    );
    actions.push(
        button(label("Изменить").size(11))
            .on_press(Message::BeginEdit(id))
            .padding([3, 7])
            .style(ghost_button)
            .into(),
    );
    actions.push(
        button(label("Удалить").size(11))
            .on_press(Message::DeleteMessage(id))
            .padding([3, 7])
            .style(ghost_button)
            .into(),
    );
    row(actions).spacing(1).into()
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
        .padding(2)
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
        .size(13)
        .padding(2)
        .style(selectable_style)
        .key_binding(selectable_binding)
        .on_action(move |action| Message::BrowseReasoning(id, action))
        .into()
}

fn markdown_settings(theme: &Theme) -> iced::widget::markdown::Settings {
    let mut settings = iced::widget::markdown::Settings::from(theme);
    let palette = theme.extended_palette();
    settings.style.font = face();
    settings.style.inline_code_padding = Padding {
        top: 1.0,
        right: 4.0,
        bottom: 1.0,
        left: 4.0,
    };
    settings.style.inline_code_highlight.background =
        palette.background.strong.color.into();
    settings.style.inline_code_highlight.border.radius = 6.0.into();
    settings.style.inline_code_color = palette.background.base.text;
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
            .padding(10)
            .style(editor_style),
        row![
            button(label("Сохранить").size(13).font(semibold()))
                .on_press(Message::SaveEdit)
                .padding([7, 13])
                .style(primary_button),
            button(label("Отмена").size(13))
                .on_press(Message::CancelEdit)
                .padding([7, 13])
                .style(ghost_button),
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
        label("●")
            .size(8)
            .style(move |theme: &Theme| {
                let color = theme.extended_palette().primary.strong.color;
                text::Style {
                    color: Some(color.scale_alpha(if on { 1.0 } else { 0.25 })),
                }
            })
            .into()
    }))
    .spacing(4)
    .align_y(iced::Center)
    .into()
}

fn exchange_view(exchange: &crate::openai::Exchange) -> Element<'_, Message> {
    container(
        column![
            row![
                label("Последний запрос").size(13).font(semibold()),
                space::horizontal(),
                pill("журнал"),
            ]
            .align_y(iced::Center),
            muted("То, что отправлено провайдеру, и сырой ответ."),
            scrollable(
                column![
                    label("Запрос").size(11).font(semibold()).style(caption_style),
                    label(&exchange.request)
                        .font(Font::MONOSPACE)
                        .size(11)
                        .width(Fill),
                    space::vertical().height(10),
                    label("Ответ").size(11).font(semibold()).style(caption_style),
                    label(&exchange.response)
                        .font(Font::MONOSPACE)
                        .size(11)
                        .width(Fill),
                ]
                .spacing(4)
                .padding(2),
            )
            .direction(scroll_direction())
            .style(subtle_scroll)
            .height(Length::Fixed(170.0))
            .width(Fill),
        ]
        .spacing(8),
    )
    .padding(12)
    .width(Fill)
    .style(card)
    .into()
}

fn thinking_card(message: &UiMessage, streaming: bool) -> Element<'_, Message> {
    // Пока идёт только reasoning — блок раскрыт; после ответа по умолчанию свёрнут.
    let live = streaming && message.content.is_empty();
    let open = live || message.thinking_open;
    let title = if live {
        "Размышляет…"
    } else if open {
        "Размышление ▾"
    } else {
        "Размышление ▸"
    };
    let header = button(label(title).size(12).font(semibold()))
        .on_press(Message::ToggleThinking(message.id))
        .padding([4, 6])
        .style(ghost_button);

    let mut parts: Vec<Element<'_, Message>> = vec![header.into()];
    if open {
        parts.push(thinking_body(message));
    }

    container(column(parts).spacing(4))
        .width(Fill)
        .padding(10)
        .style(thinking)
        .into()
}

fn thinking_body(message: &UiMessage) -> Element<'_, Message> {
    // Ограничиваем высоту, чтобы длинный reasoning не раздувал окно.
    scrollable(selectable_reasoning(&message.reasoning_view, message.id))
        .direction(scroll_direction())
        .style(subtle_scroll)
        .height(Length::Fixed(220.0))
        .into()
}

fn settings(app: &App) -> Element<'_, Message> {
    let Some(chat) = &app.active else {
        return container(
            column![
                row![
                    label("Параметры").size(14).font(semibold()),
                    space::horizontal(),
                    button(label("×").size(15))
                        .on_press(Message::ToggleInspector)
                        .padding([4, 7])
                        .style(delete_button),
                ]
                .align_y(iced::Center),
                rule::horizontal(1),
                container(
                    column![
                        label("Нет открытого чата").size(15),
                        muted("Создайте чат, чтобы настроить модель, параметры ответа и промпт."),
                    ]
                    .spacing(6),
                )
                .padding(16),
            ]
            .width(Fill),
        )
        .width(Length::Fixed(app.settings_width))
        .height(Fill)
        .style(panel)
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

    let model_section = section(
        "Модель",
        Some("Подключение и модель, которая отвечает в этом чате."),
        vec![
            field(
                "Провайдер",
                pick_list(provider_names, selected_provider, Message::PickProvider)
                    .font(face())
                    .placeholder("Выберите провайдера")
                    .width(Fill)
                    .padding([8, 10])
                    .text_size(13)
                    .style(pick_list_style)
                    .into(),
            ),
            field(
                "Модель",
                text_input("Имя модели", &chat.model)
                    .font(face())
                    .on_input(Message::ModelChanged)
                    .padding([8, 10])
                    .size(13)
                    .style(input_style)
                    .width(Fill)
                    .into(),
            ),
            if app.models.is_empty() {
                muted("Список моделей появится после обновления.").into()
            } else {
                field(
                    "Доступные модели",
                    pick_list(app.models.clone(), Some(chat.model.clone()), Message::PickModel)
                        .font(face())
                        .placeholder("Выберите из списка")
                        .width(Fill)
                        .padding([8, 10])
                        .text_size(13)
                        .style(pick_list_style)
                        .into(),
                )
            },
            button(label("Обновить список моделей").size(12))
                .on_press(Message::RefreshModels)
                .padding([6, 10])
                .style(ghost_button)
                .into(),
        ],
    );

    let temperature = column![
        row![
            label("Температура")
                .size(11)
                .font(semibold())
                .style(caption_style),
            space::horizontal(),
            pill(format!("{:.2}", chat.temperature)),
        ]
        .align_y(iced::Center),
        slider(0.0f32..=2.0, chat.temperature as f32, |value| {
            Message::Temperature(f64::from(value))
        })
        .step(0.01_f32),
    ]
    .spacing(6);

    let top_p = column![
        row![
            label("top_p")
                .size(11)
                .font(semibold())
                .style(caption_style),
            space::horizontal(),
            pill(format!("{:.2}", chat.top_p)),
        ]
        .align_y(iced::Center),
        slider(0.0f32..=1.0, chat.top_p as f32, |value| {
            Message::TopP(f64::from(value))
        })
        .step(0.01_f32),
    ]
    .spacing(6);

    let parameters_section = section(
        "Параметры ответа",
        Some("Тонкая настройка генерации для текущего чата."),
        vec![
            temperature.into(),
            top_p.into(),
            field(
                "max tokens",
                text_input("Пусто — без лимита", &chat.max_tokens_text)
                    .font(face())
                    .on_input(Message::MaxTokens)
                    .padding([8, 10])
                    .size(13)
                    .style(input_style)
                    .width(Fill)
                    .into(),
            ),
            toggler(chat.stream)
                .font(face())
                .label("Потоковый ответ")
                .on_toggle(Message::Stream)
                .into(),
            field(
                "Сообщений в запрос",
                text_input("40", &chat.history_limit_text)
                    .font(face())
                    .on_input(Message::HistoryLimit)
                    .padding([8, 10])
                    .size(13)
                    .style(input_style)
                    .width(Fill)
                    .into(),
            ),
            muted("Считаются с конца истории, без системного промпта.").into(),
        ],
    );

    let prompt_section = section(
        "Системный промпт",
        Some("Задаёт роль и правила ответа для модели."),
        vec![text_editor(&chat.system_prompt)
            .font(face())
            .placeholder("Например: отвечай кратко и по делу.")
            .on_action(Message::SystemPrompt)
            .style(editor_style)
            .height(Length::Fixed(144.0))
            .padding(10)
            .into()],
    );

    let preset_names = app
        .presets
        .iter()
        .map(|preset| preset.name.clone())
        .collect::<Vec<_>>();
    let presets_section = section(
        "Сохранённые промпты",
        Some("Быстро переключайте заготовки для разных задач."),
        vec![
            pick_list(preset_names, app.selected_preset.clone(), Message::PickPreset)
                .font(face())
                .placeholder("Загрузить промпт")
                .width(Fill)
                .padding([8, 10])
                .text_size(13)
                .style(pick_list_style)
                .into(),
            field(
                "Имя промпта",
                text_input("Название заготовки", &app.prompt_name)
                    .font(face())
                    .on_input(Message::PromptName)
                    .padding([8, 10])
                    .size(13)
                    .style(input_style)
                    .width(Fill)
                    .into(),
            ),
            row![
                button(label("Сохранить").size(12))
                    .on_press(Message::SavePreset)
                    .padding([7, 11])
                    .style(secondary_button),
                button(label("Удалить").size(12))
                    .on_press(Message::DeletePreset)
                    .padding([7, 11])
                    .style(ghost_button),
            ]
            .spacing(8)
            .into(),
        ],
    );

    container(column![
        container(
            row![
                label("Параметры").size(14).font(semibold()),
                space::horizontal(),
                button(label("×").size(15))
                    .on_press(Message::ToggleInspector)
                    .padding([4, 7])
                    .style(delete_button),
            ]
            .align_y(iced::Center),
        )
        .padding(Padding {
            top: 12.0,
            right: 14.0,
            bottom: 10.0,
            left: 16.0,
        })
        .width(Fill),
        rule::horizontal(1),
        scrollable(
            column![
                model_section,
                parameters_section,
                prompt_section,
                presets_section,
            ]
            .spacing(12)
            .padding(12)
            .width(Fill),
        )
        .direction(scroll_direction())
        .style(subtle_scroll)
        .height(Fill)
        .width(Fill),
    ]
    .width(Fill))
    .width(Length::Fixed(app.settings_width))
    .height(Fill)
    .style(panel)
    .into()
}

fn appearance_screen(app: &App) -> Element<'_, Message> {
    let themes = [
        ("Системная", app.theme_choice == "system"),
        ("Светлая", app.theme_choice == "light"),
        ("Тёмная", app.theme_choice == "dark"),
    ];
    let theme_picker = row(themes.into_iter().map(|(title, active)| {
        segment(title, active, Message::PickTheme(title.to_string()))
    }))
    .spacing(8);

    let mut fonts = vec!["По умолчанию".to_string()];
    fonts.extend(app.fonts.iter().map(|name| (*name).to_string()));
    let selected_font = if app.font_name.is_empty() {
        "По умолчанию".to_string()
    } else {
        app.font_name.clone()
    };

    let content = column![
        section(
            "Тема",
            Some("Светлая, тёмная или автоматически по настройке системы."),
            vec![theme_picker.into()],
        ),
        section(
            "Шрифт",
            Some("Выберите семейство и комфортный размер текста."),
            vec![
                field(
                    "Семейство",
                    pick_list(fonts, Some(selected_font), Message::PickFont)
                        .font(face())
                        .width(Fill)
                        .padding([8, 10])
                        .text_size(13)
                        .style(pick_list_style)
                        .into(),
                ),
                column![
                    row![
                        label("Размер")
                            .size(11)
                            .font(semibold())
                            .style(caption_style),
                        space::horizontal(),
                        pill(format!("{} px", app.text_size as u8)),
                    ]
                    .align_y(iced::Center),
                    slider(12.0f32..=24.0, app.text_size, Message::TextSize).step(1.0_f32),
                ]
                .spacing(6)
                .into(),
            ],
        ),
        section(
            "Предпросмотр",
            None,
            vec![
                column![
                    label("Съешь ещё этих мягких французских булок, да выпей чаю.")
                        .size(16),
                    muted("Так будет выглядеть основной текст в сообщениях и полях."),
                ]
                .spacing(6)
                .into(),
            ],
        ),
        section(
            "О приложении",
            None,
            vec![
                row![
                    label("llgc").size(15).font(semibold()),
                    space::horizontal(),
                    pill("0.1.0"),
                ]
                .align_y(iced::Center)
                .into(),
                muted("Linux-клиент чатов к OpenAI-совместимым API. Данные хранятся локально.")
                    .into(),
            ],
        ),
    ]
    .spacing(12)
    .width(Fill)
    .max_width(700.0);

    column![
        page_header(
            "Оформление",
            "Настройте внешний вид под себя",
            Some(
                button(label("← К чатам").size(12))
                    .on_press(Message::ShowChat)
                    .padding([7, 11])
                    .style(secondary_button)
                    .into(),
            ),
        ),
        rule::horizontal(1),
        scrollable(
            container(content)
                .width(Fill)
                .align_x(Horizontal::Center)
                .padding(Padding {
                    top: 24.0,
                    right: 24.0,
                    bottom: 32.0,
                    left: 24.0,
                }),
        )
        .direction(scroll_direction())
        .style(subtle_scroll)
        .height(Fill),
    ]
    .height(Fill)
    .width(Fill)
    .into()
}

fn providers_screen(app: &App) -> Element<'_, Message> {
    let mut list: Vec<Element<'_, Message>> = vec![
        button(label("+ Новый провайдер").size(13).font(semibold()))
            .on_press(Message::NewProvider)
            .width(Fill)
            .padding([9, 12])
            .style(primary_button)
            .into(),
    ];
    if app.providers.is_empty() {
        list.push(
            container(
                column![
                    muted("Провайдеров пока нет."),
                    muted("Добавьте адрес и токен — список моделей подтянется сам."),
                ]
                .spacing(4),
            )
            .padding([10, 8])
            .into(),
        );
    }
    for provider in &app.providers {
        let selected = app.form.id == Some(provider.id);
        list.push(
            button(
                column![
                    label(&provider.name).size(13).font(semibold()).width(Fill),
                    muted(&provider.base_url),
                ]
                .spacing(3)
                .width(Fill),
            )
            .on_press(Message::SelectProvider(provider.id))
            .width(Fill)
            .padding([9, 11])
            .style(move |theme, status| list_item(theme, status, selected))
            .into(),
        );
    }

    column![
        page_header(
            "Провайдеры",
            "Подключения к OpenAI-совместимым API",
            Some(
                button(label("← К чатам").size(12))
                    .on_press(Message::ShowChat)
                    .padding([7, 11])
                    .style(secondary_button)
                    .into(),
            ),
        ),
        rule::horizontal(1),
        row![
            container(
                column![
                    scrollable(column(list).spacing(4).padding(12).width(Fill))
                        .direction(scroll_direction())
                        .style(subtle_scroll)
                        .height(Fill)
                        .width(Fill),
                ]
                .height(Fill)
                .width(Fill),
            )
            .width(300)
            .height(Fill)
            .style(panel),
            rule::vertical(1),
            scrollable(
                container(provider_form(&app.form, &app.error, &app.notice))
                    .width(Fill)
                    .align_x(Horizontal::Center)
                    .padding(Padding {
                        top: 24.0,
                        right: 24.0,
                        bottom: 32.0,
                        left: 24.0,
                    }),
            )
            .direction(scroll_direction())
            .style(subtle_scroll)
            .height(Fill)
            .width(Fill),
        ]
        .height(Fill)
        .width(Fill),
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
    let heading = if form.id.is_some() {
        "Редактирование провайдера"
    } else {
        "Новый провайдер"
    };

    let mut content: Vec<Element<'a, Message>> = vec![
        column![
            label(heading).size(21).font(semibold()),
            muted("Сервер должен поддерживать OpenAI-совместимый API и эндпоинт /models."),
        ]
        .spacing(5)
        .into(),
        section(
            "Подключение",
            None,
            vec![
                field(
                    "Имя",
                    text_input("Например, «Локальный»", &form.name)
                        .font(face())
                        .on_input(Message::FormName)
                        .padding([8, 10])
                        .size(13)
                        .style(input_style)
                        .width(Fill)
                        .into(),
                ),
                field(
                    "Адрес",
                    text_input("http://localhost:1234/v1", &form.base_url)
                        .font(face())
                        .on_input(Message::FormUrl)
                        .padding([8, 10])
                        .size(13)
                        .style(input_style)
                        .width(Fill)
                        .into(),
                ),
                field(
                    "Токен",
                    text_input("Необязательно для локального сервера", &form.api_key)
                        .font(face())
                        .on_input(Message::FormKey)
                        .secure(true)
                        .padding([8, 10])
                        .size(13)
                        .style(input_style)
                        .width(Fill)
                        .into(),
                ),
            ],
        ),
    ];

    if !error.is_empty() {
        content.push(status_banner(error, true));
    } else if !notice.is_empty() {
        content.push(status_banner(notice, false));
    }

    content.push(
        row![
            button(label("Сохранить").size(13).font(semibold()))
                .on_press(Message::SaveProvider)
                .padding([9, 16])
                .style(primary_button),
            button(label("Проверить").size(13))
                .on_press(Message::CheckProvider)
                .padding([9, 16])
                .style(secondary_button),
            space::horizontal(),
            button(label("Удалить").size(12))
                .on_press(Message::DeleteProvider)
                .padding([9, 12])
                .style(ghost_button),
        ]
        .spacing(8)
        .align_y(iced::Center)
        .into(),
    );

    column(content)
        .spacing(14)
        .padding(4)
        .width(Fill)
        .max_width(620.0)
        .into()
}

fn page_header<'a>(
    title: &'a str,
    subtitle: &'a str,
    action: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut content: Vec<Element<'a, Message>> = vec![column![
        label(title).size(22).font(semibold()),
        muted(subtitle),
    ]
    .spacing(3)
    .width(Fill)
    .into()];
    if let Some(action) = action {
        content.push(action);
    }

    container(
        row(content)
            .spacing(16)
            .align_y(iced::Center)
            .width(Fill),
    )
    .padding(Padding {
        top: 18.0,
        right: 24.0,
        bottom: 18.0,
        left: 24.0,
    })
        .width(Fill)
        .style(header)
        .into()
}

fn section<'a>(
    title: &'a str,
    hint: Option<&'a str>,
    children: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut items: Vec<Element<'a, Message>> = vec![label(title)
        .size(13)
        .font(semibold())
        .into()];
    if let Some(hint) = hint {
        items.push(muted(hint).into());
    }
    items.extend(children);

    container(column(items).spacing(8).width(Fill))
        .padding(14)
        .width(Fill)
        .style(card)
        .into()
}

fn field<'a>(name: &'a str, control: Element<'a, Message>) -> Element<'a, Message> {
    column![
        label(name).size(11).font(semibold()).style(caption_style),
        control,
    ]
    .spacing(5)
    .width(Fill)
    .into()
}

fn segment<'a>(title: &'a str, active: bool, message: Message) -> Element<'a, Message> {
    button(label(title).size(12))
        .on_press(message)
        .width(Fill)
        .padding([8, 10])
        .style(move |theme, status| segment_style(theme, status, active))
        .into()
}

fn status_banner<'a>(value: &'a str, danger: bool) -> Element<'a, Message> {
    let icon = if danger { "!" } else { "✓" };
    container(
        row![
            label(icon)
                .size(13)
                .font(bold())
                .style(move |theme: &Theme| {
                    let palette = theme.extended_palette();
                    text::Style {
                        color: Some(if danger {
                            palette.danger.strong.color
                        } else {
                            palette.success.strong.color
                        }),
                    }
                }),
            label(value)
                .size(13)
                .style(|theme: &Theme| text::Style {
                    color: Some(theme.extended_palette().background.base.text),
                })
                .width(Fill),
        ]
        .spacing(8)
        .align_y(iced::Center),
    )
    .padding([10, 12])
    .width(Fill)
    .style(move |theme| banner_style(theme, danger))
    .into()
}

fn muted(value: &str) -> text::Text<'_, Theme> {
    label(value).size(12).style(caption_style)
}

fn caption_style(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(
            theme
                .extended_palette()
                .background
                .base
                .text
                .scale_alpha(0.66),
        ),
    }
}

fn logo_tile<'a>(mark: &'a str, size: f32, font_size: f32) -> Element<'a, Message> {
    container(
        label(mark)
            .size(font_size)
            .font(bold())
            .style(|theme: &Theme| text::Style {
                color: Some(theme.extended_palette().primary.base.text),
            }),
    )
    .width(size)
    .height(size)
    .center_x(size)
    .center_y(size)
    .style(logo)
    .into()
}

fn pill(value: impl Into<String>) -> Element<'static, Message> {
    let value = value.into();
    container(
        label(value)
            .size(11)
            .font(semibold())
            .style(accent_text),
    )
    .padding([3, 8])
    .style(accent_badge)
    .into()
}

fn count_badge(count: usize) -> Element<'static, Message> {
    container(
        label(count.to_string())
            .size(10)
            .font(semibold())
            .style(caption_style),
    )
    .padding([2, 7])
    .style(neutral_badge)
    .into()
}

fn scroll_direction() -> scrollable::Direction {
    scrollable::Direction::Vertical(
        scrollable::Scrollbar::new()
            .width(8.0)
            .margin(2.0)
            .scroller_width(6.0),
    )
}

// ---------------------------------------------------------------------------
// Стили
// ---------------------------------------------------------------------------

fn primary_button(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = button::primary(theme, status);
    style.border.radius = RADIUS_MD.into();
    style
}

fn secondary_button(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let text = palette.background.base.text;
    match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(palette.background.base.color)),
            text_color: text,
            border: Border {
                radius: RADIUS_MD.into(),
                width: 1.0,
                color: palette.background.strong.color,
            },
            ..button::Style::default()
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(palette.background.weak.color)),
            text_color: text,
            border: Border {
                radius: RADIUS_MD.into(),
                width: 1.0,
                color: palette.primary.base.color,
            },
            ..button::Style::default()
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(palette.background.neutral.color)),
            text_color: text,
            border: Border {
                radius: RADIUS_MD.into(),
                width: 1.0,
                color: palette.primary.base.color,
            },
            ..button::Style::default()
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(
                palette.background.base.color.scale_alpha(0.5),
            )),
            text_color: text.scale_alpha(0.45),
            border: Border {
                radius: RADIUS_MD.into(),
                width: 1.0,
                color: palette.background.strong.color.scale_alpha(0.5),
            },
            ..button::Style::default()
        },
    }
}

fn ghost_button(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let text = palette.background.base.text;
    match status {
        button::Status::Active => button::Style {
            background: None,
            text_color: text,
            border: Border {
                radius: RADIUS_SM.into(),
                ..Default::default()
            },
            ..button::Style::default()
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(palette.background.weak.color)),
            text_color: text,
            border: Border {
                radius: RADIUS_SM.into(),
                ..Default::default()
            },
            ..button::Style::default()
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(palette.background.neutral.color)),
            text_color: text,
            border: Border {
                radius: RADIUS_SM.into(),
                ..Default::default()
            },
            ..button::Style::default()
        },
        button::Status::Disabled => button::Style {
            background: None,
            text_color: text.scale_alpha(0.4),
            border: Border {
                radius: RADIUS_SM.into(),
                ..Default::default()
            },
            ..button::Style::default()
        },
    }
}

fn danger_button(theme: &Theme, status: button::Status) -> button::Style {
    let mut style = button::danger(theme, status);
    style.border.radius = RADIUS_MD.into();
    style
}

fn delete_button(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    match status {
        button::Status::Active => button::Style {
            background: None,
            text_color: palette.background.base.text.scale_alpha(0.5),
            border: Border {
                radius: RADIUS_SM.into(),
                ..Default::default()
            },
            ..button::Style::default()
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(palette.danger.weak.color)),
            text_color: palette.background.base.text,
            border: Border {
                radius: RADIUS_SM.into(),
                ..Default::default()
            },
            ..button::Style::default()
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(palette.danger.weak.color)),
            text_color: palette.background.base.text,
            border: Border {
                radius: RADIUS_SM.into(),
                ..Default::default()
            },
            ..button::Style::default()
        },
        button::Status::Disabled => button::Style {
            background: None,
            text_color: palette.background.base.text.scale_alpha(0.25),
            border: Border {
                radius: RADIUS_SM.into(),
                ..Default::default()
            },
            ..button::Style::default()
        },
    }
}

fn chip_button(theme: &Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let text = palette.background.base.text;
    match status {
        button::Status::Active => button::Style {
            background: Some(Background::Color(palette.background.base.color)),
            text_color: text,
            border: Border {
                radius: 999.0.into(),
                width: 1.0,
                color: palette.background.strong.color,
            },
            ..button::Style::default()
        },
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(palette.primary.weak.color)),
            text_color: palette.primary.weak.text,
            border: Border {
                radius: 999.0.into(),
                width: 1.0,
                color: palette.primary.base.color,
            },
            ..button::Style::default()
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(palette.primary.weak.color)),
            text_color: palette.primary.weak.text,
            border: Border {
                radius: 999.0.into(),
                width: 1.0,
                color: palette.primary.strong.color,
            },
            ..button::Style::default()
        },
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(palette.background.base.color)),
            text_color: text.scale_alpha(0.4),
            border: Border {
                radius: 999.0.into(),
                width: 1.0,
                color: palette.background.strong.color,
            },
            ..button::Style::default()
        },
    }
}

fn nav_item(theme: &Theme, status: button::Status, active: bool) -> button::Style {
    let palette = theme.extended_palette();
    let (background, text) = if active {
        (
            Some(Background::Color(palette.primary.weak.color)),
            palette.primary.weak.text,
        )
    } else {
        (None, palette.background.base.text)
    };

    match status {
        button::Status::Hovered if !active => button::Style {
            background: Some(Background::Color(palette.background.neutral.color)),
            text_color: text,
            border: Border {
                radius: RADIUS_MD.into(),
                ..Default::default()
            },
            ..button::Style::default()
        },
        button::Status::Pressed if !active => button::Style {
            background: Some(Background::Color(palette.background.strong.color)),
            text_color: text,
            border: Border {
                radius: RADIUS_MD.into(),
                ..Default::default()
            },
            ..button::Style::default()
        },
        _ => button::Style {
            background,
            text_color: text,
            border: Border {
                radius: RADIUS_MD.into(),
                ..Default::default()
            },
            ..button::Style::default()
        },
    }
}

fn list_item(theme: &Theme, status: button::Status, active: bool) -> button::Style {
    let palette = theme.extended_palette();
    let base = if active {
        button::Style {
            background: Some(Background::Color(palette.primary.weak.color)),
            text_color: palette.background.base.text,
            border: Border {
                radius: RADIUS_MD.into(),
                width: 1.0,
                color: palette.primary.weak.color,
            },
            ..button::Style::default()
        }
    } else {
        button::Style {
            background: Some(Background::Color(Color::TRANSPARENT)),
            text_color: palette.background.base.text,
            border: Border {
                radius: RADIUS_MD.into(),
                width: 1.0,
                color: Color::TRANSPARENT,
            },
            ..button::Style::default()
        }
    };

    match status {
        button::Status::Hovered => button::Style {
            background: Some(Background::Color(palette.background.neutral.color)),
            border: Border {
                color: palette.background.strong.color,
                ..base.border
            },
            ..base
        },
        button::Status::Pressed => button::Style {
            background: Some(Background::Color(palette.background.strong.color)),
            ..base
        },
        _ => base,
    }
}

fn segment_style(theme: &Theme, status: button::Status, active: bool) -> button::Style {
    if active {
        let mut style = button::primary(theme, status);
        style.border.radius = RADIUS_MD.into();
        style
    } else {
        secondary_button(theme, status)
    }
}

fn tooltip_bubble(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.stronger.color.into()),
        text_color: Some(palette.background.stronger.text),
        border: Border {
            radius: RADIUS_SM.into(),
            width: 1.0,
            color: palette.background.strongest.color,
        },
        ..Default::default()
    }
}

fn panel(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(theme.extended_palette().background.weak.color.into()),
        ..Default::default()
    }
}

fn header(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(theme.extended_palette().background.base.color.into()),
        ..Default::default()
    }
}

fn divider_line(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(theme.extended_palette().background.strong.color.into()),
        ..Default::default()
    }
}

fn resize_rail(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Color::TRANSPARENT.into()),
        ..Default::default()
    }
}

fn logo(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.primary.base.color.into()),
        border: Border {
            radius: RADIUS_LG.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn card(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    let background = if palette.is_dark {
        palette.background.strong.color
    } else {
        palette.background.base.color
    };
    container::Style {
        background: Some(background.into()),
        border: Border {
            radius: RADIUS_LG.into(),
            width: 1.0,
            color: palette.background.strong.color,
        },
        ..Default::default()
    }
}

fn user_bubble(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.primary.weak.color.into()),
        text_color: Some(palette.primary.weak.text),
        border: Border {
            radius: RADIUS_XL.into(),
            width: 1.0,
            color: palette.primary.base.color.scale_alpha(0.18),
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
            radius: RADIUS_MD.into(),
            width: 1.0,
            color: palette.primary.weak.color,
        },
        ..Default::default()
    }
}

fn composer_card(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    let background = if palette.is_dark {
        palette.background.strong.color
    } else {
        palette.background.base.color
    };
    // Без shadow: на tiny-skia/Wayland мигание курсора рядом с тенью
    // даёт повреждённые damage-регионы и «ломает» окно.
    container::Style {
        background: Some(background.into()),
        border: Border {
            radius: RADIUS_XL.into(),
            width: 1.0,
            color: if palette.is_dark {
                palette.background.stronger.color
            } else {
                palette.background.strong.color
            },
        },
        ..Default::default()
    }
}

fn accent_badge(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.primary.weak.color.into()),
        border: Border {
            radius: 999.0.into(),
            width: 1.0,
            color: palette.primary.base.color.scale_alpha(0.22),
        },
        ..Default::default()
    }
}

fn neutral_badge(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.neutral.color.into()),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn accent_text(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(theme.extended_palette().primary.weak.text),
    }
}

fn banner_style(theme: &Theme, danger: bool) -> container::Style {
    let palette = theme.extended_palette();
    let accent = if danger {
        palette.danger.base.color
    } else {
        palette.success.base.color
    };
    let amount = if palette.is_dark { 0.16 } else { 0.10 };
    let background = blend(palette.background.base.color, accent, amount);
    container::Style {
        background: Some(background.into()),
        border: Border {
            radius: RADIUS_MD.into(),
            width: 1.0,
            color: accent.scale_alpha(0.28),
        },
        ..Default::default()
    }
}

/// Смешивает два цвета: `amount` — доля `to` в результате.
fn blend(from: Color, to: Color, amount: f32) -> Color {
    let t = amount.clamp(0.0, 1.0);
    Color {
        r: from.r + (to.r - from.r) * t,
        g: from.g + (to.g - from.g) * t,
        b: from.b + (to.b - from.b) * t,
        a: from.a + (to.a - from.a) * t,
    }
}

fn input_style(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let palette = theme.extended_palette();
    let mut style = text_input::default(theme, status);
    style.background = palette.background.base.color.into();
    style.border.radius = RADIUS_MD.into();
    style.border.color = match status {
        text_input::Status::Hovered => palette.background.base.text.scale_alpha(0.35),
        text_input::Status::Focused { .. } => palette.primary.base.color,
        _ => palette.background.strong.color,
    };
    style
}

fn pick_list_style(theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let palette = theme.extended_palette();
    let mut style = pick_list::default(theme, status);
    style.background = palette.background.base.color.into();
    style.border.radius = RADIUS_MD.into();
    style
}

fn editor_style(theme: &Theme, status: text_editor::Status) -> text_editor::Style {
    let palette = theme.extended_palette();
    let mut style = text_editor::default(theme, status);
    style.background = palette.background.base.color.into();
    style.border.radius = RADIUS_MD.into();
    style
}

fn composer_editor_style(theme: &Theme, status: text_editor::Status) -> text_editor::Style {
    let palette = theme.extended_palette();
    let mut style = text_editor::default(theme, status);
    style.background = Background::Color(Color::TRANSPARENT);
    style.border = Border::default();
    style.placeholder = palette.background.base.text.scale_alpha(0.45);
    style.value = palette.background.base.text;
    style.selection = palette.primary.weak.color;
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
    style.selection = palette.primary.base.color;
    style
}

fn subtle_scroll(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let palette = theme.extended_palette();
    let mut style = scrollable::default(theme, status);
    style.vertical_rail.background = None;
    style.vertical_rail.border = Border::default();
    style.vertical_rail.scroller.background = palette
        .background
        .strongest
        .color
        .scale_alpha(0.55)
        .into();
    style.vertical_rail.scroller.border = Border {
        radius: 999.0.into(),
        ..Default::default()
    };
    style
}
