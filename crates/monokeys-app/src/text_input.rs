use crate::{navigation::Navigable, theme::Theme};
use gpui::{
    App, Bounds, ClipboardItem, ElementId, FocusHandle, InputHandler, KeyDownEvent, Keystroke,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString,
    Stateful, TextAlign, TextRun, UTF16Selection, Window, canvas, div, fill, point, prelude::*, px,
    size,
};
use std::{cell::RefCell, ops::Range, rc::Rc};

#[derive(Clone, Copy, Debug, Default)]
struct Selection {
    anchor: usize,
    cursor: usize,
    dragging: bool,
}

impl Selection {
    fn clamped(self, text: &str) -> Self {
        Self {
            anchor: clamp_boundary(text, self.anchor),
            cursor: clamp_boundary(text, self.cursor),
            dragging: self.dragging,
        }
    }

    fn range(self) -> (usize, usize) {
        if self.anchor <= self.cursor {
            (self.anchor, self.cursor)
        } else {
            (self.cursor, self.anchor)
        }
    }

    fn is_empty(self) -> bool {
        self.anchor == self.cursor
    }
}

thread_local! {
    static SELECTIONS: RefCell<Vec<(FocusHandle, Selection)>> = const { RefCell::new(Vec::new()) };
}

fn clamp_boundary(text: &str, mut index: usize) -> usize {
    index = index.min(text.len());
    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

fn prev_boundary(text: &str, index: usize) -> usize {
    let mut i = clamp_boundary(text, index);
    if i == 0 {
        return 0;
    }
    i -= 1;
    while i > 0 && !text.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn next_boundary(text: &str, index: usize) -> usize {
    let mut i = clamp_boundary(text, index);
    if i >= text.len() {
        return text.len();
    }
    i += 1;
    while i < text.len() && !text.is_char_boundary(i) {
        i += 1;
    }
    i
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn prev_word(text: &str, index: usize) -> usize {
    let mut i = clamp_boundary(text, index);
    while i > 0 {
        let p = prev_boundary(text, i);
        if text[p..i].chars().all(|c| !is_word_char(c)) {
            i = p;
        } else {
            break;
        }
    }
    while i > 0 {
        let p = prev_boundary(text, i);
        if text[p..i].chars().all(is_word_char) {
            i = p;
        } else {
            break;
        }
    }
    i
}

fn next_word(text: &str, index: usize) -> usize {
    let mut i = clamp_boundary(text, index);
    while i < text.len() {
        let n = next_boundary(text, i);
        if text[i..n].chars().all(|c| !is_word_char(c)) {
            i = n;
        } else {
            break;
        }
    }
    while i < text.len() {
        let n = next_boundary(text, i);
        if text[i..n].chars().all(is_word_char) {
            i = n;
        } else {
            break;
        }
    }
    i
}

fn word_range_at(text: &str, index: usize) -> (usize, usize) {
    let i = clamp_boundary(text, index);
    let mut start = i;
    while start > 0 {
        let p = prev_boundary(text, start);
        if text[p..start].chars().all(is_word_char) {
            start = p;
        } else {
            break;
        }
    }
    let mut end = i;
    while end < text.len() {
        let n = next_boundary(text, end);
        if text[end..n].chars().all(is_word_char) {
            end = n;
        } else {
            break;
        }
    }
    (start, end)
}

fn get_selection(id: &FocusHandle, text: &str) -> Selection {
    SELECTIONS.with(|list| {
        list.borrow()
            .iter()
            .find(|(handle, _)| handle == id)
            .map(|(_, sel)| sel.clamped(text))
            .unwrap_or(Selection {
                anchor: text.len(),
                cursor: text.len(),
                dragging: false,
            })
    })
}

fn set_selection(id: &FocusHandle, sel: Selection) {
    SELECTIONS.with(|list| {
        let mut list = list.borrow_mut();
        if let Some((_, existing)) = list.iter_mut().find(|(handle, _)| handle == id) {
            *existing = sel;
        } else {
            list.push((id.clone(), sel));
        }
    });
}

pub fn select_all(focus: &FocusHandle, text: &str) {
    set_selection(
        focus,
        Selection {
            anchor: 0,
            cursor: text.len(),
            dragging: false,
        },
    );
}

pub fn forget_selection(focus: &FocusHandle) {
    SELECTIONS.with_borrow_mut(|list| list.retain(|(handle, _)| handle != focus));
}

const PLAIN_LETTERS: [(&str, char); 18] = [
    ("áàãâäå", 'a'),
    ("ÁÀÃÂÄÅ", 'A'),
    ("éèêë", 'e'),
    ("ÉÈÊË", 'E'),
    ("íìîï", 'i'),
    ("ÍÌÎÏ", 'I'),
    ("óòõôö", 'o'),
    ("ÓÒÕÔÖ", 'O'),
    ("úùûü", 'u'),
    ("ÚÙÛÜ", 'U'),
    ("ç", 'c'),
    ("Ç", 'C'),
    ("ñ", 'n'),
    ("Ñ", 'N'),
    ("“”", '"'),
    ("‘’", '\''),
    ("–—", '-'),
    ("\n\t\u{a0}", ' '),
];

fn plain(letter: char) -> Option<char> {
    if (' '..='~').contains(&letter) {
        return Some(letter);
    }
    PLAIN_LETTERS
        .iter()
        .find(|(accented, _)| accented.contains(letter))
        .map(|(_, plain)| *plain)
}

pub fn ascii(text: &str) -> String {
    accepted(text, true)
}

fn accepted(text: &str, ascii_only: bool) -> String {
    text.chars()
        .filter_map(|letter| match letter {
            _ if ascii_only => plain(letter),
            '\n' | '\t' => Some(' '),
            _ => (!letter.is_control()).then_some(letter),
        })
        .collect()
}

pub fn insert_text(text: &mut String, focus: &FocusHandle, inserted: &str) {
    let (start, end) = get_selection(focus, text).range();
    text.replace_range(start..end, inserted);
    let next = start + inserted.len();
    set_selection(
        focus,
        Selection {
            anchor: next,
            cursor: next,
            dragging: false,
        },
    );
}

pub fn edit_text(
    text: &mut String,
    focus: &FocusHandle,
    event: &KeyDownEvent,
    cx: &mut App,
    ascii_only: bool,
) -> bool {
    let mut selection = get_selection(focus, text);
    let keystroke = &event.keystroke;
    let modifiers = keystroke.modifiers;
    let command = modifiers.platform || modifiers.control;
    let (start, end) = selection.range();
    let before = |text: &str| match (command, modifiers.alt) {
        (true, _) => 0,
        (_, true) => prev_word(text, selection.cursor),
        _ => prev_boundary(text, selection.cursor),
    };
    let after = |text: &str| match (command, modifiers.alt) {
        (true, _) => text.len(),
        (_, true) => next_word(text, selection.cursor),
        _ => next_boundary(text, selection.cursor),
    };
    let collapses = !selection.is_empty() && !modifiers.shift && !command;
    let target = match keystroke.key.as_str() {
        "left" if collapses => start,
        "right" if collapses => end,
        "left" => before(text),
        "right" => after(text),
        "home" => 0,
        "end" => text.len(),
        "a" if command => {
            select_all(focus, text);
            return true;
        }
        "c" | "x" if command => {
            if !selection.is_empty() {
                cx.write_to_clipboard(ClipboardItem::new_string(text[start..end].to_owned()));
                if keystroke.key == "x" {
                    insert_text(text, focus, "");
                }
            }
            return true;
        }
        "v" if command => {
            let pasted = cx.read_from_clipboard().and_then(|item| item.text());
            let pasted = accepted(&pasted.unwrap_or_default(), ascii_only);
            if !pasted.is_empty() {
                insert_text(text, focus, &pasted);
            }
            return true;
        }
        key @ ("backspace" | "delete") => {
            if selection.is_empty() {
                selection.anchor = if key == "backspace" {
                    before(text)
                } else {
                    after(text)
                };
                set_selection(focus, selection);
            }
            insert_text(text, focus, "");
            return true;
        }
        _ if command => return false,
        _ => {
            let typed = keystroke.key_char.as_deref().unwrap_or_default();
            if typed.chars().any(char::is_control) {
                return false;
            }
            let typed = accepted(typed, ascii_only);
            if typed.is_empty() {
                return false;
            }
            insert_text(text, focus, &typed);
            return true;
        }
    };
    selection.cursor = target;
    if !modifiers.shift {
        selection.anchor = target;
    }
    set_selection(focus, selection);
    true
}

const LINE_BREAK: &str = "⏎";

fn shown_index(text: &str, index: usize) -> usize {
    index + text[..index].matches('\n').count() * (LINE_BREAK.len() - 1)
}

fn text_index(text: &str, shown: usize) -> usize {
    text.char_indices()
        .map(|(index, _)| index)
        .chain([text.len()])
        .take_while(|index| shown_index(text, *index) <= shown)
        .last()
        .unwrap_or(0)
}

fn utf16_length(text: &str) -> usize {
    text.encode_utf16().count()
}

fn index_from_utf16(text: &str, wanted: usize) -> usize {
    let mut units = 0;
    for (index, letter) in text.char_indices() {
        if units >= wanted {
            return index;
        }
        units += letter.len_utf16();
    }
    text.len()
}

thread_local! {
    static COMPOSING: RefCell<Option<(FocusHandle, String)>> = const { RefCell::new(None) };
}

fn composing(focus: &FocusHandle) -> Option<String> {
    COMPOSING.with_borrow(|composing| {
        let (field, text) = composing.as_ref()?;
        (field == focus).then(|| text.clone())
    })
}

type OnKey = Rc<dyn Fn(&KeyDownEvent, &mut Window, &mut App)>;

struct Composer {
    focus: FocusHandle,
    text: String,
    caret: Bounds<Pixels>,
    on_key: OnKey,
}

impl InputHandler for Composer {
    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut App,
    ) -> Option<UTF16Selection> {
        let selection = get_selection(&self.focus, &self.text);
        let (start, end) = selection.range();
        Some(UTF16Selection {
            range: utf16_length(&self.text[..start])..utf16_length(&self.text[..end]),
            reversed: selection.cursor < selection.anchor,
        })
    }

    fn marked_text_range(&mut self, _: &mut Window, _: &mut App) -> Option<Range<usize>> {
        let marked = composing(&self.focus)?;
        let (start, _) = get_selection(&self.focus, &self.text).range();
        let start = utf16_length(&self.text[..start]);
        Some(start..start + utf16_length(&marked))
    }

    fn text_for_range(
        &mut self,
        range: Range<usize>,
        _: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut App,
    ) -> Option<String> {
        let start = index_from_utf16(&self.text, range.start);
        let end = index_from_utf16(&self.text, range.end);
        self.text.get(start..end).map(str::to_owned)
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut App,
    ) {
        let was_composing = composing(&self.focus).is_some();
        COMPOSING.set(None);
        if let Some(range) = range.filter(|_| !was_composing) {
            set_selection(
                &self.focus,
                Selection {
                    anchor: index_from_utf16(&self.text, range.start),
                    cursor: index_from_utf16(&self.text, range.end),
                    dragging: false,
                },
            );
        }
        if !text.is_empty() {
            let event = KeyDownEvent {
                keystroke: Keystroke {
                    key_char: Some(text.to_owned()),
                    ..Keystroke::default()
                },
                is_held: false,
                prefer_character_input: false,
            };
            (self.on_key)(&event, window, cx);
        }
        window.refresh();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        window: &mut Window,
        _: &mut App,
    ) {
        COMPOSING.set((!text.is_empty()).then(|| (self.focus.clone(), text.to_owned())));
        window.refresh();
    }

    fn unmark_text(&mut self, window: &mut Window, _: &mut App) {
        COMPOSING.set(None);
        window.refresh();
    }

    fn bounds_for_range(
        &mut self,
        _: Range<usize>,
        _: &mut Window,
        _: &mut App,
    ) -> Option<Bounds<Pixels>> {
        Some(self.caret)
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut App,
    ) -> Option<usize> {
        None
    }
}

type TextLayout = (Bounds<Pixels>, gpui::ShapedLine, Pixels);

pub fn render_text_field(
    theme: &Theme,
    id: impl Into<ElementId>,
    focus: &FocusHandle,
    text: &str,
    hint: impl Into<SharedString>,
    window: &Window,
    on_key: impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static,
) -> Stateful<gpui::Div> {
    let focused = focus.is_focused(window);
    let focus_down = focus.clone();
    let focus_move = focus.clone();
    let focus_up = focus.clone();
    let handle = focus.clone();
    let field = focus.clone();
    let on_key: OnKey = Rc::new(on_key);
    let composed = on_key.clone();
    let marked = composing(focus).unwrap_or_default();
    let text_owned = text.to_owned();
    let hint_text: SharedString = hint.into();
    let selection = get_selection(focus, &text_owned);
    let theme = *theme;

    let layout_cell: Rc<RefCell<Option<TextLayout>>> = Rc::new(RefCell::new(None));

    let layout_down = layout_cell.clone();
    let text_down = text_owned.clone();
    let layout_move = layout_cell.clone();
    let text_move = text_owned.clone();
    let layout_paint = layout_cell;
    let text_paint = text_owned;
    let shows_hint = text_paint.is_empty() && marked.is_empty();
    let (start, end) = selection.range();
    let selected = (
        shown_index(&text_paint, start),
        shown_index(&text_paint, end),
    );
    let caret_index = shown_index(&text_paint, selection.cursor) + marked.len();
    let mut display = text_paint.replace('\n', LINE_BREAK);
    display.insert_str(shown_index(&text_paint, selection.cursor), &marked);
    let display = if shows_hint {
        hint_text
    } else {
        SharedString::from(display)
    };

    let hit_index = |layout: &Option<TextLayout>, mouse_x: Pixels, s: &str| -> usize {
        if let Some((bounds, shaped, scroll_x)) = layout.as_ref() {
            let rel_x = (mouse_x - bounds.origin.x + *scroll_x).max(px(0.));
            text_index(s, shaped.closest_index_for_x(rel_x))
        } else {
            s.len()
        }
    };

    div()
        .id(id)
        .min_w_0()
        .h(px(32.))
        .px_3()
        .flex()
        .items_center()
        .rounded(px(10.))
        .bg(theme.control)
        .border_1()
        .border_color(if focused { theme.accent } else { theme.border })
        .cursor_text()
        .overflow_hidden()
        .whitespace_nowrap()
        .track_focus(&focus.clone().tab_stop(true))
        .reports_focus()
        .on_mouse_down(
            MouseButton::Left,
            move |event: &MouseDownEvent, window, cx| {
                window.focus(&handle, cx);
                COMPOSING.set(None);
                let idx = hit_index(&layout_down.borrow(), event.position.x, &text_down);
                let mut sel = get_selection(&focus_down, &text_down);
                if event.click_count >= 3 {
                    sel.anchor = 0;
                    sel.cursor = text_down.len();
                    sel.dragging = false;
                } else if event.click_count == 2 {
                    let (s, e) = word_range_at(&text_down, idx);
                    sel.anchor = s;
                    sel.cursor = e;
                    sel.dragging = false;
                } else if event.modifiers.shift {
                    sel.cursor = idx;
                    sel.dragging = true;
                } else {
                    sel.anchor = idx;
                    sel.cursor = idx;
                    sel.dragging = true;
                }
                set_selection(&focus_down, sel);
                window.refresh();
            },
        )
        .on_mouse_move(move |event: &MouseMoveEvent, window, _| {
            if event.pressed_button == Some(MouseButton::Left) {
                let mut sel = get_selection(&focus_move, &text_move);
                if sel.dragging {
                    sel.cursor = hit_index(&layout_move.borrow(), event.position.x, &text_move);
                    set_selection(&focus_move, sel);
                    window.refresh();
                }
            }
        })
        .on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, _, _| {
            SELECTIONS.with(|list| {
                if let Some((_, sel)) = list.borrow_mut().iter_mut().find(|(h, _)| h == &focus_up) {
                    sel.dragging = false;
                }
            });
        })
        .on_key_down(move |event, window, cx| on_key(event, window, cx))
        .child(
            canvas(
                move |bounds, window, _| {
                    let style = window.text_style();
                    let font_size = style.font_size.to_pixels(window.rem_size());
                    let color = if shows_hint { theme.muted } else { theme.text };
                    let run = TextRun {
                        len: display.len(),
                        font: style.font(),
                        color,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    let shaped =
                        window
                            .text_system()
                            .shape_line(display.clone(), font_size, &[run], None);
                    let cursor_x = shaped.x_for_index(if shows_hint { 0 } else { caret_index });
                    let avail = bounds.size.width.max(px(1.));
                    let scroll_x = if focused && cursor_x > avail - px(4.) {
                        cursor_x - avail + px(6.)
                    } else {
                        px(0.)
                    };
                    *layout_paint.borrow_mut() = Some((bounds, shaped.clone(), scroll_x));
                    (shaped, font_size, scroll_x, cursor_x)
                },
                move |bounds, (shaped, font_size, scroll_x, cursor_x), window, cx| {
                    let line_height = window.line_height();
                    let text_y = bounds.origin.y + (bounds.size.height - line_height) / 2.;
                    let origin = point(bounds.origin.x - scroll_x, text_y);

                    if focused && !selection.is_empty() {
                        let x0 = shaped.x_for_index(selected.0);
                        let x1 = shaped.x_for_index(selected.1);
                        let sel_bounds = Bounds::new(
                            point(bounds.origin.x + x0 - scroll_x, text_y),
                            size((x1 - x0).max(px(2.)), line_height),
                        );
                        window.paint_quad(fill(sel_bounds, theme.accent.opacity(0.32)));
                    }

                    shaped
                        .paint(origin, line_height, TextAlign::Left, None, window, cx)
                        .ok();

                    let caret = Bounds::new(
                        point(bounds.origin.x + cursor_x - scroll_x, text_y + px(1.)),
                        size(px(1.5), (font_size + px(3.)).min(bounds.size.height)),
                    );
                    if focused && selection.is_empty() {
                        window.paint_quad(fill(caret, theme.accent));
                    }
                    let composer = Composer {
                        focus: field.clone(),
                        text: text_paint.clone(),
                        caret,
                        on_key: composed.clone(),
                    };
                    window.handle_input(&field, composer, cx);
                },
            )
            .size_full(),
        )
}
