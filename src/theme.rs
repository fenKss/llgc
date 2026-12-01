//! Палитры приложения.
//!
//! Встроенные темы iced выглядят контрастно, но довольно «сыро» для
//! повседневного чата. Здесь заданы две спокойные нейтральные палитры с
//! аккуратным акцентным цветом — светлая и тёмная.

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

/// Тёмная палитра: глубокий нейтральный фон и мягкий лавандовый акцент.
pub fn dark() -> Theme {
    Theme::custom(
        "llgc Dark",
        Palette {
            background: Color::from_rgb8(0x17, 0x18, 0x1D),
            text: Color::from_rgb8(0xEC, 0xED, 0xF2),
            primary: Color::from_rgb8(0x7A, 0x6C, 0xFF),
            success: Color::from_rgb8(0x34, 0xD3, 0x99),
            warning: Color::from_rgb8(0xFB, 0xBF, 0x24),
            danger: Color::from_rgb8(0xF8, 0x71, 0x71),
        },
    )
}
