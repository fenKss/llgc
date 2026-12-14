use std::cell::Cell;

use iced::alignment::{Alignment, Horizontal};
use iced::keyboard::{self, key};
use iced::widget::{
    button, column, container, mouse_area, pick_list, row, rule, scrollable, slider, space, text,
    text_editor, text_input, toggler, tooltip,
};
use iced::{
    Background, Border, Color, Element, Fill, Font, Length, Padding, Theme,
};
use iced_selection::markdown::view as markdown_view;

use crate::app::{
    can_retry_last, is_chat_generating, streaming_message, App, Message, PanelEdge, ProviderForm,
    Screen, UiMessage, CHAT_SCROLL, CHAT_TITLE, COMPOSER,
};

// --- Геометрия ---
const RADIUS_SM: f32 = 8.0;
const RADIUS_MD: f32 = 10.0;
const RADIUS_LG: f32 = 14.0;
const RADIUS_XL: f32 = 18.0;
const SIDEBAR_WIDTH: f32 = 248.0;
const THREAD_MAX_WIDTH: f32 = 760.0;
const BUBBLE_MAX_WIDTH: f32 = 532.0; // ~70% от 760

// --- Цвета из llgc-ui-mockup.html ---
const BG: Color = Color::from_rgb8(0x17, 0x17, 0x1d);   // --bg
const PANEL: Color = Color::from_rgb8(0x1d, 0x1d, 0x25); // --panel
const CARD: Color = Color::from_rgb8(0x23, 0x23, 0x2d);  // --card
const FIELD: Color = Color::from_rgb8(0x14, 0x14, 0x1a); // --field
const LINE: Color = Color::from_rgb8(0x2f, 0x2f, 0x3b);  // --line
const TEXT: Color = Color::from_rgb8(0xec, 0xec, 0xf3);  // --text
const MUTED: Color = Color::from_rgb8(0xa4, 0xa4, 0xb8); // --muted
const ACCENT: Color = Color::from_rgb8(0x7c, 0x6c, 0xf0); // --accent
const ACCENT_2: Color = Color::from_rgb8(0x9a, 0x8d, 0xff); // --accent-2
const USER_BG: Color = Color::from_rgb8(0x2c, 0x2a, 0x4a); // --user
const USER_BORDER: Color = Color::from_rgb8(0x3d, 0x38, 0x73);
const AI_BG: Color = Color::from_rgb8(0x23, 0x23, 0x2d);   // --ai
const DANGER: Color = Color::from_rgb8(0xf0, 0x64, 0x6a);  // --danger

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

fn muted(value: &str) -> text::Text<'_, Theme> {
    label(value).size(12).color(MUTED)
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
    container(
        container(
            column![
                label("Не удалось открыть хранилище")
                    .size(20)
                    .font(semibold())
                    .color(TEXT),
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
    .center_x(Fill)
    .center_y(Fill)
    .width(Fill)
    .height(Fill)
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
            label("llgc").size(15).font(semibold()).color(TEXT),
            muted("локальный чат"),
        ]
        .spacing(1),
    ]
    .spacing(10)
    .align_y(iced::Center);

    let new_chat = button(
        row![
            label("+").size(17).font(semibold()).color(TEXT),
            label("Новый чат").size(14).font(semibold()).color(TEXT),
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
        button(label("Экспорт").size(13))
            .on_press(Message::ExportChat)
            .width(Fill)
            .padding([8, 10])
            .style(secondary_button),
    ]
    .spacing(8)
    .align_y(iced::Center);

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
        let is_generating = is_chat_generating(app, chat.id);

        let title_content: Element<'_, Message> = if is_generating {
            row![
                label(&chat.title).size(13).width(Fill),
                generating_indicator(app.pulse),
            ]
            .spacing(8)
            .align_y(iced::Center)
            .into()
        } else {
            label(&chat.title).size(13).width(Fill).into()
        };

        chat_items.push(
            row![
                button(title_content)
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
            top: 14.0,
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
                        .color(MUTED),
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
    .width(Length::Fixed(SIDEBAR_WIDTH))
    .height(Fill)
    .style(panel)
    .into()
}

fn nav_button<'a>(title: &'a str, message: Message, active: bool) -> Element<'a, Message> {
    button(label(title).size(13).color(TEXT))
        .on_press(message)
        .width(Fill)
        .padding([9, 10])
        .style(move |theme, status| nav_item(theme, status, active))
        .into()
}

fn conversation(app: &App) -> Element<'_, Message> {
    let streaming = streaming_message(app);
    let is_active_generating = streaming.is_some();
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
        let request_open = app.show_request_body;
        let response_open = app.show_response_body;
        if let Some(exchange) = &app.last_exchange {
            bottom.push(exchange_view(exchange, request_open, response_open));
        }
    }

    let text = app.composer.text();
    let editor_height = composer_height(&text);
    let can_send = !is_active_generating && app.active.is_some() && !text.trim().is_empty();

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

    let action: Element<'_, Message> = if is_active_generating {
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

    let hint: Element<'_, Message> = if is_active_generating {
        row![activity(app.pulse), muted("Ассистент печатает…")]
            .spacing(8)
            .align_y(iced::Center)
            .into()
    } else {
        label("Enter — отправить · Shift+Enter — перенос строки")
            .size(11)
            .color(MUTED)
            .into()
    };

    let composer_row = row![editor, action]
        .spacing(10)
        .align_y(iced::Center)
        .width(Fill);

    let meta_row = row![hint, space::horizontal().width(Fill)]
        .spacing(10)
        .align_y(iced::Center)
        .width(Fill);

    let mut composer_items: Vec<Element<'_, Message>> = vec![composer_row.into()];
    if app.active.is_some() && !app.quick_phrases.is_empty() {
        composer_items.push(quick_phrase_chips(app));
    }
    composer_items.push(meta_row.into());

    let composer = container(column(composer_items).spacing(6))
        .padding(10)
        .width(Fill)
        .style(composer_card);

    // Composer всегда последний — иначе при появлении notice/error дерево
    // виджетов сдвигается и focus text_editor начинает мигать.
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
                label("llgc").size(18).font(semibold()).color(TEXT),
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

    let title_section: Element<'_, Message> = match &app.chat_title {
        Some(draft) => {
            let title_input: Element<'_, Message> = text_input("Название чата", draft)
                .id(CHAT_TITLE)
                .font(face())
                .on_input(Message::ChatTitle)
                .on_submit(Message::SaveChatTitle)
                .padding([8, 10])
                .size(17)
                .style(input_style)
                .width(Fill)
                .into();
            column![
                title_input,
                row![
                    button(label("Сохранить").size(12))
                        .on_press(Message::SaveChatTitle)
                        .padding([6, 12])
                        .style(primary_button),
                    button(label("Отмена").size(12))
                        .on_press(Message::CancelChatTitle)
                        .padding([6, 12])
                        .style(ghost_button),
                ]
                .spacing(8),
            ]
            .spacing(6)
            .width(Fill)
            .into()
        }
        None => column![
            row![
                label(&chat.title).size(18).font(semibold()).color(TEXT),
                button(label("✏").size(16))
                    .on_press(Message::EditChatTitle)
                    .padding([2, 8])
                    .style(ghost_button),
            ]
            .spacing(4)
            .align_y(iced::Center),
            row![pill(provider), pill(model)].spacing(6),
        ]
        .spacing(6)
        .width(Fill)
        .into(),
    };

    container(
        row![
            title_section,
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
                label("Начните разговор").size(22).font(semibold()).color(TEXT),
                muted("Создайте чат и задайте первый вопрос — история сохранится."),
                button(label("Новый чат").size(14).font(semibold()).color(TEXT))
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
            label("Чем помочь?").size(22).font(semibold()).color(TEXT),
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
    button(label(title).size(12).color(TEXT))
        .on_press(Message::FillComposer(title.to_string()))
        .padding([8, 13])
        .style(chip_button)
        .into()
}

fn quick_phrase_chips(app: &App) -> Element<'_, Message> {
    row(app.quick_phrases.iter().map(|phrase| {
        button(label(phrase.as_str()).size(12).color(TEXT))
            .on_press(Message::SendQuickPhrase(phrase.clone()))
            .padding([6, 11])
            .style(chip_button)
            .into()
    }))
    .spacing(6)
    .width(Fill)
    .wrap()
    .into()
}

fn paste_card(paste: &text_editor::Content) -> Element<'_, Message> {
    container(
        column![
            row![
                label("Импорт из JSON").size(14).font(semibold()).color(TEXT),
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
                button(label("Создать чат").size(13).font(semibold()).color(TEXT))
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
    let lines = text.lines().count().max(1);
    (64.0 + lines.saturating_sub(1).min(6) as f32 * 22.0).clamp(88.0, 208.0)
}

fn message_view<'a>(
    message: &'a UiMessage,
    streaming: bool,
    draft: Option<&'a text_editor::Content>,
    can_retry: bool,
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

    // Аватар
    let avatar_mark = if is_user { "Я" } else { "AI" };
    let avatar = container(label(avatar_mark).size(12).font(bold()).color(TEXT))
        .width(30.0)
        .height(30.0)
        .center_x(30.0)
        .center_y(30.0)
        .style(move |theme| avatar_style(is_user)(theme));

    // Кнопки действий (копировать / перегенерировать / изменить)
    let actions = message_actions(message.id, can_retry, !is_user, message.show_raw);

    // Заголовок сообщения: кто + действия
    let who = label(role).size(12).font(semibold()).color(MUTED);
    let head = if is_user {
        row![who, space::horizontal(), actions]
            .spacing(8)
            .align_y(iced::Center)
            .width(Fill)
    } else {
        row![who, space::horizontal(), actions]
            .spacing(8)
            .align_y(iced::Center)
            .width(Fill)
    };

    // Содержимое пузыря
    let mut parts: Vec<Element<'a, Message>> = vec![head.into()];

    if !is_user && !message.reasoning.is_empty() {
        parts.push(thinking_card(message, streaming));
    }

    if let Some(draft) = draft {
        parts.push(draft_editor(draft));
    } else if message.content.is_empty() && streaming && message.reasoning.is_empty() {
        parts.push(muted("ответ собирается…").into());
    } else if !message.content.is_empty() {
        if is_user || message.show_raw {
            if streaming && !is_user {
                parts.push(streaming_text(&message.content, 15.0));
            } else {
                parts.push(selectable_message(
                    &message.content_view,
                    message.id,
                    15.0,
                    is_user,
                ));
            }
        } else {
            // Assistant messages default to markdown view
            parts.push(
                markdown_view(message.markdown.items(), markdown_settings(theme))
                    .map(Message::OpenLink),
            );
        }
        // Мигающий курсор при стриминге
        if streaming && !is_user {
            parts.push(
                container(
                    label("").size(15).color(ACCENT_2),
                )
                .width(7.0)
                .height(16.0)
                .style(move |_| blinking_cursor())
                .into(),
            );
        }
    }

    let body = column(parts).spacing(4).width(Fill);

    let bubble = container(body)
        .padding(if is_user { 12 } else { 14 })
        .width(Fill)
        .max_width(if is_user { BUBBLE_MAX_WIDTH } else { THREAD_MAX_WIDTH - 42.0 })
        .style(move |theme| bubble_style(is_user)(theme));

    let row_content = if is_user {
        row![bubble, avatar]
            .spacing(12)
            .align_y(Alignment::Start)
            .width(Fill)
    } else {
        row![avatar, bubble]
            .spacing(12)
            .align_y(Alignment::Start)
            .width(Fill)
    };

    container(row_content)
        .width(Fill)
        .max_width(THREAD_MAX_WIDTH)
        .into()
}

fn avatar_style(is_user: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| {
        let bg = if is_user { Color::from_rgb8(0x3a, 0x3a, 0x4a) } else { ACCENT };
        container::Style {
            background: Some(bg.into()),
            border: Border {
                radius: 999.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

fn bubble_style(is_user: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| {
        let bg = if is_user { USER_BG } else { AI_BG };
        let border_color = if is_user { USER_BORDER } else { LINE };
        container::Style {
            background: Some(bg.into()),
            border: Border {
                radius: RADIUS_XL.into(),
                width: 1.0,
                color: border_color,
            },
            ..Default::default()
        }
    }
}

fn blinking_cursor() -> container::Style {
    container::Style {
        background: Some(ACCENT_2.into()),
        ..Default::default()
    }
}

fn message_actions(id: i64, can_retry: bool, is_assistant: bool, show_raw: bool) -> Element<'static, Message> {
    let mut actions: Vec<Element<'static, Message>> = Vec::new();
    if can_retry {
        actions.push(
            button(label("Перегенерировать").size(11))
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
    if is_assistant {
        let label_text = if show_raw { "MD" } else { "Raw" };
        actions.push(
            button(label(label_text).size(11))
                .on_press(Message::ToggleRawView(id))
                .padding([3, 7])
                .style(ghost_button)
                .into(),
        );
    }
    row(actions).spacing(4).into()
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
    settings.style.font = face();
    settings.style.inline_code_padding = Padding {
        top: 1.0,
        right: 4.0,
        bottom: 1.0,
        left: 4.0,
    };
    settings.style.inline_code_highlight.background = FIELD.into();
    settings.style.inline_code_highlight.border.radius = 6.0.into();
    settings.style.inline_code_color = TEXT;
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
            button(label("Сохранить").size(13).font(semibold()).color(TEXT))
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
            .style(move |_theme: &Theme| {
                text::Style {
                    color: Some(if on { ACCENT_2 } else { MUTED }),
                }
            })
            .into()
    }))
    .spacing(4)
    .align_y(iced::Center)
    .into()
}

/// Small animated indicator for the sidebar chat list showing active generation
fn generating_indicator(pulse: u8) -> Element<'static, Message> {
    let step = pulse % 3;
    row((0..3).map(move |index| {
        let on = index == step;
        label("●")
            .size(6)
            .style(move |_theme: &Theme| {
                text::Style {
                    color: Some(if on { ACCENT_2 } else { MUTED }),
                }
            })
            .into()
    }))
    .spacing(2)
    .align_y(iced::Center)
    .into()
}

fn exchange_view(
    exchange: &crate::openai::Exchange,
    request_open: bool,
    response_open: bool,
) -> Element<'_, Message> {
    container(
        column![
            row![
                label("Последний запрос").size(13).font(semibold()).color(TEXT),
                space::horizontal(),
                pill("журнал"),
            ]
            .align_y(iced::Center),
            muted("То, что отправлено провайдеру, и сырой ответ."),
            exchange_part("Запрос", &exchange.request, request_open, Message::ToggleRequestBody),
            exchange_part(
                "Ответ",
                &exchange.response,
                response_open,
                Message::ToggleResponseBody,
            ),
        ]
        .spacing(8),
    )
    .padding(12)
    .width(Fill)
    .style(card)
    .into()
}

fn exchange_part<'a>(
    title: &'a str,
    text: &'a str,
    expanded: bool,
    toggle: Message,
) -> Element<'a, Message> {
    let (headers, body) = split_log(text);
    let mut parts: Vec<Element<'_, Message>> = vec![
        label(title).size(11).font(semibold()).color(MUTED).into(),
        label(headers)
            .font(Font::MONOSPACE)
            .size(11)
            .width(Fill)
            .into(),
    ];
    if let Some(body) = body {
        parts.push(
            button(
                label(if expanded {
                    "Скрыть"
                } else {
                    "Показать полностью"
                })
                .size(11),
            )
            .on_press(toggle)
            .padding([2, 6])
            .style(ghost_button)
            .into(),
        );
        if expanded {
            parts.push(
                scrollable(
                    label(body)
                        .font(Font::MONOSPACE)
                        .size(11)
                        .width(Fill),
                )
                .direction(scroll_direction())
                .style(subtle_scroll)
                .height(Length::Fixed(170.0))
                .width(Fill)
                .into(),
            );
        }
    }
    column(parts).spacing(4).width(Fill).into()
}

/// Заголовки журнала отделены от тела пустой строкой.
fn split_log(text: &str) -> (&str, Option<&str>) {
    match text.split_once("\n\n") {
        Some((headers, body)) if !body.trim().is_empty() => (headers, Some(body)),
        Some((headers, _)) => (headers, None),
        None => (text, None),
    }
}

fn thinking_card(message: &UiMessage, streaming: bool) -> Element<'_, Message> {
    let live = streaming && message.content.is_empty();
    let open = live || message.thinking_open;
    let title = if live {
        "Размышляет…"
    } else if open {
        "Размышление ▾"
    } else {
        "Размышление ▸"
    };
    let header = button(label(title).size(12).font(semibold()).color(TEXT))
        .on_press(Message::ToggleThinking(message.id))
        .padding([4, 6])
        .style(ghost_button);

    let mut parts: Vec<Element<'_, Message>> = vec![header.into()];
    if open {
        parts.push(thinking_body(message, streaming));
    }

    container(column(parts).spacing(4))
        .width(Fill)
        .padding(10)
        .style(thinking)
        .into()
}

fn thinking_body(message: &UiMessage, streaming: bool) -> Element<'_, Message> {
    let body = if streaming {
        streaming_text(&message.reasoning, 13.0)
    } else {
        selectable_reasoning(&message.reasoning_view, message.id)
    };
    scrollable(body)
        .direction(scroll_direction())
        .style(subtle_scroll)
        .height(Length::Fixed(220.0))
        .into()
}

fn streaming_text(value: &str, size: f32) -> Element<'_, Message> {
    label(value).size(size).width(Fill).into()
}

fn settings(app: &App) -> Element<'_, Message> {
    let Some(chat) = &app.active else {
        return container(
            column![
                row![
                    label("Параметры").size(14).font(semibold()).color(TEXT),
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
                        label("Нет открытого чата").size(15).color(TEXT),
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
                .color(MUTED),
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
                .color(MUTED),
            space::horizontal(),
            pill(format!("{:.2}", chat.top_p)),
        ]
        .align_y(iced::Center),
        slider(0.0f32..=1.0, chat.top_p as f32, |value| {
            Message::TopP(f64::from(value))
        })
        .step(0.01_f32),
        toggler(chat.top_p_enabled)
            .font(face())
            .label("Отправлять top_p")
            .on_toggle(Message::TopPEnabled),
    ]
    .spacing(6);

    let parameters_section = section(
        "Параметры ответа",
        Some("Тонкая настройка генерации для текущего чата."),
        vec![
            temperature.into(),
            top_p.into(),
            field(
                "Макс. токенов",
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
                text_input("100", &chat.history_limit_text)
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
        vec![
            text_editor(&chat.system_prompt)
                .font(face())
                .placeholder("Например: отвечай кратко и по делу.")
                .on_action(Message::SystemPrompt)
                .style(editor_style)
                .height(if app.system_prompt_expanded {
                    Length::Fixed(300.0)
                } else {
                    Length::Fixed(86.0)
                })
                .padding(10)
                .into(),
            button(label(if app.system_prompt_expanded {
                "Свернуть"
            } else {
                "Развернуть"
            }).size(12))
            .on_press(Message::ToggleSystemPromptExpand)
            .into(),
        ],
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
            pick_list(
                preset_names,
                chat.selected_preset.clone(),
                Message::PickPreset,
            )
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
                label("Параметры").size(14).font(semibold()).color(TEXT),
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

    let mut quick_phrase_items: Vec<Element<'_, Message>> = Vec::new();
    quick_phrase_items.push(
        row![
            text_input("Новая фраза", &app.quick_phrase_draft)
                .font(face())
                .on_input(Message::QuickPhraseDraft)
                .on_submit(Message::AddQuickPhrase)
                .padding([8, 10])
                .size(13)
                .style(input_style)
                .width(Fill),
            button(label("Добавить").size(12))
                .on_press(Message::AddQuickPhrase)
                .padding([8, 12])
                .style(secondary_button),
        ]
        .spacing(8)
        .align_y(iced::Center)
        .width(Fill)
        .into(),
    );
    if app.quick_phrases.is_empty() {
        quick_phrase_items.push(muted("Пока нет быстрых фраз.").into());
    } else {
        for (index, phrase) in app.quick_phrases.iter().enumerate() {
            quick_phrase_items.push(
                row![
                    label(phrase.as_str()).size(13).color(TEXT).width(Fill),
                    button(label("×").size(15))
                        .on_press(Message::DeleteQuickPhrase(index))
                        .padding([4, 7])
                        .style(delete_button),
                ]
                .spacing(8)
                .align_y(iced::Center)
                .width(Fill)
                .into(),
            );
        }
    }
    let quick_phrases_section = section(
        "Быстрые фразы",
        Some("Фразы появятся под полем ввода; нажатие сразу отправит сообщение."),
        quick_phrase_items,
    );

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
                            .color(MUTED),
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
                        .size(16)
                        .color(TEXT),
                    muted("Так будет выглядеть основной текст в сообщениях и полях."),
                ]
                .spacing(6)
                .into(),
            ],
        ),
        quick_phrases_section,
        section(
            "О приложении",
            None,
            vec![
                row![
                    label("llgc").size(15).font(semibold()).color(TEXT),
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
            "Настройки",
            "Оформление и быстрые фразы",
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
        button(label("+ Новый провайдер").size(13).font(semibold()).color(TEXT))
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
                    label(&provider.name).size(13).font(semibold()).color(TEXT).width(Fill),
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
            label(heading).size(21).font(semibold()).color(TEXT),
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
            button(label("Сохранить").size(13).font(semibold()).color(TEXT))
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
        label(title).size(22).font(semibold()).color(TEXT),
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
        .color(TEXT)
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
        label(name).size(11).font(semibold()).color(MUTED),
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
                .style(move |_theme: &Theme| {
                    text::Style {
                        color: Some(if danger { DANGER } else { ACCENT }),
                    }
                }),
            label(value)
                .size(13)
                .color(TEXT)
                .width(Fill),
        ]
        .spacing(8)
        .align_y(iced::Center),
    )
    .padding([10, 12])
    .width(Fill)
    .style(move |theme| banner_style(danger)(theme))
    .into()
}

fn logo_tile<'a>(mark: &'a str, size: f32, font_size: f32) -> Element<'a, Message> {
    container(
        label(mark)
            .size(font_size)
            .font(bold())
            .style(|_theme: &Theme| text::Style {
                color: Some(TEXT),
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
            .style(|_theme: &Theme| text::Style {
                color: Some(ACCENT_2),
            }),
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
            .color(MUTED),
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

fn primary_button(_theme: &Theme, _status: button::Status) -> button::Style {
    button::Style {
        background: Some(Background::Color(ACCENT)),
        text_color: TEXT,
        border: Border {
            radius: RADIUS_MD.into(),
            ..Default::default()
        },
        ..button::Style::default()
    }
}

fn secondary_button(_theme: &Theme, _status: button::Status) -> button::Style {
    button::Style {
        background: Some(Background::Color(CARD)),
        text_color: TEXT,
        border: Border {
            radius: RADIUS_MD.into(),
            width: 1.0,
            color: LINE,
        },
        ..button::Style::default()
    }
}

fn ghost_button(_theme: &Theme, _status: button::Status) -> button::Style {
    button::Style {
        background: None,
        text_color: TEXT,
        border: Border {
            radius: RADIUS_SM.into(),
            ..Default::default()
        },
        ..button::Style::default()
    }
}

fn danger_button(_theme: &Theme, _status: button::Status) -> button::Style {
    button::Style {
        background: Some(Background::Color(DANGER)),
        text_color: TEXT,
        border: Border {
            radius: RADIUS_MD.into(),
            ..Default::default()
        },
        ..button::Style::default()
    }
}

fn delete_button(_theme: &Theme, _status: button::Status) -> button::Style {
    button::Style {
        background: None,
        text_color: MUTED,
        border: Border {
            radius: RADIUS_SM.into(),
            ..Default::default()
        },
        ..button::Style::default()
    }
}

fn chip_button(_theme: &Theme, _status: button::Status) -> button::Style {
    button::Style {
        background: Some(Background::Color(CARD)),
        text_color: TEXT,
        border: Border {
            radius: 999.0.into(),
            width: 1.0,
            color: LINE,
        },
        ..button::Style::default()
    }
}

fn nav_item(_theme: &Theme, _status: button::Status, active: bool) -> button::Style {
    if active {
        button::Style {
            background: Some(Background::Color(ACCENT)),
            text_color: TEXT,
            border: Border {
                radius: RADIUS_MD.into(),
                ..Default::default()
            },
            ..button::Style::default()
        }
    } else {
        button::Style {
            background: None,
            text_color: MUTED,
            border: Border {
                radius: RADIUS_MD.into(),
                ..Default::default()
            },
            ..button::Style::default()
        }
    }
}

fn list_item(_theme: &Theme, _status: button::Status, active: bool) -> button::Style {
    if active {
        button::Style {
            background: Some(Background::Color(ACCENT)),
            text_color: TEXT,
            border: Border {
                radius: RADIUS_MD.into(),
                width: 1.0,
                color: ACCENT,
            },
            ..button::Style::default()
        }
    } else {
        button::Style {
            background: Some(Background::Color(Color::TRANSPARENT)),
            text_color: TEXT,
            border: Border {
                radius: RADIUS_MD.into(),
                width: 1.0,
                color: Color::TRANSPARENT,
            },
            ..button::Style::default()
        }
    }
}

fn segment_style(_theme: &Theme, _status: button::Status, active: bool) -> button::Style {
    if active {
        button::Style {
            background: Some(Background::Color(ACCENT)),
            text_color: TEXT,
            border: Border {
                radius: RADIUS_MD.into(),
                ..Default::default()
            },
            ..button::Style::default()
        }
    } else {
        secondary_button(_theme, _status)
    }
}

fn tooltip_bubble(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(CARD.into()),
        text_color: Some(TEXT),
        border: Border {
            radius: RADIUS_SM.into(),
            width: 1.0,
            color: LINE,
        },
        ..Default::default()
    }
}

fn panel(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(PANEL.into()),
        ..Default::default()
    }
}

fn header(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(BG.into()),
        ..Default::default()
    }
}

fn divider_line(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(LINE.into()),
        ..Default::default()
    }
}

fn resize_rail(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Color::TRANSPARENT.into()),
        ..Default::default()
    }
}

fn logo(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(ACCENT.into()),
        border: Border {
            radius: RADIUS_LG.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn card(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(CARD.into()),
        border: Border {
            radius: RADIUS_LG.into(),
            width: 1.0,
            color: LINE,
        },
        ..Default::default()
    }
}

fn thinking(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(FIELD.into()),
        text_color: Some(TEXT),
        border: Border {
            radius: RADIUS_MD.into(),
            width: 1.0,
            color: LINE,
        },
        ..Default::default()
    }
}

fn composer_card(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(CARD.into()),
        border: Border {
            radius: RADIUS_XL.into(),
            width: 1.0,
            color: LINE,
        },
        ..Default::default()
    }
}

fn accent_badge(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Color::from_rgb8(0x2a, 0x27, 0x50).into()),
        border: Border {
            radius: 999.0.into(),
            width: 1.0,
            color: LINE,
        },
        ..Default::default()
    }
}

fn neutral_badge(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Color::from_rgb8(0x3a, 0x3a, 0x4a).into()),
        border: Border {
            radius: 999.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn banner_style(danger: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme: &Theme| {
        let accent = if danger { DANGER } else { ACCENT };
        let background = blend(BG, accent, 0.16);
        container::Style {
            background: Some(background.into()),
            border: Border {
                radius: RADIUS_MD.into(),
                width: 1.0,
                color: accent,
            },
            ..Default::default()
        }
    }
}

fn blend(from: Color, to: Color, amount: f32) -> Color {
    let t = amount.clamp(0.0, 1.0);
    Color {
        r: from.r + (to.r - from.r) * t,
        g: from.g + (to.g - from.g) * t,
        b: from.b + (to.b - from.b) * t,
        a: from.a + (to.a - from.a) * t,
    }
}

fn dummy_theme() -> Theme {
    Theme::custom(
        "dummy",
        iced::theme::Palette {
            background: Color::BLACK,
            text: Color::WHITE,
            primary: Color::BLACK,
            success: Color::BLACK,
            warning: Color::BLACK,
            danger: Color::BLACK,
        },
    )
}

fn input_style(_theme: &Theme, _status: text_input::Status) -> text_input::Style {
    let mut style = text_input::default(&dummy_theme(), text_input::Status::Active);
    style.background = FIELD.into();
    style.border.radius = RADIUS_MD.into();
    style.border.color = LINE;
    style
}

fn pick_list_style(_theme: &Theme, _status: pick_list::Status) -> pick_list::Style {
    let mut style = pick_list::default(&dummy_theme(), pick_list::Status::Active);
    style.background = FIELD.into();
    style.border.radius = RADIUS_MD.into();
    style
}

fn editor_style(_theme: &Theme, _status: text_editor::Status) -> text_editor::Style {
    let mut style = text_editor::default(&dummy_theme(), text_editor::Status::Active);
    style.background = FIELD.into();
    style.border.radius = RADIUS_MD.into();
    style.value = TEXT;
    style.selection = ACCENT;
    style
}

fn composer_editor_style(_theme: &Theme, _status: text_editor::Status) -> text_editor::Style {
    let mut style = text_editor::default(&dummy_theme(), text_editor::Status::Active);
    style.background = Background::Color(Color::TRANSPARENT);
    style.border = Border::default();
    style.placeholder = MUTED;
    style.value = TEXT;
    style.selection = ACCENT;
    style
}

fn selectable_style(_theme: &Theme, _status: text_editor::Status) -> text_editor::Style {
    let mut style = text_editor::default(&dummy_theme(), text_editor::Status::Active);
    style.background = Background::Color(Color::TRANSPARENT);
    style.border = Border {
        color: Color::TRANSPARENT,
        width: 0.0,
        radius: 0.0.into(),
    };
    style.value = TEXT;
    style.selection = ACCENT;
    style
}

fn selectable_user_style(_theme: &Theme, _status: text_editor::Status) -> text_editor::Style {
    let mut style = selectable_style(_theme, _status);
    style.value = TEXT;
    style.selection = ACCENT;
    style
}

fn subtle_scroll(_theme: &Theme, _status: scrollable::Status) -> scrollable::Style {
    let mut style = scrollable::default(
        &dummy_theme(),
        scrollable::Status::Active {
            is_horizontal_scrollbar_disabled: false,
            is_vertical_scrollbar_disabled: false,
        },
    );
    style.vertical_rail.background = None;
    style.vertical_rail.border = Border::default();
    style.vertical_rail.scroller.background = Color::from_rgb8(0x2f, 0x2f, 0x3b)
        .scale_alpha(0.55)
        .into();
    style.vertical_rail.scroller.border = Border {
        radius: 999.0.into(),
        ..Default::default()
    };
    style
}
