//! The terminal itself: taken over and given back, and how it draws the emoji
//! made of several characters, which not all do alike.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use ratatui::buffer::{Buffer, CellDiffOption};
use ratatui::crossterm::event::{DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture};
use ratatui::crossterm::event::{KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags};
use ratatui::crossterm::{cursor, execute, style::Print, terminal::{Clear, ClearType, EnterAlternateScreen}};
use ratatui::DefaultTerminal;
use unicode_width::UnicodeWidthStr;

/// Whether the keys are told apart as below, to undo it.
static ENHANCED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The terminal taken over; keys told apart as the window tells them
/// (Ctrl+Shift+J, Ctrl+Enter) where the terminal can (kitty's protocol).
pub(super) fn init() -> DefaultTerminal {
    let terminal = ratatui::init();
    look_at_emoji();
    let _ = execute!(std::io::stdout(), Clear(ClearType::All));
    let enhanced = ratatui::crossterm::terminal::supports_keyboard_enhancement().unwrap_or(false)
        && ratatui::crossterm::execute!(std::io::stdout(), PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES)).is_ok();
    ENHANCED.store(enhanced, std::sync::atomic::Ordering::Relaxed);
    // The mouse to click and drag the border of the pages; a paste as one text
    let _ = ratatui::crossterm::execute!(std::io::stdout(), EnableMouseCapture, EnableBracketedPaste);
    terminal
}

pub(super) fn restore() {
    // Sent to a terminal without the protocol, it would be printed
    if ENHANCED.swap(false, std::sync::atomic::Ordering::Relaxed) {
        let _ = ratatui::crossterm::execute!(std::io::stdout(), PopKeyboardEnhancementFlags);
    }
    let _ = ratatui::crossterm::execute!(std::io::stdout(), DisableMouseCapture, DisableBracketedPaste);
    ratatui::restore();
}

/// The screen taken again after another program wrote on it (GPG asking a passphrase).
pub(super) fn retake(terminal: &mut DefaultTerminal) -> std::io::Result<()> {
    execute!(std::io::stdout(), EnterAlternateScreen, Clear(ClearType::All))?;
    // A new one, all to draw: `Terminal::clear` fails when the terminal doesn't tell its cursor
    *terminal = ratatui::Terminal::new(ratatui::backend::CrosstermBackend::new(std::io::stdout()))?;
    Ok(())
}

/// Whether the terminal draws `❤️` (a sign made an emoji) over two columns.
static WIDE_SIGNS: AtomicBool = AtomicBool::new(false);
/// Whether it draws `👩‍💻` (emoji joined) as the two emoji side by side.
static JOINED_APART: AtomicBool = AtomicBool::new(false);

/// See how the terminal draws such emoji: written, then where the cursor went is asked.
fn look_at_emoji() {
    let columns = |s: &str| {
        execute!(std::io::stdout(), cursor::MoveTo(0, 0), Print(s)).ok()?;
        cursor::position().ok().map(|(x, _)| x)
    };
    // No answer: not asked again, each question waits for it
    let Some(sign) = columns("❤️") else { return };
    WIDE_SIGNS.store(sign == 2, Relaxed);
    JOINED_APART.store(columns("👩‍💻").is_some_and(|x| x > 2), Relaxed);
}

/// The emoji of the screen drawn made to take, in this terminal, the columns counted for them.
pub(super) fn fit_emoji(buffer: &mut Buffer) {
    fit(buffer, WIDE_SIGNS.load(Relaxed), JOINED_APART.load(Relaxed));
}

fn fit(buffer: &mut Buffer, wide_signs: bool, joined_apart: bool) {
    for cell in &mut buffer.content {
        // Joined emoji the terminal would draw side by side: the first one alone
        if joined_apart && let Some((first, _)) = cell.symbol().split_once('\u{200d}') {
            let first = first.to_string();
            cell.set_symbol(&first);
        }
        // ratatui writes a space after such a sign, for the terminals drawing it narrow:
        // in the others it moves the rest of the line
        if wide_signs && cell.symbol().contains('\u{fe0f}') && cell.symbol().width() == 2 {
            cell.set_diff_option(CellDiffOption::ForcedWidth(std::num::NonZeroU16::MIN.saturating_add(1)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{layout::Rect, text::Line, widgets::Widget};

    fn drawn(text: &str) -> Buffer {
        let mut b = Buffer::empty(Rect::new(0, 0, 12, 1));
        Line::from(text).render(b.area, &mut b);
        b
    }

    #[test]
    fn emoji_take_the_columns_counted() {
        let before = drawn("abcdefghij");
        let written = |b: &Buffer| before.diff(b).iter().map(|(x, _, c)| (*x, c.symbol().to_string())).collect::<Vec<_>>();
        let mut b = drawn("a❤️b");
        assert!(written(&b).contains(&(2, " ".into())), "ratatui's space, no longer needed here if it is gone");
        fit(&mut b, true, false);
        assert_eq!(written(&b)[..2], [(1, "❤️".into()), (3, "b".into())]);
        let mut b = drawn("a👩‍💻b");
        fit(&mut b, true, false);
        assert_eq!(b[(1, 0)].symbol(), "👩‍💻");
        fit(&mut b, true, true);
        assert_eq!((b[(1, 0)].symbol(), b[(3, 0)].symbol()), ("👩", "b"));
    }
}
