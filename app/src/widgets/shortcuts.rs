//! Keyboard shortcuts data for the `?` overlay modal.

pub struct ShortcutSection {
    pub title: &'static str,
    pub rows: &'static [(&'static str, &'static str)],
}

pub const SHORTCUT_SECTIONS: &[ShortcutSection] = &[
    ShortcutSection {
        title: "Products",
        rows: &[
            ("1", "Reflectivity (dBZ)"),
            ("2", "Velocity (m/s)"),
            ("3", "Spectrum Width"),
            ("4", "ZDR (Differential Reflectivity)"),
            ("5", "CC (Correlation Coefficient)"),
            ("6", "PhiDP (Differential Phase)"),
            ("7", "KDP (Specific Differential Phase)"),
        ],
    },
    ShortcutSection {
        title: "Navigation",
        rows: &[
            ("Arrows", "Pan radar scope"),
            ("+ / -", "Zoom in / out"),
            ("Drag", "Pan radar scope"),
            ("Scroll", "Zoom in / out"),
            ("R", "Reset pan & zoom"),
            ("Up / Down", "Previous / next elevation tilt"),
            ("Double-click", "Switch to nearest radar site"),
        ],
    },
    ShortcutSection {
        title: "Overlays & Views",
        rows: &[
            ("F", "Toggle Forecast view"),
            ("N", "Toggle NHC Tropical panel"),
            ("B", "Toggle state/coastline borders"),
            ("A", "Toggle NWS alerts"),
            ("L", "Toggle user location marker"),
            ("F11", "Toggle fullscreen"),
        ],
    },
    ShortcutSection {
        title: "General",
        rows: &[
            ("?", "Toggle this shortcuts help"),
            ("Esc", "Close active modal / exit fullscreen"),
        ],
    },
];
