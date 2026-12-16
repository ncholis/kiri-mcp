//! Bounded capture of container output, shortened to save tokens.

/// Most characters a tool returns from a container.
pub const MAX_CHARS: usize = 4000;

/// Bytes kept at each end. At 4 bytes per character this always covers
/// `MAX_CHARS`, so the cut made here never shows outside the omitted middle.
const KEEP_BYTES: usize = MAX_CHARS * 4;

/// Part of `MAX_CHARS` set aside for the status line and the headings.
const STATUS_CHARS: usize = 150;

/// Room for the "bytes omitted" line.
const MARKER_CHARS: usize = 50;

/// Keeps the start and end of a stream; memory stays bounded however much a
/// container prints.
#[derive(Default)]
pub struct Capture {
    buf: Vec<u8>,
    total: usize,
}

impl Capture {
    pub fn push(&mut self, bytes: &[u8]) {
        self.total += bytes.len();
        self.buf.extend_from_slice(bytes);
        if self.buf.len() > KEEP_BYTES * 4 {
            self.buf.drain(KEEP_BYTES..self.buf.len() - KEEP_BYTES);
        }
    }

    /// The text in at most `limit` characters, with the middle cut out if needed.
    pub fn render(&self, limit: usize) -> String {
        let text = String::from_utf8_lossy(&self.buf);
        let chars = text.chars().count();
        if chars <= limit {
            return text.trim_end().to_owned();
        }
        let keep = limit.saturating_sub(MARKER_CHARS);
        let at = |n: usize| text.char_indices().nth(n).map_or(text.len(), |(i, _)| i);
        let head = &text[..at(keep / 2)];
        let tail = &text[at(chars - (keep - keep / 2))..];
        let omitted = self.total.saturating_sub(head.len() + tail.len());
        format!("{head}\n[... {omitted} bytes omitted ...]\n{tail}")
    }

    fn chars(&self) -> usize {
        String::from_utf8_lossy(&self.buf).chars().count()
    }
}

/// The result of a command, in at most `MAX_CHARS` characters.
pub fn report(status: &str, stdout: &Capture, stderr: &Capture) -> String {
    let (stdout, stderr) = render_pair(stdout, stderr, MAX_CHARS - STATUS_CHARS);
    let mut text = status.to_owned();
    for (name, output) in [("stdout", stdout), ("stderr", stderr)] {
        if !output.is_empty() {
            text.push_str(&format!("\n--- {name} ---\n{output}"));
        }
    }
    text
}

/// Renders stdout and stderr within `limit` characters together. Each is sure
/// of half; what one does not use goes to the other.
fn render_pair(stdout: &Capture, stderr: &Capture, limit: usize) -> (String, String) {
    let share = |other: &Capture| (limit / 2).max(limit.saturating_sub(other.chars()));
    (stdout.render(share(stderr)), stderr.render(share(stdout)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn capture(text: &str) -> Capture {
        let mut c = Capture::default();
        c.push(text.as_bytes());
        c
    }

    #[test]
    fn short_output_is_untouched() {
        assert_eq!(capture("héllo\n").render(100), "héllo");
    }

    #[test]
    fn long_output_keeps_both_ends_within_the_limit() {
        let mut c = Capture::default();
        c.push(b"START");
        for _ in 0..100_000 {
            c.push("é€".as_bytes());
        }
        c.push(b"END");
        assert!(c.buf.len() <= KEEP_BYTES * 4);

        let text = c.render(MAX_CHARS);
        assert!(text.chars().count() <= MAX_CHARS);
        assert!(text.starts_with("START") && text.ends_with("END"));
        assert!(text.contains("bytes omitted"));
        assert!(!text.contains('\u{FFFD}'));
    }

    #[test]
    fn streams_share_the_limit() {
        let (long, short) = (capture(&"x".repeat(9000)), capture("oops"));
        let (out, err) = render_pair(&long, &short, 1000);
        assert_eq!(err, "oops");
        assert!(out.len() > 900 && out.len() + err.len() <= 1000);

        let (out, err) = render_pair(&long, &long, 1000);
        assert!(out.len() <= 500 && err.len() <= 500);
    }
}
