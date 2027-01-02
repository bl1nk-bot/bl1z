//! ตัวแก้บรรทัดของ TUI ตามตาราง "ทางลัดแป้นพิมพ์" ในเอกสาร CLI
//!
//! `Line::key` เป็น state machine ล้วน ๆ (เทสต์ได้โดยไม่มีเทอร์มินัล); `read` ต่อกับเทอร์มินัลจริง

use crossterm::cursor::{MoveTo, MoveToColumn, MoveUp};
use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::style::{Attribute, Print, SetAttribute};
use crossterm::terminal::{self, Clear, ClearType};
use crossterm::{execute, queue};
use std::io::Write;
use unicode_width::UnicodeWidthChar;

/// คำ (byte เริ่มต้นของคำที่จะถูกแทน, รายการคำแนะนำ) ของข้อความก่อน cursor
pub type Completer = fn(&str) -> (usize, Vec<String>);

const MENU_ROWS: usize = 8;

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Continue,
    Submit(String),
    Quit,
    ClearScreen,
}

struct Menu {
    start: usize,
    items: Vec<String>,
    selected: usize,
}

struct Search {
    query: String,
    hit: Option<usize>,
    before: (Vec<char>, usize),
}

pub struct Line<'a> {
    buf: Vec<char>,
    at: usize,
    history: &'a [String],
    /// (ตำแหน่งในประวัติ, ข้อความที่พิมพ์ค้างไว้ก่อนย้อน)
    recall: Option<(usize, Vec<char>)>,
    menu: Option<Menu>,
    search: Option<Search>,
    /// ข้อความก่อนรับคำแนะนำ สำหรับ Escape
    undo: Option<(Vec<char>, usize)>,
    completer: Completer,
}

impl<'a> Line<'a> {
    pub fn new(history: &'a [String], completer: Completer) -> Self {
        Self {
            buf: Vec::new(),
            at: 0,
            history,
            recall: None,
            menu: None,
            search: None,
            undo: None,
            completer,
        }
    }

    pub fn text(&self) -> String {
        self.buf.iter().collect()
    }

    fn suggestions(&self) -> Option<Menu> {
        let head: String = self.buf[..self.at].iter().collect();
        let (byte, items) = (self.completer)(&head);
        let start = head[..byte].chars().count();
        (!items.is_empty()).then_some(Menu {
            start,
            items,
            selected: 0,
        })
    }

    fn accept(&mut self, menu: &Menu) {
        let item: Vec<char> = menu.items[menu.selected].chars().collect();
        self.undo = Some((self.buf.clone(), self.at));
        let end = menu.start + item.len();
        self.buf.splice(menu.start..self.at, item);
        self.at = end;
    }

    /// คำแนะนำแรกส่วนที่ยังไม่ได้พิมพ์ (แสดงจาง ๆ เมื่ออยู่ท้ายบรรทัด)
    fn hint(&self) -> String {
        if self.at != self.buf.len() || self.buf.is_empty() || self.menu.is_some() {
            return String::new();
        }
        self.suggestions().map_or_else(String::new, |m| {
            m.items[0].chars().skip(self.at - m.start).collect()
        })
    }

    fn word_left(&self) -> usize {
        let mut i = self.at;
        while i > 0 && self.buf[i - 1].is_whitespace() {
            i -= 1;
        }
        while i > 0 && !self.buf[i - 1].is_whitespace() {
            i -= 1;
        }
        i
    }

    fn word_right(&self) -> usize {
        let mut i = self.at;
        while i < self.buf.len() && self.buf[i].is_whitespace() {
            i += 1;
        }
        while i < self.buf.len() && !self.buf[i].is_whitespace() {
            i += 1;
        }
        i
    }

    fn delete(&mut self, from: usize, to: usize) {
        self.buf.drain(from..to);
        self.at = from;
        self.undo = None;
    }

    fn set(&mut self, text: Vec<char>) {
        self.at = text.len();
        self.buf = text;
        self.undo = None;
    }

    fn older(&mut self) {
        let (index, draft) = match self.recall.take() {
            Some((i, draft)) => (i.saturating_sub(1), draft),
            None if self.history.is_empty() => return,
            None => (self.history.len() - 1, self.buf.clone()),
        };
        self.set(self.history[index].chars().collect());
        self.recall = Some((index, draft));
    }

    fn newer(&mut self) {
        let Some((index, draft)) = self.recall.take() else {
            return;
        };
        match self.history.get(index + 1) {
            Some(entry) => {
                self.set(entry.chars().collect());
                self.recall = Some((index + 1, draft));
            }
            None => self.set(draft),
        }
    }

    /// รายการประวัติที่ตรง ใหม่สุดก่อนตำแหน่ง `before`
    fn find(&self, query: &str, before: usize) -> Option<usize> {
        self.history[..before]
            .iter()
            .rposition(|h| h.contains(query))
    }

    /// คืน `Some` เมื่อคีย์ถูกใช้ในโหมดค้นประวัติ
    fn search_key(&mut self, code: KeyCode, ctrl: bool) -> Option<Outcome> {
        let mut search = self.search.take()?;
        let all = self.history.len();
        match code {
            KeyCode::Esc => {
                (self.buf, self.at) = search.before;
                return Some(Outcome::Continue);
            }
            KeyCode::Char('r') if ctrl => {
                // หมดแล้วอยู่ที่ผลเดิม
                let older = self.find(&search.query, search.hit.unwrap_or(all));
                search.hit = older.or(search.hit);
            }
            KeyCode::Backspace => {
                search.query.pop();
                search.hit = self.find(&search.query, all);
            }
            KeyCode::Char(c) if !ctrl => {
                search.query.push(c);
                search.hit = self.find(&search.query, all);
            }
            _ => {
                // คีย์อื่น = รับผลที่พบแล้วทำตามคีย์นั้นต่อ
                return None;
            }
        }
        if let Some(hit) = search.hit {
            self.set(self.history[hit].chars().collect());
        }
        self.search = Some(search);
        Some(Outcome::Continue)
    }

    pub fn key(&mut self, key: KeyEvent) -> Outcome {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL)
            && !key.modifiers.contains(KeyModifiers::ALT);
        let alt = key.modifiers.contains(KeyModifiers::ALT) && !ctrl;
        if let Some(outcome) = self.search_key(key.code, ctrl) {
            return outcome;
        }
        let menu = self.menu.take();
        let end = self.buf.len();
        use KeyCode::{
            BackTab, Backspace, Char, Delete, Down, End, Enter, Esc, Home, Left, Right, Tab, Up,
        };
        match key.code {
            Char('c' | 'd') if ctrl => return Outcome::Quit,
            Char('l') if ctrl => {
                self.menu = menu;
                return Outcome::ClearScreen;
            }
            Enter => match menu {
                Some(menu) => self.accept(&menu),
                None => return Outcome::Submit(self.text()),
            },
            Tab => match menu {
                Some(menu) => self.accept(&menu),
                None => self.menu = self.suggestions(),
            },
            BackTab => {}
            Esc => {
                if menu.is_none() {
                    match self.undo.take() {
                        Some((buf, at)) => (self.buf, self.at) = (buf, at),
                        None => self.set(Vec::new()),
                    }
                    self.recall = None;
                }
            }
            Up => self.move_up(menu),
            Char('p') if ctrl => self.move_up(menu),
            Down => self.move_down(menu),
            Char('n') if ctrl => self.move_down(menu),
            Right => self.right(menu),
            Char('f') if ctrl => self.right(menu),
            Left => self.at = self.at.saturating_sub(1),
            Char('b') if ctrl => self.at = self.at.saturating_sub(1),
            Home => self.at = 0,
            Char('a') if ctrl => self.at = 0,
            End => self.at = end,
            Char('e') if ctrl => self.at = end,
            Char('b') if alt => self.at = self.word_left(),
            Char('f') if alt => self.at = self.word_right(),
            Char('u') if ctrl => self.delete(0, self.at),
            Char('k') if ctrl => self.delete(self.at, end),
            Char('w') if ctrl => self.delete(self.word_left(), self.at),
            Backspace if alt => self.delete(self.word_left(), self.at),
            Char('h') if ctrl => self.delete(self.at.saturating_sub(1), self.at),
            Backspace => self.delete(self.at.saturating_sub(1), self.at),
            Delete if self.at < end => self.delete(self.at, self.at + 1),
            Char('r') if ctrl => {
                self.search = Some(Search {
                    query: String::new(),
                    hit: None,
                    before: (self.buf.clone(), self.at),
                });
            }
            Char(c) if !ctrl && !alt => {
                self.buf.insert(self.at, c);
                self.at += 1;
                self.undo = None;
                self.recall = None;
            }
            _ => self.menu = menu,
        }
        Outcome::Continue
    }

    fn move_up(&mut self, menu: Option<Menu>) {
        match menu {
            Some(mut menu) => {
                menu.selected = (menu.selected + menu.items.len() - 1) % menu.items.len();
                self.menu = Some(menu);
            }
            None => self.older(),
        }
    }

    fn move_down(&mut self, menu: Option<Menu>) {
        match menu {
            Some(mut menu) => {
                menu.selected = (menu.selected + 1) % menu.items.len();
                self.menu = Some(menu);
            }
            None if self.recall.is_some() => self.newer(),
            // เริ่มป้อนข้อมูลใหม่ = เข้าโหมดคำแนะนำ
            None => self.menu = self.suggestions(),
        }
    }

    fn right(&mut self, menu: Option<Menu>) {
        if self.at < self.buf.len() {
            self.at += 1;
        } else if let Some(menu) =
            menu.or_else(|| (!self.buf.is_empty()).then(|| self.suggestions()).flatten())
        {
            self.accept(&menu);
        }
    }

    /// (บรรทัดป้อน, ข้อความจาง, บรรทัดรายการ, คอลัมน์ของ cursor) ให้พอดีความกว้าง `cols`
    fn view(&self, prompt: &str, cols: usize) -> (String, String, Vec<(String, bool)>, usize) {
        let width = |c: &char| c.width().unwrap_or(0);
        let fit = |text: &str, room: usize| -> String {
            let mut used = 0;
            text.chars()
                .take_while(|c| {
                    used += width(c);
                    used <= room
                })
                .collect()
        };
        let prompt = match &self.search {
            Some(s) => format!("(reverse-i-search)`{}': ", s.query),
            None => prompt.to_owned(),
        };
        let prompt_width: usize = prompt.chars().map(|c| width(&c)).sum();
        let room = cols.saturating_sub(prompt_width + 1).max(1);
        // เลื่อนแนวนอนให้ cursor อยู่ในจอ บรรทัดเดียวเสมอ
        let mut from = self.at;
        let mut before = 0;
        while from > 0 && before + width(&self.buf[from - 1]) <= room {
            from -= 1;
            before += width(&self.buf[from]);
        }
        let shown = fit(&self.buf[from..].iter().collect::<String>(), room);
        let used: usize = shown.chars().map(|c| width(&c)).sum();
        let hint = if self.search.is_some() {
            String::new()
        } else {
            fit(&self.hint(), room - used)
        };
        let menu = self.menu.as_ref().map_or_else(Vec::new, |m| {
            let first = m.selected.saturating_sub(MENU_ROWS - 1);
            m.items
                .iter()
                .enumerate()
                .skip(first)
                .take(MENU_ROWS)
                .map(|(i, item)| (fit(item, cols.saturating_sub(3)), i == m.selected))
                .collect()
        });
        (
            format!("{prompt}{shown}"),
            hint,
            menu,
            prompt_width + before,
        )
    }

    fn draw(&self, out: &mut impl Write, prompt: &str) -> std::io::Result<()> {
        let cols = columns()?;
        let (line, hint, menu, column) = self.view(prompt, cols);
        queue!(
            out,
            MoveToColumn(0),
            Clear(ClearType::FromCursorDown),
            Print(line),
            SetAttribute(Attribute::Dim),
            Print(hint),
            SetAttribute(Attribute::Reset)
        )?;
        for (item, selected) in &menu {
            let mark = if *selected { "> " } else { "  " };
            queue!(out, Print("\r\n"), Print(mark), Print(item))?;
        }
        if !menu.is_empty() {
            queue!(out, MoveUp(menu.len() as u16))?;
        }
        queue!(out, MoveToColumn(column as u16))?;
        out.flush()
    }
}

// เทอร์มินัลที่ไม่บอกขนาดรายงาน 0 ซึ่งจะตัดข้อความจนไม่เหลือ
fn columns() -> std::io::Result<usize> {
    Ok(match terminal::size()?.0 {
        0 => 80,
        cols => cols.into(),
    })
}

/// อ่านหนึ่งบรรทัดจากเทอร์มินัล; None = ผู้ใช้ออก
pub fn read(
    prompt: &str,
    history: &[String],
    completer: Completer,
) -> std::io::Result<Option<String>> {
    struct Raw;
    impl Drop for Raw {
        fn drop(&mut self) {
            // ออกจาก raw mode ทุกทาง รวมถึงตอน error
            let _ = terminal::disable_raw_mode();
        }
    }
    terminal::enable_raw_mode()?;
    let _raw = Raw;
    let mut out = std::io::stdout();
    let mut line = Line::new(history, completer);
    loop {
        line.draw(&mut out, prompt)?;
        let Event::Key(key) = crossterm::event::read()? else {
            continue;
        };
        if key.kind == KeyEventKind::Release {
            continue;
        }
        let outcome = line.key(key);
        match outcome {
            Outcome::Continue => {}
            Outcome::ClearScreen => execute!(out, Clear(ClearType::All), MoveTo(0, 0))?,
            Outcome::Submit(_) | Outcome::Quit => {
                line.menu = None;
                line.search = None;
                line.at = line.buf.len();
                let (text, ..) = line.view(prompt, columns()?);
                execute!(
                    out,
                    MoveToColumn(0),
                    Clear(ClearType::FromCursorDown),
                    Print(text),
                    Print("\r\n")
                )?;
                return Ok(match outcome {
                    Outcome::Submit(text) => Some(text),
                    _ => None,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn complete(head: &str) -> (usize, Vec<String>) {
        let start = head.rfind(' ').map_or(0, |i| i + 1);
        let all = ["tag", "tags", "tasks"];
        let found = all
            .iter()
            .filter(|c| c.starts_with(&head[start..]))
            .map(|c| (*c).to_owned())
            .collect();
        (start, found)
    }

    fn press(line: &mut Line, code: KeyCode, modifiers: KeyModifiers) -> Outcome {
        line.key(KeyEvent::new(code, modifiers))
    }

    const NONE: KeyModifiers = KeyModifiers::NONE;
    const CTRL: KeyModifiers = KeyModifiers::CONTROL;
    const ALT: KeyModifiers = KeyModifiers::ALT;

    fn typed(line: &mut Line, text: &str) {
        for c in text.chars() {
            press(line, KeyCode::Char(c), NONE);
        }
    }

    #[test]
    fn navigation_and_editing_keys() {
        let mut line = Line::new(&[], complete);
        typed(&mut line, "one two");
        press(&mut line, KeyCode::Char('a'), CTRL);
        assert_eq!(line.at, 0);
        press(&mut line, KeyCode::Char('f'), ALT);
        assert_eq!(line.at, 3);
        press(&mut line, KeyCode::Char('f'), CTRL);
        press(&mut line, KeyCode::Right, NONE);
        press(&mut line, KeyCode::Char('b'), CTRL);
        press(&mut line, KeyCode::Left, NONE);
        assert_eq!(line.at, 3);
        press(&mut line, KeyCode::Char('e'), CTRL);
        press(&mut line, KeyCode::Char('b'), ALT);
        assert_eq!(line.at, 4);
        press(&mut line, KeyCode::Char('k'), CTRL);
        assert_eq!(line.text(), "one ");
        press(&mut line, KeyCode::Char('w'), CTRL);
        assert_eq!(line.text(), "");
        typed(&mut line, "one two");
        press(&mut line, KeyCode::Backspace, ALT);
        assert_eq!(line.text(), "one ");
        press(&mut line, KeyCode::Char('u'), CTRL);
        assert_eq!(line.text(), "");
    }

    #[test]
    fn suggestion_mode_keys() {
        let mut line = Line::new(&[], complete);
        typed(&mut line, "ta");
        press(&mut line, KeyCode::Tab, NONE);
        assert!(line.menu.is_some());
        press(&mut line, KeyCode::Down, NONE);
        press(&mut line, KeyCode::Tab, NONE);
        assert_eq!(line.text(), "tags");
        // Escape: เลิกทำออโต้คอมพลีท แล้วครั้งถัดไปล้างข้อความ
        press(&mut line, KeyCode::Esc, NONE);
        assert_eq!(line.text(), "ta");
        press(&mut line, KeyCode::Esc, NONE);
        assert_eq!(line.text(), "");
        // ↓ เมื่อเริ่มป้อนใหม่ = เข้าโหมดคำแนะนำ; Shift+Tab ออก
        press(&mut line, KeyCode::Down, NONE);
        assert!(line.menu.is_some());
        press(&mut line, KeyCode::BackTab, KeyModifiers::SHIFT);
        assert!(line.menu.is_none());
        // → ท้ายบรรทัดรับคำแนะนำแรก; Enter ในโหมดคำแนะนำรับคำแนะนำโดยไม่รัน
        typed(&mut line, "tas");
        press(&mut line, KeyCode::Right, NONE);
        assert_eq!(line.text(), "tasks");
        press(&mut line, KeyCode::Char('u'), CTRL);
        press(&mut line, KeyCode::Tab, NONE);
        press(&mut line, KeyCode::Up, NONE);
        assert_eq!(press(&mut line, KeyCode::Enter, NONE), Outcome::Continue);
        assert_eq!(line.text(), "tasks");
        assert_eq!(
            press(&mut line, KeyCode::Enter, NONE),
            Outcome::Submit("tasks".into())
        );
    }

    #[test]
    fn history_search_and_exit_keys() {
        let history = [
            "files".to_owned(),
            "tasks todo".to_owned(),
            "find".to_owned(),
        ];
        let mut line = Line::new(&history, complete);
        typed(&mut line, "draft");
        press(&mut line, KeyCode::Up, NONE);
        press(&mut line, KeyCode::Char('p'), CTRL);
        assert_eq!(line.text(), "tasks todo");
        press(&mut line, KeyCode::Char('n'), CTRL);
        press(&mut line, KeyCode::Down, NONE);
        assert_eq!(line.text(), "draft");
        press(&mut line, KeyCode::Char('r'), CTRL);
        typed(&mut line, "fi");
        assert_eq!(line.text(), "find");
        press(&mut line, KeyCode::Char('r'), CTRL);
        assert_eq!(line.text(), "files");
        press(&mut line, KeyCode::Esc, NONE);
        assert_eq!(line.text(), "draft");
        assert_eq!(
            press(&mut line, KeyCode::Char('l'), CTRL),
            Outcome::ClearScreen
        );
        assert_eq!(press(&mut line, KeyCode::Char('c'), CTRL), Outcome::Quit);
        assert_eq!(press(&mut line, KeyCode::Char('d'), CTRL), Outcome::Quit);
    }

    // บรรทัดยาวเกินจอเลื่อนแนวนอน; ภาษาไทยนับความกว้างตามที่แสดงจริง
    #[test]
    fn view_stays_on_one_row() {
        let mut line = Line::new(&[], complete);
        typed(&mut line, &"ก".repeat(50));
        let (shown, _, _, column) = line.view("> ", 20);
        assert!(
            column < 20 && shown.chars().count() <= 20,
            "{shown} {column}"
        );
    }
}
