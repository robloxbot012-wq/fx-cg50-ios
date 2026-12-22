use super::edit::TextEdit;

pub const F_OPEN: char = '⟦';
pub const F_WHOLE: char = '⟩';
pub const F_BAR: char = '⟨';
pub const F_CLOSE: char = '⟧';

fn is_term_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | 'π' | 'θ' | '²' | '³')
}

/// Inserts a Casio Math I/O fraction template (`⟦num⟨den⟧` or `⟦whole⟩num⟨den⟧`).
/// If a term precedes the cursor, promotes it into the numerator (or whole part).
pub fn insert_fraction(edit: &mut TextEdit, mixed: bool) {
    let chars: Vec<char> = edit.buf.chars().collect();
    let cur = edit.cursor.min(chars.len());
    let mut start = cur;
    if start > 0 && chars[start - 1] == ')' {
        let mut depth = 0i32;
        while start > 0 {
            start -= 1;
            if chars[start] == ')' { depth += 1; }
            else if chars[start] == '(' { depth -= 1; if depth == 0 { break; } }
        }
    } else {
        while start > 0 && is_term_char(chars[start - 1]) { start -= 1; }
    }
    let has_term = start < cur;
    let term: String = chars[start..cur].iter().collect();
    let prefix: String = chars[..start].iter().collect();
    let suffix: String = chars[cur..].iter().collect();
    let (mid, new_cur) = if mixed {
        if has_term { (format!("{F_OPEN}{term}{F_WHOLE}{F_BAR}{F_CLOSE}"), start + 1 + (cur - start) + 1) }
        else { (format!("{F_OPEN}{F_WHOLE}{F_BAR}{F_CLOSE}"), start + 1) }
    } else if has_term {
        (format!("{F_OPEN}{term}{F_BAR}{F_CLOSE}"), start + 1 + (cur - start) + 1)
    } else {
        (format!("{F_OPEN}{F_BAR}{F_CLOSE}"), start + 1)
    };
    edit.buf = format!("{prefix}{mid}{suffix}");
    edit.cursor = new_cur;
}

fn enclosing_frac(chars: &[char], cur: usize) -> Option<(usize, Option<usize>, usize, usize)> {
    let mut open = None;
    for i in (0..cur).rev() {
        if chars[i] == F_CLOSE { return None; }
        if chars[i] == F_OPEN { open = Some(i); break; }
    }
    let o = open?;
    let (mut whole, mut bar, mut close) = (None, None, None);
    for i in (o + 1)..chars.len() {
        if chars[i] == F_WHOLE && whole.is_none() { whole = Some(i); }
        else if chars[i] == F_BAR && bar.is_none() { bar = Some(i); }
        else if chars[i] == F_CLOSE { close = Some(i); break; }
    }
    Some((o, whole, bar?, close?))
}

pub fn move_down(edit: &mut TextEdit) -> bool {
    let chars: Vec<char> = edit.buf.chars().collect();
    let Some((o, w, bar, close)) = enclosing_frac(&chars, edit.cursor) else { return false; };
    let num_start = w.map(|i| i + 1).unwrap_or(o + 1);
    if edit.cursor >= num_start && edit.cursor <= bar { edit.cursor = close.min(bar + 1); return true; }
    false
}

pub fn move_up(edit: &mut TextEdit) -> bool {
    let chars: Vec<char> = edit.buf.chars().collect();
    let Some((o, w, bar, close)) = enclosing_frac(&chars, edit.cursor) else { return false; };
    let num_start = w.map(|i| i + 1).unwrap_or(o + 1);
    if edit.cursor > bar && edit.cursor <= close { edit.cursor = num_start; return true; }
    false
}

pub fn backspace_math(edit: &mut TextEdit) {
    let chars: Vec<char> = edit.buf.chars().collect();
    if edit.cursor == 0 || edit.cursor > chars.len() { return; }
    let prev = chars[edit.cursor - 1];
    if matches!(prev, F_OPEN | F_WHOLE | F_BAR | F_CLOSE) {
        if let Some((o, w, bar, close)) = enclosing_frac(&chars, if prev == F_CLOSE { edit.cursor - 1 } else { edit.cursor }) {
            let empty_den = bar + 1 == close;
            let num_start = w.map(|i| i + 1).unwrap_or(o + 1);
            let empty_num = num_start == bar;
            if prev == F_CLOSE && !(empty_num && empty_den) { edit.cursor = close; return; }
            if (prev == F_BAR && empty_den) || (empty_num && empty_den) {
                let keep: String = chars[o + 1..close].iter().filter(|&&c| !matches!(c, F_WHOLE | F_BAR)).collect();
                let pre: String = chars[..o].iter().collect();
                let suf: String = chars[close + 1..].iter().collect();
                edit.cursor = o + keep.chars().count();
                edit.buf = format!("{pre}{keep}{suf}");
                return;
            }
            edit.cursor -= 1;
            return;
        }
    }
    edit.backspace();
}
