//! Subtitles in a file beside the video: SubRip (`.srt`) and WebVTT (`.vtt`).

/// A line of subtitles and when it shows, in seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

/// The cues of a `.srt` or `.vtt` file, in order. What is not one (a style, a note) is left out.
pub fn parse_subtitles(text: &str) -> Vec<Cue> {
    let text = text
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let mut cues = Vec::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let Some((from, to)) = line.split_once("-->") else {
            continue;
        };
        // WebVTT places the line after the time.
        let (Some(start), Some(end)) = (time(from), to.split_whitespace().next().and_then(time)) else {
            continue;
        };
        let body: Vec<String> = lines
            .by_ref()
            .take_while(|l| !l.trim().is_empty())
            .map(plain)
            .collect();
        let text = body.join("\n").trim().to_owned();
        if end > start && !text.is_empty() {
            cues.push(Cue { start, end, text });
        }
    }
    cues.sort_by(|a, b| a.start.total_cmp(&b.start));
    cues
}

/// `01:02:03,456`, `02:03.456`.
fn time(s: &str) -> Option<f64> {
    let mut total = 0.0;
    for part in s.trim().split(':') {
        let v: f64 = part.trim().replace(',', ".").parse().ok()?;
        if !(v.is_finite() && v >= 0.0) {
            return None;
        }
        total = total * 60.0 + v;
    }
    Some(total)
}

/// Without the tags (`<i>`, `<c.yellow>`, `{\an8}`) and the entities.
fn plain(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        let end = match c {
            '<' if rest[1..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '/') => rest.find('>'),
            '{' if rest[1..].starts_with('\\') => rest.find('}'),
            _ => None,
        };
        match end {
            Some(e) => rest = &rest[e + 1..],
            None => {
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
}

/// What shows at `time`.
pub(crate) fn text_at(cues: &[Cue], time: f64) -> Option<String> {
    let shown: Vec<&str> = cues
        .iter()
        .take_while(|c| c.start <= time)
        .filter(|c| time < c.end)
        .map(|c| c.text.as_str())
        .collect();
    (!shown.is_empty()).then(|| shown.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srt_and_vtt() {
        let srt = "\u{feff}1\r\n00:00:01,500 --> 00:00:03,000\r\n<i>Hello</i>\r\n{\\an8}3 < 4\r\n\r\n2\r\n01:00:00,000 --> 01:00:01,000\r\nLate\r\n";
        let cues = parse_subtitles(srt);
        assert_eq!(cues.len(), 2);
        assert_eq!((cues[0].start, cues[0].end), (1.5, 3.0));
        assert_eq!(cues[0].text, "Hello\n3 < 4");
        assert_eq!(cues[1].start, 3600.0);
        let vtt = "WEBVTT\n\nNOTE a --> b\n\nid\n00:01.000 --> 00:02.000 align:start\n<c.yellow>A &amp; B</c>\n\n00:01.500 --> 00:04.000\nC\n\nbad --> worse\nx\n";
        let cues = parse_subtitles(vtt);
        assert_eq!(cues.len(), 2);
        assert_eq!(text_at(&cues, 0.9), None);
        assert_eq!(text_at(&cues, 1.7).as_deref(), Some("A & B\nC"));
        assert_eq!(text_at(&cues, 2.0).as_deref(), Some("C"));
    }
}
