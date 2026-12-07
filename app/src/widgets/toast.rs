//! Dismissable glass toast/banner for user-facing error messages.

/// How long a toast stays fully visible before fading out.
pub const VISIBLE_SECS: f64 = 5.0;
/// Fade-out duration after [`VISIBLE_SECS`] elapses.
pub const FADE_SECS: f64 = 1.0;

/// A short-lived error/status banner shown over the scope.
#[derive(Clone, Debug)]
pub struct Toast {
    pub message: String,
    shown_at: f64,
}

impl Toast {
    pub fn new(message: impl Into<String>, now: f64) -> Self {
        Toast {
            message: message.into(),
            shown_at: now,
        }
    }

    /// Opacity in `[0, 1]` for the current wall-clock time, or `None` once
    /// the toast has fully faded — the caller should drop it in that case.
    pub fn opacity(&self, now: f64) -> Option<f32> {
        let age = now - self.shown_at;
        if age < VISIBLE_SECS {
            Some(1.0)
        } else if age < VISIBLE_SECS + FADE_SECS {
            Some((1.0 - (age - VISIBLE_SECS) / FADE_SECS) as f32)
        } else {
            None
        }
    }
}

/// Category of user-facing error, mapped to a short friendly message by
/// [`friendly_message`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ErrorKind {
    /// Transient fetch failure: borders, alerts, or NHC data.
    Network,
    /// Radar volume fetch/decode failure from the background worker.
    RadarData,
}

/// Map an error category to a short, human-friendly toast message.
pub fn friendly_message(kind: ErrorKind) -> &'static str {
    match kind {
        ErrorKind::Network => "Network error — retrying…",
        ErrorKind::RadarData => "Radar data unavailable — retrying…",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn friendly_message_never_leaks_raw_error_text() {
        assert_eq!(
            friendly_message(ErrorKind::Network),
            "Network error — retrying…"
        );
        assert_eq!(
            friendly_message(ErrorKind::RadarData),
            "Radar data unavailable — retrying…"
        );
    }

    #[test]
    fn toast_is_fully_visible_then_fades_then_expires() {
        let toast = Toast::new("test", 100.0);
        assert_eq!(toast.opacity(100.0), Some(1.0));
        assert_eq!(toast.opacity(100.0 + VISIBLE_SECS - 0.1), Some(1.0));

        let mid_fade = toast
            .opacity(100.0 + VISIBLE_SECS + FADE_SECS / 2.0)
            .unwrap();
        assert!(mid_fade > 0.0 && mid_fade < 1.0);

        assert_eq!(toast.opacity(100.0 + VISIBLE_SECS + FADE_SECS + 0.1), None);
    }

    #[test]
    fn toast_opacity_at_exact_boundaries() {
        let toast = Toast::new("boundary", 10.0);
        assert_eq!(toast.opacity(10.0 + VISIBLE_SECS), Some(1.0));
        assert_eq!(toast.opacity(10.0 + VISIBLE_SECS + FADE_SECS), None);
    }
}
