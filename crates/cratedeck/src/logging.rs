//! Logging. Every line the bot logs goes through here, so that full web addresses never reach
//! the journal. A stream address can carry an access token and the public IP address of this
//! server, and logs get shared.

use std::io::{self, IsTerminal, Write};

use tracing_subscriber::{EnvFilter, fmt::MakeWriter};

pub fn start() {
    let mut filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,serenity=warn,songbird=warn"));
    // These can print whole messages, the token among them, at their most detailed level.
    for library in [
        "tungstenite",
        "tokio_tungstenite",
        "h2",
        "hyper",
        "hyper_util",
    ] {
        if let Ok(directive) = format!("{library}=info").parse() {
            filter = filter.add_directive(directive);
        }
    }
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(io::stderr().is_terminal())
        .with_writer(Redacting(io::stderr))
        .init();
}

/// Cuts every web address in `text` down to its scheme and host.
fn hide_addresses(text: &str) -> String {
    let mut clean = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("://") {
        let (before, after) = rest.split_at(at + 3);
        clean.push_str(before);
        // An address runs to the next blank or quote. Punctuation at its end is the sentence's.
        let end = after
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '<' | '>' | '\x1b'))
            .unwrap_or(after.len());
        let address = after[..end].trim_end_matches([':', ',', '.', ';', ')', '\'']);
        let host_end = address.find(['/', '?', '#']).unwrap_or(address.len());
        let host = &address[..host_end];
        // Anything before an "@" is a user name or password.
        clean.push_str(host.rsplit_once('@').map_or(host, |(_, host)| host));
        if host_end < address.len() {
            clean.push_str("/…");
        }
        rest = &after[address.len()..];
    }
    clean.push_str(rest);
    clean
}

/// Hides addresses on the way to `T`. tracing hands over one whole event in each write.
struct Redacting<T>(T);

impl<'a, T: MakeWriter<'a>> MakeWriter<'a> for Redacting<T> {
    type Writer = RedactingWriter<T::Writer>;

    fn make_writer(&'a self) -> Self::Writer {
        RedactingWriter(self.0.make_writer())
    }
}

struct RedactingWriter<W>(W);

impl<W: Write> Write for RedactingWriter<W> {
    fn write(&mut self, event: &[u8]) -> io::Result<usize> {
        let clean = hide_addresses(&String::from_utf8_lossy(event));
        self.0.write_all(clean.as_bytes())?;
        Ok(event.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[test]
    fn addresses_are_cut_to_the_host() {
        for (line, clean) in [
            (
                // A library's error.
                r#"Error { kind: Request, url: "https://a.googlevideo.com/videoplayback?ip=203.0.113.7&sig=s3cret" }"#,
                r#"Error { kind: Request, url: "https://a.googlevideo.com/…" }"#,
            ),
            (
                // ffmpeg.
                "https://manifest.googlevideo.com/api/ip/203.0.113.7/index.m3u8: Server returned 403 Forbidden",
                "https://manifest.googlevideo.com/…: Server returned 403 Forbidden",
            ),
            (
                "for url (https://example.com/a?token=(s3cret)) and 'rtmp://user:pass@example.org:1935/live'.",
                "for url (https://example.com/…)) and 'rtmp://example.org:1935/…'.",
            ),
            (
                "http://[2001:db8::1]:8080/x then https://example.net, done",
                "http://[2001:db8::1]:8080/… then https://example.net, done",
            ),
            ("nothing here: ://", "nothing here: ://"),
        ] {
            assert_eq!(hide_addresses(line), clean);
        }
    }

    #[derive(Clone, Default)]
    struct Caught(Arc<Mutex<Vec<u8>>>);

    impl Write for Caught {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn logged_events_are_redacted() {
        let caught = Caught::default();
        let sink = caught.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(Redacting(move || sink.clone()))
            .with_ansi(false)
            .finish();
        tracing::subscriber::with_default(subscriber, || {
            let url = "https://example.com/watch?ip=203.0.113.7";
            tracing::warn!("could not play {url}");
            tracing::error!(link = url, "and as a field");
        });
        let logged = String::from_utf8(caught.0.lock().unwrap().clone()).unwrap();
        assert!(logged.contains("could not play https://example.com/…"));
        assert!(!logged.contains("203.0.113.7"), "{logged}");
    }
}
