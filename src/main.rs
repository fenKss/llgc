mod app;
mod db;
mod import;
mod openai;
mod theme;
mod think;
mod ui;

fn main() -> iced::Result {
    iced::application(app::App::boot, app::App::update, app::App::view)
        .title(app::App::title)
        .window_size((1100.0, 720.0))
        .subscription(app::App::subscription)
        .theme(app::App::theme)
        .default_font(app::saved_font())
        .scale_factor(app::App::scale)
        .run()
}
