//! Палитры приложения.
//!
//! Тёмная тема выверена под цвета из llgc-ui-mockup.html:
//! bg #17171d, panel #1d1d25, card #23232d, field #14141a,
//! line #2f2f3b, text #ececf3, muted #a4a4b8, accent #7c6cf0.

use iced::theme::Palette;
use iced::{Color, Theme};

/// Светлая палитра: почти белый холст, графитовый текст, индиго-акцент.
pub fn light() -> Theme {
    Theme::custom(
        "llgc Light",
        Palette {
            background: Color::from_rgb8(0xFA, 0xFA, 0xFC),
            text: Color::from_rgb8(0x1B, 0x1D, 0x24),
            primary: Color::from_rgb8(0x5A, 0x54, 0xE8),
            success: Color::from_rgb8(0x0E, 0x9F, 0x6E),
            warning: Color::from_rgb8(0xB7, 0x79, 0x1F),
            danger: Color::from_rgb8(0xD1, 0x43, 0x43),
        },
    )
}

/// Тёмная палитра по макету llgc-ui-mockup.html.
pub fn dark() -> Theme {
    Theme::custom(
        "llgc Dark",
        Palette {
            background: Color::from_rgb8(0x17, 0x17, 0x1d),
            text: Color::from_rgb8(0xec, 0xec, 0xf3),
            primary: Color::from_rgb8(0x7c, 0x6c, 0xf0),
            success: Color::from_rgb8(0x34, 0xD3, 0x99),
            warning: Color::from_rgb8(0xFB, 0xBF, 0x24),
            danger: Color::from_rgb8(0xf0, 0x64, 0x6a),
        },
    )
}
