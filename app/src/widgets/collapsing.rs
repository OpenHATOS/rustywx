//! Reusable expanding/collapsing section state.

/// Persistent state for a collapsible section.
pub struct CollapsingState {
    open: bool,
}

impl CollapsingState {
    pub fn new(open: bool) -> Self {
        Self { open }
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
    }
}

impl Default for CollapsingState {
    fn default() -> Self {
        Self::new(false)
    }
}

#[cfg(test)]
mod tests {
    use super::CollapsingState;

    #[test]
    fn starts_in_requested_state_and_toggles() {
        let mut s = CollapsingState::new(true);
        assert!(s.is_open());
        s.toggle();
        assert!(!s.is_open());
        assert!(!CollapsingState::default().is_open());
    }
}
