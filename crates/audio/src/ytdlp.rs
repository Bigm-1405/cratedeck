//! Asking `yt-dlp` what is behind a link.

use std::{
    collections::BTreeMap, ffi::OsString, io, path::PathBuf, process::Stdio, time::Duration,
};

use serde::Deserialize;
use tokio::{io::AsyncReadExt, process::Command};

use crate::process::ProcessGroup;

const FORMATS: &str = "bestaudio[acodec=opus]/bestaudio/best[height<=?480]/best";
const MAX_OUTPUT: u64 = 32 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct YtDlp {
    pub program: PathBuf,
    /// Deno runs YouTube's JavaScript challenges. `None` lets yt-dlp look for it itself.
    pub deno: Option<PathBuf>,
    pub time_limit: Duration,
}

/// One playable thing.
#[derive(Debug, Clone)]
pub struct Media {
    pub title: String,
    pub stream_url: String,
    pub protocol: String,
    pub ext: String,
    pub acodec: Option<String>,
    pub duration: Option<Duration>,
    pub is_live: bool,
    pub headers: BTreeMap<String, String>,
}

#[derive(Debug, thiserror::Error)]
pub enum ResolveError {
    #[error("not an http or https link")]
    NotALink,
    #[error("the link is a playlist")]
    Playlist,
    #[error("yt-dlp found no stream that can be played")]
    NoStream,
    #[error("yt-dlp took too long")]
    TimedOut,
    #[error("yt-dlp: {0}")]
    Failed(String),
    #[error("could not run yt-dlp: {0}")]
    Io(#[from] io::Error),
    #[error("could not read yt-dlp's answer: {0}")]
    BadAnswer(#[from] serde_json::Error),
}

#[derive(Deserialize)]
struct Info {
    #[serde(rename = "_type")]
    kind: Option<String>,
    title: Option<String>,
    url: Option<String>,
    protocol: Option<String>,
    ext: Option<String>,
    acodec: Option<String>,
    duration: Option<f64>,
    is_live: Option<bool>,
    http_headers: Option<BTreeMap<String, String>>,
}

/// True for an `http://` or `https://` address without spaces or control characters.
#[must_use]
pub fn is_web_link(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    (lower.starts_with("http://") || lower.starts_with("https://"))
        && !text.chars().any(|c| c.is_whitespace() || c.is_control())
}

impl YtDlp {
    /// The full argument list. The link comes last, after `--`, so it is never an option.
    #[must_use]
    pub fn arguments(&self, link: &str) -> Vec<OsString> {
        let mut arguments: Vec<OsString> = [
            "--ignore-config",
            "--no-plugin-dirs",
            "--no-exec",
            "--no-playlist",
            "--flat-playlist",
            "--dump-single-json",
            "--format",
            FORMATS,
        ]
        .into_iter()
        .map(OsString::from)
        .collect();
        if let Some(deno) = &self.deno {
            let mut runtime = OsString::from("deno:");
            runtime.push(deno);
            arguments.push("--js-runtimes".into());
            arguments.push(runtime);
        }
        arguments.push("--".into());
        arguments.push(link.into());
        arguments
    }

    pub async fn resolve(&self, link: &str) -> Result<Media, ResolveError> {
        if !is_web_link(link) {
            return Err(ResolveError::NotALink);
        }
        let mut command = Command::new(&self.program);
        command
            .args(self.arguments(link))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut process = ProcessGroup::spawn(command, "yt-dlp")?;
        let (Some(stdout), Some(stderr)) = (
            process.child_mut().stdout.take(),
            process.child_mut().stderr.take(),
        ) else {
            return Err(io::Error::other("yt-dlp has no output pipes").into());
        };

        // If time runs out, `process` is dropped on return and the whole group is killed.
        let (status, answer, errors) = tokio::time::timeout(self.time_limit, async {
            let (mut answer, mut errors) = (Vec::new(), Vec::new());
            let (mut stdout, mut stderr) = (stdout.take(MAX_OUTPUT), stderr.take(MAX_OUTPUT));
            let (read_answer, read_errors) = tokio::join!(
                stdout.read_to_end(&mut answer),
                stderr.read_to_end(&mut errors),
            );
            read_answer?;
            read_errors?;
            let status = process.child_mut().wait().await?;
            Ok::<_, io::Error>((status, answer, errors))
        })
        .await
        .map_err(|_| ResolveError::TimedOut)??;

        let errors = String::from_utf8_lossy(&errors);
        if !errors.trim().is_empty() {
            tracing::debug!("yt-dlp messages: {}", errors.trim());
        }
        if !status.success() {
            let reason = errors
                .lines()
                .rev()
                .find(|line| line.starts_with("ERROR:"))
                .unwrap_or("no error message");
            return Err(ResolveError::Failed(reason.to_owned()));
        }
        Media::from_json(&answer)
    }
}

impl Media {
    fn from_json(json: &[u8]) -> Result<Self, ResolveError> {
        let info: Info = serde_json::from_slice(json)?;
        if matches!(info.kind.as_deref(), Some("playlist" | "multi_video")) {
            return Err(ResolveError::Playlist);
        }
        let stream_url = info
            .url
            .filter(|url| is_web_link(url))
            .ok_or(ResolveError::NoStream)?;
        Ok(Self {
            title: info
                .title
                .filter(|title| !title.is_empty())
                .unwrap_or_else(|| "Unknown title".to_owned()),
            stream_url,
            protocol: info.protocol.unwrap_or_default(),
            ext: info.ext.unwrap_or_default(),
            acodec: info.acodec,
            duration: info
                .duration
                .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
                .map(Duration::from_secs_f64),
            is_live: info.is_live.unwrap_or(false),
            headers: info.http_headers.unwrap_or_default(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ytdlp() -> YtDlp {
        YtDlp {
            program: "yt-dlp".into(),
            deno: Some("/opt/deno".into()),
            time_limit: Duration::from_secs(5),
        }
    }

    #[test]
    fn the_link_is_last_and_follows_the_separator() {
        let arguments = ytdlp().arguments("--exec=touch pwned");
        let end = &arguments[arguments.len() - 2..];
        assert_eq!(end, ["--", "--exec=touch pwned"]);
        assert_eq!(arguments.iter().filter(|a| *a == "--").count(), 1);
        assert!(arguments.iter().any(|a| a == "deno:/opt/deno"));
    }

    #[test]
    fn only_web_links_are_accepted() {
        assert!(is_web_link("https://youtu.be/abc"));
        assert!(is_web_link("HTTP://example.com/a.mp3"));
        for bad in [
            "-U",
            "--update-to=someone/repo",
            "ytsearch:hello",
            "file:///etc/passwd",
            "ftp://example.com/a",
            "https://a b",
            "https://example.com/\nX-Injected: 1",
            "",
        ] {
            assert!(!is_web_link(bad), "{bad:?}");
        }
    }

    #[test]
    fn reads_one_video() {
        let media = Media::from_json(
            br#"{"title":"Song","url":"https://cdn.example/a","protocol":"https","ext":"webm",
                "acodec":"opus","duration":19.0,"http_headers":{"User-Agent":"x"}}"#,
        )
        .unwrap();
        assert_eq!(media.title, "Song");
        assert_eq!(media.duration, Some(Duration::from_secs(19)));
        assert!(!media.is_live);
        assert_eq!(media.headers["User-Agent"], "x");
    }

    #[test]
    fn refuses_playlists_and_non_web_streams() {
        assert!(matches!(
            Media::from_json(br#"{"_type":"playlist","entries":[]}"#),
            Err(ResolveError::Playlist)
        ));
        assert!(matches!(
            Media::from_json(br#"{"title":"x","url":"file:///etc/passwd"}"#),
            Err(ResolveError::NoStream)
        ));
    }
}
