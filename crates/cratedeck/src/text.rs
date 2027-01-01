//! Reply texts and message parsing, copied from the Java bot (see docs/parity.md).

use std::time::Duration;

pub const SUCCESS: &str = "🎶";
pub const WARNING: &str = "💡";
pub const ERROR: &str = "🚫";
pub const LOADING: &str = "⌚";

/// Discord refuses longer messages.
const MESSAGE_LIMIT: usize = 2000;

/// Stops replies from pinging everyone and from reversing the text direction, and keeps them
/// short enough to be sent.
pub fn filter(text: &str) -> String {
    let text = text
        .replace('\u{202E}', "")
        .replace("@everyone", "@\u{0435}veryone") // Cyrillic е
        .replace("@here", "@h\u{0435}re");
    let text = text.trim();
    if text.chars().count() <= MESSAGE_LIMIT {
        text.to_owned()
    } else {
        text.chars().take(MESSAGE_LIMIT - 1).chain(['…']).collect()
    }
}

/// `MM:SS`, `H:MM:SS`, `LIVE`, or `?:??` when a file's length is not known.
pub fn length(duration: Option<Duration>, is_live: bool) -> String {
    if is_live {
        return "LIVE".to_owned();
    }
    let Some(duration) = duration else {
        return "?:??".to_owned();
    };
    let total = (duration.as_millis() + 500) / 1000;
    let (hours, minutes, seconds) = (total / 3600, total / 60 % 60, total % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    }
}

/// The part of `content` that is the prefix, if the message starts with it.
pub fn matched_prefix<'a>(content: &'a str, prefix: &str, bot_id: u64) -> Option<&'a str> {
    if prefix == "@mention" {
        let rest = content.strip_prefix("<@")?;
        let rest = rest.strip_prefix('!').unwrap_or(rest);
        let rest = rest.strip_prefix(&bot_id.to_string())?.strip_prefix('>')?;
        Some(&content[..content.len() - rest.len()])
    } else {
        let head = content.get(..prefix.len())?;
        (head.to_lowercase() == prefix.to_lowercase()).then_some(head)
    }
}

/// `<https://…>` hides Discord's preview; the brackets are not part of the link.
pub fn unbracket(input: &str) -> &str {
    input
        .strip_prefix('<')
        .and_then(|inner| inner.strip_suffix('>'))
        .unwrap_or(input)
}

/// The short reason from a yt-dlp error line, fit to show in a channel.
pub fn reason(line: &str) -> String {
    let line = line.strip_prefix("ERROR:").unwrap_or(line).trim();
    // "[youtube] dQw4w9WgXcQ: Video unavailable" -> "Video unavailable"
    let line = line
        .strip_prefix('[')
        .and_then(|rest| rest.split_once("] "))
        .map_or(line, |(_, rest)| {
            rest.split_once(": ").map_or(rest, |(_, text)| text)
        });
    // Advice meant for someone running yt-dlp by hand means nothing in a channel.
    let line = line.split("; please report").next().unwrap_or(line);
    let line = line.split(" Use --").next().unwrap_or(line);
    line.chars().take(200).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_look_like_the_java_bot() {
        let secs = |s| Some(Duration::from_secs(s));
        assert_eq!(length(secs(19), false), "00:19");
        assert_eq!(length(secs(3723), false), "1:02:03");
        assert_eq!(length(Some(Duration::from_millis(59_500)), false), "01:00");
        assert_eq!(length(secs(5), true), "LIVE");
        assert_eq!(length(None, false), "?:??");
    }

    #[test]
    fn mentions_work_only_when_configured() {
        assert_eq!(
            matched_prefix("<@42> play x", "@mention", 42),
            Some("<@42>")
        );
        assert_eq!(
            matched_prefix("<@!42> stop", "@mention", 42),
            Some("<@!42>")
        );
        assert_eq!(matched_prefix("<@43> stop", "@mention", 42), None);
        assert_eq!(matched_prefix("<@42> stop", "!!", 42), None);
        assert_eq!(matched_prefix("!!stop", "@mention", 42), None);
    }

    #[test]
    fn text_prefixes_ignore_case() {
        assert_eq!(matched_prefix("Mb!play x", "mb!", 1), Some("Mb!"));
        assert_eq!(matched_prefix("é", "!!", 1), None);
    }

    #[test]
    fn replies_cannot_ping_everyone() {
        let filtered = filter("  @everyone @here \u{202E}x ");
        assert!(!filtered.contains("@everyone") && !filtered.contains("@here"));
        assert!(!filtered.contains('\u{202E}'));
        assert!(filtered.ends_with('x'));
    }

    #[test]
    fn long_replies_are_cut_to_what_discord_accepts() {
        assert_eq!(filter(&"é".repeat(2000)), "é".repeat(2000));
        let cut = filter(&"é".repeat(5000));
        assert_eq!(cut.chars().count(), 2000);
        assert!(cut.ends_with('…'));
    }

    #[test]
    fn brackets_and_error_prefixes_are_removed() {
        assert_eq!(unbracket("<https://a>"), "https://a");
        assert_eq!(unbracket("https://a"), "https://a");
        assert_eq!(
            reason("ERROR: [youtube] abc123: Video unavailable"),
            "Video unavailable"
        );
        assert_eq!(reason("ERROR: Unsupported URL: x"), "Unsupported URL: x");
        assert_eq!(reason(&"a".repeat(500)).len(), 200);
        assert_eq!(
            reason("ERROR: [youtube] a: No video formats found!; please report this issue on x"),
            "No video formats found!"
        );
        assert_eq!(
            reason("ERROR: [youtube] a: Sign in to confirm you're not a bot. Use --cookies"),
            "Sign in to confirm you're not a bot."
        );
    }
}
