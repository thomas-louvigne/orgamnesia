//! A shell in a pseudo-terminal (portable-pty): the user's shell started in a
//! folder, what it writes handed to a callback from a thread of its own, the
//! keys typed written to it, its size changed. The interfaces draw it (xterm.js
//! in the window).

use std::io::{Read, Write};
use std::path::Path;

use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};

/// A running shell; killed when dropped.
pub struct Terminal {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
}

impl Terminal {
    /// `shell` (a program and its arguments; empty: the user's) started in `dir`,
    /// `cols` × `rows`: `output` gets what it writes, then `exited` runs once it is gone.
    pub fn start(
        shell: &str, dir: &Path, cols: u16, rows: u16,
        mut output: impl FnMut(&[u8]) + Send + 'static, exited: impl FnOnce() + Send + 'static,
    ) -> std::io::Result<Self> {
        let pair = native_pty_system().openpty(size(cols, rows)).map_err(other)?;
        let mut words = shell.split_whitespace();
        let mut cmd = match words.next() {
            Some(prog) => { let mut c = CommandBuilder::new(prog); c.args(words); c }
            None => CommandBuilder::new_default_prog(),
        };
        cmd.cwd(dir);
        cmd.env("TERM", "xterm-256color");
        let child = pair.slave.spawn_command(cmd).map_err(other)?;
        // Else the reader never sees the end once the shell is gone
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().map_err(other)?;
        let writer = pair.master.take_writer().map_err(other)?;
        std::thread::spawn(move || {
            let mut buf = [0u8; 8192];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 { break; }
                output(&buf[..n]);
            }
            exited();
        });
        Ok(Self { master: pair.master, writer, child })
    }

    /// Send `data` (the keys typed) to the shell.
    pub fn write(&mut self, data: &[u8]) -> std::io::Result<()> {
        self.writer.write_all(data)?;
        self.writer.flush()
    }

    pub fn resize(&self, cols: u16, rows: u16) -> std::io::Result<()> {
        self.master.resize(size(cols, rows)).map_err(other)
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize { cols: cols.max(1), rows: rows.max(1), pixel_width: 0, pixel_height: 0 }
}

fn other(e: impl std::fmt::Display) -> std::io::Error {
    std::io::Error::other(e.to_string())
}

#[cfg(all(test, unix))]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;

    /// What `shell` writes, started in a new folder, given `input`, until it ends.
    fn run(shell: &str, input: &[u8]) -> String {
        // A folder per shell: tests run in parallel, one would remove the other's
        let dir = crate::testing::folder(&format!("terminal-{}", shell.replace(' ', "_")));
        let (tx, rx) = mpsc::channel();
        let done = tx.clone();
        let mut term = Terminal::start(shell, &dir, 80, 24,
            move |bytes| { let _ = tx.send(Some(bytes.to_vec())); },
            move || { let _ = done.send(None); }).unwrap();
        term.resize(100, 30).unwrap();
        term.write(input).unwrap();
        let mut out = Vec::new();
        while let Some(bytes) = rx.recv_timeout(Duration::from_secs(10)).expect("the shell answers, then exits") {
            out.extend(bytes);
        }
        let _ = std::fs::remove_dir_all(&dir);
        String::from_utf8_lossy(&out).into_owned()
    }

    #[test]
    fn runs_a_command_and_ends_with_the_shell() {
        // The command echoed back is `mark$((40+2))`: `mark42` is the shell's output
        assert!(run("sh", b"echo mark$((40+2)); exit\n").contains("mark42"));
    }

    #[test]
    fn the_users_shell_starts() {
        // Only that it writes: the user's rc may drop keys typed before it is ready
        let dir = crate::testing::folder("terminal-default");
        let (tx, rx) = mpsc::channel();
        let _term = Terminal::start("", &dir, 80, 24, move |_| { let _ = tx.send(()); }, || {}).unwrap();
        rx.recv_timeout(Duration::from_secs(10)).expect("the shell writes its prompt");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_shell_chosen_with_its_arguments() {
        // `sh -i`: the arguments go with the program; `$0` is the shell started
        assert!(run("sh -i", b"echo shell=$0; exit\n").contains("shell=sh"));
    }
}
