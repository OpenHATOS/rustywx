//! Headless Iced 0.14 UI and state-machine tests using `iced_test::simulator`.

use iced::keyboard::{self, Key, Modifiers};
use iced::mouse;
use iced_test::core::widget::operation::scrollable::RelativeOffset;
use iced_test::simulator;
use rustywx::alerts::Alert;
use rustywx::model::Product;
use rustywx::state::{NhcModal, ViewMode};
use rustywx::ui::app::RustyWxApp;
use rustywx::ui::message::{LayerToggle, Message, SettingsMsg};
use rustywx::widgets::settings::{self as settings_widget, SettingsFocus};

fn temp_app(name: &str) -> (RustyWxApp, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("rustywx-ui-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    (RustyWxApp::new_for_test(dir.clone()), dir)
}

#[test]
fn update_handles_navigation_products_panels_and_modals() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let _guard = rt.enter();
    let (mut app, dir) = temp_app("nav");

    assert_eq!(app.state.view_mode, ViewMode::Radar);
    let _ = app.update(Message::SetViewMode(ViewMode::Forecast));
    assert_eq!(app.state.view_mode, ViewMode::Forecast);

    // Keyboard shortcuts: F switches back to Radar, 2 switches to Velocity, R resets view.
    let _ = app.update(Message::KeyPressed(
        Key::Character("f".into()),
        Modifiers::empty(),
    ));
    assert_eq!(app.state.view_mode, ViewMode::Radar);

    let _ = app.update(Message::KeyPressed(
        Key::Character("2".into()),
        Modifiers::empty(),
    ));
    assert_eq!(app.state.product, Product::Velocity);

    let _ = app.update(Message::PanBy(50.0, -30.0));
    let _ = app.update(Message::ZoomAt {
        factor: 2.0,
        cursor: (640.0, 360.0),
        viewport: (1280.0, 720.0),
    });
    assert!(app.state.zoom > 1.5);
    let _ = app.update(Message::ResetView);
    assert_eq!(app.state.zoom, 1.0);
    assert_eq!(app.state.pan_km, (0.0, 0.0));

    // Panel & modal exclusivity
    let _ = app.update(Message::ToggleSettingsPanel);
    assert!(app.state.show_settings_panel);
    assert!(!app.state.show_shortcuts);

    let _ = app.update(Message::ToggleShortcuts);
    assert!(app.state.show_shortcuts);
    assert!(!app.state.show_settings_panel);

    let _ = app.update(Message::KeyPressed(
        Key::Named(keyboard::key::Named::Escape),
        Modifiers::empty(),
    ));
    assert!(!app.state.show_shortcuts);

    // Alert & NHC modals
    app.state.alerts.push(Alert {
        event: "Tornado Warning".into(),
        headline: "Take cover".into(),
        description: "Radar indicated rotation.".into(),
        instruction: "Move to basement.".into(),
        color: [255, 0, 0, 255],
        rings: vec![],
    });
    let _ = app.update(Message::OpenAlertModal(0));
    assert!(app.state.alert_modal.is_some());
    let _ = app.update(Message::CloseModal);
    assert!(app.state.alert_modal.is_none());

    let _ = app.update(Message::OpenNhcText {
        title: "Advisory 1".into(),
        content: "Storm moving WNW".into(),
        url: "https://nhc.noaa.gov".into(),
    });
    assert!(matches!(app.state.nhc_modal, NhcModal::Text { .. }));
    let _ = app.update(Message::CloseModal);
    assert!(matches!(app.state.nhc_modal, NhcModal::None));

    // Layer & settings toggles
    let prev_cc = app.state.settings.cc_gate_enabled;
    let _ = app.update(Message::Settings(SettingsMsg::ToggleCcGate));
    assert_ne!(app.state.settings.cc_gate_enabled, prev_cc);
    assert!(app.state.needs_reraster);

    let _ = app.update(Message::ToggleLayer(LayerToggle::Borders));
    assert!(!app.state.show_borders);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn simulator_renders_radar_forecast_settings_and_shortcuts_and_handles_clicks() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let _guard = rt.enter();
    let (mut app, dir) = temp_app("sim");

    // 1. Radar view: find key labels and click Velocity product button.
    let mut ui = simulator(app.view());
    assert!(ui.find("Radar").is_ok());
    assert!(ui.find("Forecast").is_ok());
    assert!(ui.find("Reflectivity").is_ok());
    assert!(ui.find("Velocity").is_ok());
    ui.click("Velocity").expect("Velocity button should exist");
    for msg in ui.into_messages() {
        let _ = app.update(msg);
    }
    assert_eq!(app.state.product, Product::Velocity);

    // 2. Click Forecast tab and verify Forecast view renders.
    let mut ui = simulator(app.view());
    ui.click("Forecast").expect("Forecast tab should exist");
    for msg in ui.into_messages() {
        let _ = app.update(msg);
    }
    assert_eq!(app.state.view_mode, ViewMode::Forecast);
    let mut ui = simulator(app.view());
    assert!(ui.find("Search").is_ok());

    // 3. Click "?" button and verify Shortcuts modal renders.
    ui.click("?").expect("Shortcuts button should exist");
    for msg in ui.into_messages() {
        let _ = app.update(msg);
    }
    assert!(app.state.show_shortcuts);
    let mut ui = simulator(app.view());
    assert!(ui.find("Keyboard Shortcuts").is_ok());
    assert!(ui.find("Reflectivity (dBZ)").is_ok());
    drop(ui);

    // 4. Toggle Settings modal and verify controls render.
    let _ = app.update(Message::ToggleSettingsPanel);
    let mut ui = simulator(app.view());
    assert!(ui.find("Settings").is_ok());
    assert!(ui.find("CC gate threshold").is_ok());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_modal_moves_and_traps_keyboard_focus() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let _guard = rt.enter();
    let (mut app, dir) = temp_app("settings-focus");

    // Open Settings: focus moves immediately into the dialog on the first control.
    let _ = app.update(Message::ToggleSettingsPanel);
    assert!(app.state.show_settings_panel);
    assert_eq!(app.state.settings_focus, Some(SettingsFocus::Close));
    assert!(!app.state.location_input_focused);

    // Render with Close focused.
    {
        let mut ui = simulator(app.view());
        assert!(ui.find("Settings").is_ok());
    }

    // Repeated Tab visits all 31 controls in order and wraps back to Close.
    for (idx, expected) in SettingsFocus::ALL.iter().enumerate() {
        assert_eq!(
            app.state.settings_focus,
            Some(*expected),
            "Tab step {idx} should focus {expected:?}"
        );
        assert_eq!(
            app.state.location_input_focused,
            *expected == SettingsFocus::LocationInput
        );
        if *expected == SettingsFocus::LocationInput {
            let mut ui = simulator(app.view());
            assert!(ui.find("Location (lat, lon or ZIP)").is_ok());
        }
        let _ = app.update(Message::KeyPressed(
            Key::Named(keyboard::key::Named::Tab),
            Modifiers::empty(),
        ));
    }
    assert_eq!(app.state.settings_focus, Some(SettingsFocus::Close));

    // Shift+Tab from Close wraps to UseCurrentSite and traverses backward inside the modal.
    let _ = app.update(Message::KeyPressed(
        Key::Named(keyboard::key::Named::Tab),
        Modifiers::SHIFT,
    ));
    assert_eq!(
        app.state.settings_focus,
        Some(SettingsFocus::UseCurrentSite)
    );
    let _ = app.update(Message::KeyPressed(
        Key::Named(keyboard::key::Named::Tab),
        Modifiers::SHIFT,
    ));
    assert_eq!(
        app.state.settings_focus,
        Some(SettingsFocus::DetectLocation)
    );
    let _ = app.update(Message::KeyPressed(
        Key::Named(keyboard::key::Named::Tab),
        Modifiers::SHIFT,
    ));
    assert_eq!(app.state.settings_focus, Some(SettingsFocus::LocationInput));
    assert!(app.state.location_input_focused);

    // Background shortcuts are trapped and ignored while Settings is open.
    for ch in ["f", "2", "l", "?"] {
        let _ = app.update(Message::KeyPressed(
            Key::Character(ch.into()),
            Modifiers::empty(),
        ));
    }
    let _ = app.update(Message::KeyPressed(
        Key::Named(keyboard::key::Named::F11),
        Modifiers::empty(),
    ));
    assert_eq!(app.state.view_mode, ViewMode::Radar);
    assert_eq!(app.state.product, Product::Reflectivity);
    assert!(!app.state.show_location);
    assert!(!app.state.show_shortcuts);
    assert!(!app.state.fullscreen);
    assert!(app.state.show_settings_panel);

    // Tab back to Close, then step to ShowBorders and activate with Space & Enter.
    let _ = app.update(Message::KeyPressed(
        Key::Named(keyboard::key::Named::Tab),
        Modifiers::empty(),
    ));
    let _ = app.update(Message::KeyPressed(
        Key::Named(keyboard::key::Named::Tab),
        Modifiers::empty(),
    ));
    let _ = app.update(Message::KeyPressed(
        Key::Named(keyboard::key::Named::Tab),
        Modifiers::empty(),
    ));
    assert_eq!(app.state.settings_focus, Some(SettingsFocus::Close));

    let _ = app.update(Message::KeyPressed(
        Key::Named(keyboard::key::Named::Tab),
        Modifiers::empty(),
    ));
    assert_eq!(app.state.settings_focus, Some(SettingsFocus::ShowBorders));
    let prev_borders = app.state.settings.show_borders;
    let _ = app.update(Message::KeyPressed(
        Key::Named(keyboard::key::Named::Space),
        Modifiers::empty(),
    ));
    assert_ne!(app.state.settings.show_borders, prev_borders);
    let _ = app.update(Message::KeyPressed(
        Key::Named(keyboard::key::Named::Enter),
        Modifiers::empty(),
    ));
    assert_eq!(app.state.settings.show_borders, prev_borders);

    // Shift+Tab to Close and press Enter to close; focus state clears.
    let _ = app.update(Message::KeyPressed(
        Key::Named(keyboard::key::Named::Tab),
        Modifiers::SHIFT,
    ));
    assert_eq!(app.state.settings_focus, Some(SettingsFocus::Close));
    let _ = app.update(Message::KeyPressed(
        Key::Named(keyboard::key::Named::Enter),
        Modifiers::empty(),
    ));
    assert!(!app.state.show_settings_panel);
    assert_eq!(app.state.settings_focus, None);
    assert!(!app.state.location_input_focused);

    // Reopen and close with Escape.
    let _ = app.update(Message::ToggleSettingsPanel);
    assert!(app.state.show_settings_panel);
    assert_eq!(app.state.settings_focus, Some(SettingsFocus::Close));
    let _ = app.update(Message::KeyPressed(
        Key::Named(keyboard::key::Named::Escape),
        Modifiers::empty(),
    ));
    assert!(!app.state.show_settings_panel);
    assert_eq!(app.state.settings_focus, None);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn settings_modal_location_click_syncs_focus_and_blocks_stale_activation() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let _guard = rt.enter();
    let (mut app, dir) = temp_app("settings-location-click");

    // Open Settings: ring starts on Close.
    let _ = app.update(Message::ToggleSettingsPanel);
    assert!(app.state.show_settings_panel);
    assert_eq!(app.state.settings_focus, Some(SettingsFocus::Close));
    assert!(!app.state.location_input_focused);

    // M1 state-machine: focusing the location input via pointer syncs ring and flag.
    let _ = app.update(Message::LocationInputFocusChanged(true));
    assert!(app.state.location_input_focused);
    assert_eq!(app.state.settings_focus, Some(SettingsFocus::LocationInput));

    // Enter and Space must not close the modal while the location input is focused.
    let _ = app.update(Message::KeyPressed(
        Key::Named(keyboard::key::Named::Enter),
        Modifiers::empty(),
    ));
    let _ = app.update(Message::KeyPressed(
        Key::Named(keyboard::key::Named::Space),
        Modifiers::empty(),
    ));
    assert!(app.state.show_settings_panel);

    // Non-tautological gating check: even if settings_focus were Close,
    // location_input_focused == true must block Enter/Space activation.
    app.state.settings_focus = Some(SettingsFocus::Close);
    app.state.location_input_focused = true;
    let _ = app.update(Message::KeyPressed(
        Key::Named(keyboard::key::Named::Enter),
        Modifiers::empty(),
    ));
    let _ = app.update(Message::KeyPressed(
        Key::Named(keyboard::key::Named::Space),
        Modifiers::empty(),
    ));
    assert!(app.state.show_settings_panel);

    // Clicking outside the location input clears the stale LocationInput ring.
    app.state.settings_focus = Some(SettingsFocus::LocationInput);
    let _ = app.update(Message::LocationInputFocusChanged(false));
    assert!(!app.state.location_input_focused);
    assert_eq!(app.state.settings_focus, None);

    // M2 scroll offsets cover top, location row, and bottom.
    assert_eq!(
        SettingsFocus::Close.scroll_offset(),
        RelativeOffset {
            x: None,
            y: Some(0.0),
        }
    );
    assert_eq!(
        SettingsFocus::LocationInput.scroll_offset(),
        RelativeOffset {
            x: None,
            y: Some(20.0 / 21.0),
        }
    );
    assert_eq!(
        SettingsFocus::UseCurrentSite.scroll_offset(),
        RelativeOffset {
            x: None,
            y: Some(1.0),
        }
    );

    // S3 + M1 + M2 widget wiring via iced_test::Simulator:
    // verify scrollable_id and location_input_id exist, location_input starts
    // scrolled below the fold, wheel-scrolling brings it into view, and
    // clicking it captures Enter and Space without emitting CloseModal.
    let mut ui = simulator(app.view());
    let scrollable_target = ui
        .find(iced_test::selector::id(settings_widget::scrollable_id()))
        .expect("settings scrollable_id should be wired in view");
    let scrollable_bounds = scrollable_target
        .visible_bounds()
        .expect("settings scrollable should be visible");
    let input_before = ui
        .find(iced_test::selector::id(settings_widget::location_input_id()))
        .expect("location_input_id should be wired in view");
    assert!(
        input_before.visible_bounds().is_none(),
        "location_input should initially be scrolled out of view"
    );

    ui.point_at(scrollable_bounds.center());
    for _ in 0..10 {
        let _ = ui.simulate([iced::Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -200.0 },
        })]);
        if ui
            .find(iced_test::selector::id(settings_widget::location_input_id()))
            .ok()
            .and_then(|t| t.visible_bounds())
            .is_some()
        {
            break;
        }
    }

    ui.click(iced_test::selector::id(settings_widget::location_input_id()))
        .expect("location_input should be visible and clickable after scrolling");

    assert_eq!(
        ui.tap_key(Key::Named(keyboard::key::Named::Enter)),
        iced::event::Status::Captured
    );
    assert_eq!(ui.typewrite(" "), iced::event::Status::Captured);

    let messages: Vec<Message> = ui.into_messages().collect();
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, Message::SubmitLocationInput)),
        "Enter in focused location_input should emit SubmitLocationInput"
    );
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, Message::LocationInputChanged(_))),
        "Space in focused location_input should emit LocationInputChanged"
    );
    assert!(
        !messages.iter().any(|m| matches!(m, Message::CloseModal)),
        "Enter/Space in focused location_input must not emit CloseModal"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
