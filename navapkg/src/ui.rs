//! Terminal styling that matches the Nava terminal look:
//!   fetching  editor 2.4.1  ████████████████████  96%
//!   ✓ installed in 1.2 s

use std::io::{IsTerminal, Write};

pub struct Style {
    pub color: bool,
}

impl Style {
    pub fn detect() -> Self {
        let color = std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none();
        Style { color }
    }
    fn paint(&self, code: &str, s: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{s}\x1b[0m")
        } else {
            s.to_string()
        }
    }
    pub fn dim(&self, s: &str) -> String {
        self.paint("38;5;245", s)
    }
    pub fn bold(&self, s: &str) -> String {
        self.paint("1", s)
    }
    pub fn accent(&self, s: &str) -> String {
        // Nava periwinkle #7b8cf0
        self.paint("38;2;123;140;240", s)
    }
    pub fn ok(&self, s: &str) -> String {
        // Nava mint #4fc79a
        self.paint("38;2;79;199;154", s)
    }
    pub fn err(&self, s: &str) -> String {
        self.paint("38;2;240;128;150", s)
    }

    pub fn progress(&self, verb: &str, label: &str, done: u64, total: u64) {
        const W: usize = 22;
        let pct = if total == 0 { 100 } else { (done * 100 / total).min(100) } as usize;
        let filled = pct * W / 100;
        let bar = format!("{}{}", "█".repeat(filled), " ".repeat(W - filled));
        let mut out = std::io::stdout();
        if self.color {
            let _ = write!(
                out,
                "\r\x1b[2K{}  {}  {} {:>3}%",
                self.dim(&format!("{verb:<8}")),
                self.bold(label),
                self.accent(&bar),
                pct
            );
        } else if done == total {
            let _ = write!(out, "{verb:<8}  {label}  {pct}%");
        }
        let _ = out.flush();
    }

    pub fn progress_end(&self) {
        println!();
    }

    pub fn success(&self, msg: &str) {
        println!("{}", self.ok(&format!("✓ {msg}")));
    }

    pub fn step(&self, verb: &str, msg: &str) {
        println!("{}  {}", self.dim(&format!("{verb:<8}")), msg);
    }
}
