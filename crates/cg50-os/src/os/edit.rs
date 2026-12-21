#[derive(Debug, Clone, Default)]
pub struct TextEdit {
    pub buf: String,
    pub cursor: usize, // char index
}

impl TextEdit {
    pub fn from_str(s: &str) -> Self {
        Self { buf: s.to_string(), cursor: s.chars().count() }
    }

    pub fn char_len(&self) -> usize { self.buf.chars().count() }

    fn byte_idx(&self, ci: usize) -> usize {
        self.buf.char_indices().nth(ci).map(|(b, _)| b).unwrap_or(self.buf.len())
    }

    pub fn insert_str(&mut self, s: &str) {
        let bi = self.byte_idx(self.cursor);
        self.buf.insert_str(bi, s);
        self.cursor += s.chars().count();
    }

    pub fn backspace(&mut self) {
        if self.cursor == 0 { return; }
        let start = self.byte_idx(self.cursor - 1);
        let end = self.byte_idx(self.cursor);
        self.buf.replace_range(start..end, "");
        self.cursor -= 1;
    }

    pub fn delete_at(&mut self) {
        if self.cursor >= self.char_len() { return; }
        let start = self.byte_idx(self.cursor);
        let end = self.byte_idx(self.cursor + 1);
        self.buf.replace_range(start..end, "");
    }

    pub fn move_left(&mut self) { self.cursor = self.cursor.saturating_sub(1); }
    pub fn move_right(&mut self) { self.cursor = (self.cursor + 1).min(self.char_len()); }
    pub fn clear(&mut self) { self.buf.clear(); self.cursor = 0; }
    pub fn set(&mut self, s: &str) { self.buf = s.to_string(); self.cursor = self.char_len(); }
}
