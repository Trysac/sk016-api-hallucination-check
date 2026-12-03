pub struct Vec;

impl Vec {
    pub fn push(&mut self, value: i32) {}

    pub fn extend_from_slice(&mut self, other: &[i32]) {}

    pub(crate) fn internal_reserve(&mut self, extra: usize) {}

    #[deprecated]
    pub fn old_append(&mut self, value: i32) {}
}
