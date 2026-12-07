//! rustywx — NEXRAD Level II weather radar scope built with Iced 0.14.

use iced::Size;
use iced::window;
use rustywx::ui::app::RustyWxApp;

const INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const INTER_BOLD: &[u8] = include_bytes!("../assets/fonts/Inter-Bold.ttf");
const DYSLEXIC_REGULAR: &[u8] = include_bytes!("../assets/fonts/OpenDyslexicNerdFont-Regular.otf");
const DYSLEXIC_BOLD: &[u8] = include_bytes!("../assets/fonts/OpenDyslexicNerdFont-Bold.otf");
const SYMBOL_FONT_BYTES: &[u8] = include_bytes!("../assets/fonts/SymbolsNerdFontMono-Regular.ttf");
const ICON_PNG: &[u8] = include_bytes!("../assets/icon/icon_128.png");

fn parse_demo_cli() -> Option<String> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if let Some(val) = arg.strip_prefix("--demo=") {
            return Some(val.to_string());
        }
        if arg == "--demo" {
            return args.next();
        }
    }
    None
}

fn load_window_icon() -> Option<window::Icon> {
    let img = image::load_from_memory(ICON_PNG).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    window::icon::from_rgba(img.into_raw(), w, h).ok()
}

fn main() -> iced::Result {
    let demo_arg = parse_demo_cli();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");
    let rt_handle = rt.handle().clone();

    iced::application(
        move || RustyWxApp::boot(demo_arg.clone(), rt_handle.clone()),
        RustyWxApp::update,
        RustyWxApp::view,
    )
    .title(RustyWxApp::title)
    .theme(RustyWxApp::theme)
    .subscription(RustyWxApp::subscription)
    .font(INTER_REGULAR)
    .font(INTER_BOLD)
    .font(DYSLEXIC_REGULAR)
    .font(DYSLEXIC_BOLD)
    .font(SYMBOL_FONT_BYTES)
    .window(window::Settings {
        size: Size::new(1280.0, 800.0),
        min_size: Some(Size::new(640.0, 480.0)),
        icon: load_window_icon(),
        ..Default::default()
    })
    .run()
}
