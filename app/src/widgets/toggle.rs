//! Mutually exclusive option metadata.

/// One option in a toggle group.
pub struct ToggleOption<T> {
    pub id: &'static str,
    pub label: &'static str,
    pub value: T,
}
