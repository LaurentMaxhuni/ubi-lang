//! How the `ubi` command looks in a terminal.
//!
//! Everything starts plain, so pipes, files, tests and packaged apps get the
//! same bytes as before. Only `ubi` itself calls [`detect`].

use std::io::IsTerminal;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Stable text for other programs.
    Plain,
    /// Laid out for a person, without color.
    Mono,
    Color,
}

static STDOUT: AtomicU8 = AtomicU8::new(0);
static STDERR: AtomicU8 = AtomicU8::new(0);

/// Looks once at where output goes. Call this only from the `ubi` command.
pub fn detect() {
    let plain = std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty());
    let term = std::env::var_os("TERM");
    let dumb = term.as_deref().is_some_and(|term| term == "dumb");
    for (cell, terminal, error) in [
        (&STDOUT, std::io::stdout().is_terminal(), false),
        (&STDERR, std::io::stderr().is_terminal(), true),
    ] {
        let color = !plain && !dumb && (escapes(error) || (cfg!(windows) && term.is_some()));
        cell.store(
            match (terminal, color) {
                (false, _) => 0,
                (true, false) => 1,
                (true, true) => 2,
            },
            Ordering::Relaxed,
        );
    }
}

fn load(cell: &AtomicU8) -> Style {
    match cell.load(Ordering::Relaxed) {
        0 => Style::Plain,
        1 => Style::Mono,
        _ => Style::Color,
    }
}

pub fn stdout() -> Style {
    load(&STDOUT)
}

pub fn stderr() -> Style {
    load(&STDERR)
}

/// Older Windows consoles print escapes as text until a program asks for them.
#[cfg(windows)]
fn escapes(error: bool) -> bool {
    type Handle = *mut std::ffi::c_void;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(which: u32) -> Handle;
        fn GetConsoleMode(handle: Handle, mode: *mut u32) -> i32;
        fn SetConsoleMode(handle: Handle, mode: u32) -> i32;
    }
    const STD_OUTPUT: u32 = -11_i32 as u32;
    const STD_ERROR: u32 = -12_i32 as u32;
    const VIRTUAL_TERMINAL: u32 = 4;
    let mut mode = 0;
    // SAFETY: the handle belongs to this process and `mode` outlives the call.
    unsafe {
        let handle = GetStdHandle(if error { STD_ERROR } else { STD_OUTPUT });
        GetConsoleMode(handle, &mut mode) != 0
            && SetConsoleMode(handle, mode | VIRTUAL_TERMINAL) != 0
    }
}

#[cfg(not(windows))]
fn escapes(_: bool) -> bool {
    true
}

impl Style {
    /// Whether a person is reading.
    pub fn pretty(self) -> bool {
        self != Self::Plain
    }

    fn paint(self, code: &str, text: &str) -> String {
        if self == Self::Color && !text.is_empty() {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_owned()
        }
    }

    /// The website's blue, from the 256 colors every common terminal has.
    pub fn accent(self, text: &str) -> String {
        self.paint("38;5;69", text)
    }

    pub fn bold(self, text: &str) -> String {
        self.paint("1", text)
    }

    pub fn dim(self, text: &str) -> String {
        self.paint("2", text)
    }

    pub fn good(self, text: &str) -> String {
        self.paint("32", text)
    }

    pub fn warn(self, text: &str) -> String {
        self.paint("33", text)
    }

    pub fn bad(self, text: &str) -> String {
        self.paint("1;31", text)
    }

    /// The Ubi mark beside a title, with labelled rows and a closing hint.
    pub fn banner(self, title: &str, rows: &[(&str, &str)], hint: &str) -> String {
        let version = format!(
            "{} {}",
            self.bold("Ubi"),
            self.dim(env!("CARGO_PKG_VERSION"))
        );
        let mut text = String::from("\n");
        for (mark, side) in [
            ("███    ███", ""),
            ("███    ███", version.as_str()),
            ("███▄  ▄███", title),
            (" ▀██████▀", ""),
        ] {
            text.push_str(&format!("  {}", self.accent(mark)));
            if !side.is_empty() {
                text.push_str(&format!("   {side}"));
            }
            text.push('\n');
        }
        let width = rows.iter().map(|(label, _)| label.len()).max().unwrap_or(0);
        if !rows.is_empty() {
            text.push('\n');
        }
        for (label, value) in rows {
            let label = self.dim(&format!("{label:width$}"));
            text.push_str(&format!("  {label}   {value}\n"));
        }
        if !hint.is_empty() {
            text.push_str(&format!("\n  {}\n", self.dim(hint)));
        }
        text
    }

    /// One finished step.
    pub fn done(self, text: &str) -> String {
        format!("{} {text}", self.good("✓"))
    }

    /// Something worth knowing that did not stop the work.
    pub fn notice(self, text: &str) -> String {
        format!("{} {text}", self.warn("!"))
    }

    /// Something that failed.
    pub fn failed(self, text: &str) -> String {
        format!("{} {text}", self.bad("✗ error:"))
    }
}

/// Reports to stderr. `plain` is the stable text used outside a terminal.
pub fn report_done(plain: &str, text: &str) {
    let style = stderr();
    if style.pretty() {
        eprintln!("{}", style.done(text));
    } else {
        eprintln!("{plain}");
    }
}

pub fn report_notice(plain: &str, text: &str) {
    let style = stderr();
    if style.pretty() {
        eprintln!("{}", style.notice(text));
    } else {
        eprintln!("{plain}");
    }
}

pub fn report_failed(plain: &str, text: &str) {
    let style = stderr();
    if style.pretty() {
        eprintln!("{}", style.failed(text));
    } else {
        eprintln!("{plain}");
    }
}

/// `850 ms` or `1.6 s`.
pub fn elapsed(since: std::time::Instant) -> String {
    let time = since.elapsed();
    if time.as_millis() < 1000 {
        format!("{} ms", time.as_millis())
    } else {
        format!("{:.1} s", time.as_secs_f64())
    }
}

/// The source line under a location, with the span underlined. `None` when the
/// line is too long to underline without wrapping.
pub fn excerpt(style: Style, source: &[u8], start: usize, end: usize) -> Option<String> {
    let first = source
        .get(..start)?
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |i| i + 1);
    let last = source[start..]
        .iter()
        .position(|&b| b == b'\n')
        .map_or(source.len(), |i| start + i);
    // Source text is untrusted, so control characters never reach the terminal.
    let clean = |bytes: &[u8]| -> String {
        String::from_utf8_lossy(bytes)
            .trim_end_matches('\r')
            .chars()
            .flat_map(|c| std::iter::repeat_n(c, if c == '\t' { 4 } else { 1 }))
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect()
    };
    let line = clean(&source[first..last]);
    if line.trim().is_empty() || line.chars().count() > 100 {
        return None;
    }
    let before = clean(&source[first..start]).chars().count();
    let marked = clean(&source[start..end.clamp(start, last)])
        .chars()
        .count()
        .max(1);
    let number = (1 + source[..first].iter().filter(|&&b| b == b'\n').count()).to_string();
    let gutter = " ".repeat(number.len());
    let bar = style.dim("│");
    Some(format!(
        "  {} {bar} {line}\n  {gutter} {bar} {}{}\n",
        style.dim(&number),
        " ".repeat(before),
        style.accent(&"^".repeat(marked)),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_is_plain_until_the_command_asks() {
        assert_eq!((stdout(), stderr()), (Style::Plain, Style::Plain));
    }

    #[test]
    fn color_is_only_added_for_color_terminals() {
        assert_eq!(Style::Mono.accent("hi"), "hi");
        assert_eq!(Style::Color.accent("hi"), "\x1b[38;5;69mhi\x1b[0m");
        let mono = Style::Mono.banner("app", &[("Local", "http://x/"), ("On", "web")], "Stop");
        assert!(!mono.contains('\x1b'));
        assert!(mono.contains("Local   http://x/\n"));
        assert!(mono.contains("On      web\n"));
        // Links stay free of escapes so terminals can open them.
        assert!(Style::Color
            .banner("app", &[("Local", "http://x/")], "")
            .contains("   http://x/\n"));
    }

    #[test]
    fn excerpts_underline_the_span() {
        let source = b"one\n\tlet x = missing;\r\nthree";
        let start = 13;
        let text = excerpt(Style::Mono, source, start, start + 7).unwrap();
        assert_eq!(
            text,
            "  2 │     let x = missing;\n    │             ^^^^^^^\n"
        );
        // A span over several lines stops at the first one.
        let long = excerpt(Style::Mono, source, start, source.len()).unwrap();
        assert!(long.ends_with("^^^^^^^^\n"), "{long}");
    }

    #[test]
    fn excerpts_never_forward_control_characters() {
        let text = excerpt(Style::Mono, b"a \x1b[31m b", 0, 1).unwrap();
        assert!(!text.contains('\x1b'));
        assert!(excerpt(Style::Mono, &[b'x'; 200], 0, 1).is_none());
        assert!(excerpt(Style::Mono, b"abc", 9, 10).is_none());
    }
}
