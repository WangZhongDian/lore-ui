#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod assets;
mod lore;
mod model;
mod store;
mod ui;
mod watch;

use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::*;

use ui::LoreApp;

fn main() {
    gpui_kit::application()
        .with_assets(assets::AppAssets)
        .run(|cx: &mut App| {
            gpui_kit::init(cx);

            // Default dark modern palette.
            Theme::change(ThemeMode::Dark, None, cx);

            let bounds = Bounds::centered(None, size(px(1440.), px(900.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(1080.), px(700.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Lore Desktop — GPUI 版本控制客户端".into()),
                    appears_transparent: false,
                    ..Default::default()
                }),
                app_id: Some("lore-ui".into()),
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| LoreApp::new(window, cx)))
                .expect("无法创建主窗口");

            cx.activate(true);
        });
}
