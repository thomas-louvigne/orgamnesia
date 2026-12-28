//! The board drawn: its columns side by side, as many as fit, their cards with
//! their checkboxes; the titles in their emphasis (bold, italic…), as the window shows them.

use orgamnesia_core::{kanban::{self, Card, Tick}, Format, TagSyntax, TodoKeywords};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use super::super::{editor::columns, view, Editor};

/// The narrowest a column gets: the others are then out of sight.
const NARROW: u16 = 24;
const KEYS: &str = " ←↑↓→ choose · Enter edit in the text ";

/// A text in pieces, each in its style.
type Rich = Vec<(String, Style)>;

/// `text` in pieces as the editor reads it (see `kanban::styled`), its emphasis as styles.
fn rich(text: &str, (format, tags): (Format, TagSyntax)) -> Rich {
    kanban::styled(text, format, tags).into_iter().map(|(s, classes)| {
        let style = classes.iter().fold(Style::new(), |st, c| match c.as_str() {
            "em-b" => st.add_modifier(Modifier::BOLD),
            "em-i" => st.add_modifier(Modifier::ITALIC),
            "em-u" => st.add_modifier(Modifier::UNDERLINED),
            "em-s" => st.add_modifier(Modifier::CROSSED_OUT),
            _ => st,
        });
        (s, style)
    }).collect()
}

/// `pieces` cut as `wrapped` cuts their text (`most` lines), each char in its style over `base`.
fn wrapped_rich(pieces: &Rich, width: usize, most: usize, base: Style) -> Vec<Line<'static>> {
    let text: String = pieces.iter().map(|p| p.0.as_str()).collect();
    // The chars `wrapped` keeps, in order: the spaces between words are its own
    let kept: Vec<(char, Style)> = pieces.iter().flat_map(|(s, st)| s.chars().filter(|c| !c.is_whitespace()).map(move |c| (c, *st))).collect();
    let mut at = 0;
    wrapped(&text, width, most).into_iter().map(|l| {
        let mut spans: Vec<Span<'static>> = vec![];
        for c in l.chars() {
            let style = match kept.get(at) { Some((k, st)) if *k == c => { at += 1; base.patch(*st) } _ => base };
            match spans.last_mut() {
                Some(s) if s.style == style => s.content.to_mut().push(c),
                _ => spans.push(Span::styled(c.to_string(), style)),
            }
        }
        Line::from(spans)
    }).collect()
}

/// `text` cut in lines of `width` columns, between words when it can be; `most` at most.
fn wrapped(text: &str, width: usize, most: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let last = lines.len() - 1;
        if !lines[last].is_empty() && columns(&lines[last]) + 1 + columns(word) > width { lines.push(String::new()); }
        else if !lines[last].is_empty() { lines[last].push(' '); }
        for c in word.chars() {
            let last = lines.len() - 1;
            if columns(&lines[last]) + columns(&c.to_string()) > width { lines.push(String::new()); }
            let last = lines.len() - 1;
            lines[last].push(c);
        }
    }
    if lines.len() > most {
        lines.truncate(most);
        let last = &mut lines[most - 1];
        while columns(last) + 1 > width { last.pop(); }
        last.push('…');
    }
    lines
}

/// The checkbox `tick` and its text, `depth` others above it, `width` columns wide.
fn box_lines(tick: Tick, label: &Rich, depth: usize, width: usize) -> Vec<Line<'static>> {
    let space = (depth * 2).min(width / 2);
    let done = tick == Tick::Done;
    let text = if done { Style::new().add_modifier(Modifier::DIM | Modifier::CROSSED_OUT) } else { Style::new() };
    let mark = Style::new().fg(match tick { Tick::Open => Color::Reset, Tick::Partly => Color::Yellow, Tick::Done => Color::Green });
    wrapped_rich(label, width.saturating_sub(space + 4).max(1), 3, text).into_iter().enumerate().map(|(n, l)| {
        let mut spans = vec![Span::raw(" ".repeat(space)), Span::styled(if n == 0 { tick.mark() } else { "   " }, mark), Span::raw(" ")];
        spans.extend(l.spans);
        Line::from(spans)
    }).collect()
}

/// What a card shows, `width` columns wide.
fn card_lines(card: &Card, width: usize, read: (Format, TagSyntax)) -> Vec<Line<'static>> {
    let title = if card.done { Style::new().add_modifier(Modifier::BOLD | Modifier::DIM) } else { Style::new().add_modifier(Modifier::BOLD) };
    let mut label = rich(&card.title, read);
    // Its tasks done, beside its title
    if let (done, all @ 1..) = card.checks() { label.push((format!(" ☑ {done}/{all}"), Style::new().fg(Color::Green))); }
    // Its own box, in Markdown
    let mut lines = match card.tick {
        Some(tick) => box_lines(tick, &label, 0, width).into_iter().map(|l| l.patch_style(title)).collect(),
        None => wrapped_rich(&label, width, 3, title),
    };
    // Its description, two lines at most
    if !card.summary.is_empty() { lines.extend(wrapped_rich(&rich(&card.summary, read), width, 2, Style::new().add_modifier(Modifier::DIM))); }
    for t in &card.tasks {
        lines.extend(box_lines(t.tick, &rich(&t.label, read), t.depth, width));
    }
    let mut details = vec![];
    let mut add = |text: String, color: Color| details.push((text, color));
    // A keyword of its own, not its column's
    if let Some(k) = &card.keyword { add(k.clone(), if card.done { Color::Green } else { Color::Red }); }
    if let Some(p) = card.priority { add(format!("[#{p}]"), Color::Red); }
    if let Some(d) = &card.scheduled { add(format!("⏲ {}", d.date_field()), Color::Cyan); }
    if let Some(d) = &card.deadline { add(format!("! {}", d.date_field()), Color::Yellow); }
    if !card.tags.is_empty() { add(format!(":{}:", card.tags.join(":")), Color::Magenta); }
    for p in &card.people { add(format!("@{p}"), Color::Blue); }
    let mut line: Vec<Span> = vec![];
    let mut used = 0;
    for (text, color) in details {
        let text = wrapped(&text, width, 1).swap_remove(0);
        if used > 0 && used + 1 + columns(&text) > width { lines.push(Line::from(std::mem::take(&mut line))); used = 0; }
        if used > 0 { line.push(Span::raw(" ")); used += 1; }
        used += columns(&text);
        line.push(Span::styled(text, Style::new().fg(color)));
    }
    if !line.is_empty() { lines.push(Line::from(line)); }
    lines
}

/// The board of the editor `e` drawn in `area`.
pub(in super::super) fn draw(f: &mut ratatui::Frame, e: &mut Editor, area: Rect, todo: Option<&TodoKeywords>, tags: TagSyntax, active: bool) {
    let Some(board) = e.board_of(todo) else { return };
    let read = (e.format(), tags);
    let name = view::title_of(&e.path, &e.text());
    let dirty = if e.dirty { " ●" } else { "" };
    let border = if active { Style::new() } else { Style::new().fg(Color::DarkGray) };
    let block = Block::bordered().title(format!(" {name}{dirty} — kanban (beta) ")).title_bottom(Line::from(KEYS).style(Style::new().fg(Color::DarkGray))).border_style(border)
        .title(Line::from(e.switch_label().unwrap_or_default()).right_aligned());
    let inner = block.inner(area);
    f.render_widget(block, area);
    let Some(b) = &mut e.board else { return };
    b.at = board.within(b.at);
    b.tops.resize(board.columns.len(), 0);
    b.column_areas.clear();
    b.card_areas.clear();
    if board.columns.is_empty() {
        f.render_widget(Paragraph::new("No column yet: `* Title` in org-mode, `## Title` in Markdown."), inner);
        return;
    }
    // As many columns as fit, the one chosen among them
    let all = board.columns.len();
    let shown = ((inner.width / NARROW).max(1) as usize).min(all);
    let first = b.at.0.saturating_sub(shown - 1);
    let areas = Layout::horizontal(vec![Constraint::Fill(1); shown]).split(inner);
    for (c, area) in (first..first + shown).zip(areas.iter()) {
        let column = &board.columns[c];
        let color = if column.done { Color::Green } else { Color::Red };
        let more = match (c == first && first > 0, c + 1 == first + shown && c + 1 < all) {
            (true, true) => " ‹›", (true, _) => " ‹", (_, true) => " ›", _ => "",
        };
        let style = Style::new().fg(Color::DarkGray);
        let name = [column.state.as_deref().unwrap_or_default(), &column.title].join(" ");
        let title = Line::from(format!(" {} ({}){more} ", name.trim(), column.cards.len())).style(Style::new().fg(color).add_modifier(Modifier::BOLD));
        let block = Block::bordered().title(title).border_style(style);
        let inside = block.inner(*area);
        f.render_widget(block, *area);
        b.column_areas.push((*area, c));
        let cards: Vec<Vec<Line>> = column.cards.iter().map(|k| card_lines(k, inside.width.max(1) as usize, read)).collect();
        // The card chosen in view, a line between two cards
        b.tops[c] = b.tops[c].min(cards.len().saturating_sub(1));
        if b.at.0 == c && !cards.is_empty() {
            b.tops[c] = b.tops[c].min(b.at.1);
            let height = |from: usize| cards[from..=b.at.1].iter().map(|l| l.len() + 1).sum::<usize>() - 1;
            while b.tops[c] < b.at.1 && height(b.tops[c]) > inside.height as usize { b.tops[c] += 1; }
        }
        let mut y = inside.y;
        for (r, lines) in cards.into_iter().enumerate().skip(b.tops[c]) {
            let left = (inside.y + inside.height).saturating_sub(y);
            if left == 0 { break; }
            let area = Rect { y, height: (lines.len() as u16).min(left), ..inside };
            let chosen = active && b.at == (c, r);
            f.render_widget(Paragraph::new(lines).style(if chosen { Style::new().add_modifier(Modifier::REVERSED) } else { Style::new() }), area);
            b.card_areas.push((area, (c, r)));
            y += area.height + 1;
        }
    }
}
