//! Decoding with `ffmpeg`: live streams, HLS, and anything Symphonia cannot read.

use std::{
    ffi::OsString,
    io::{self, Read, Seek, SeekFrom},
    path::PathBuf,
    pin::Pin,
    process::Stdio,
    sync::Mutex,
    task::{Context, Poll},
};

use async_trait::async_trait;
use songbird::input::{
    AsyncAdapterStream, AsyncMediaSource, AudioStream, AudioStreamError, Compose, RawAdapter,
};
use symphonia::core::io::MediaSource;
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncSeek, BufReader, ReadBuf},
    process::{ChildStderr, ChildStdout, Command},
};

use crate::{Media, process::ProcessGroup};

const SAMPLE_RATE: u32 = 48_000;
const CHANNELS: u32 = 2;
/// About 2.7 seconds of audio, to ride out the gaps between HLS segments.
const BUFFER: usize = 1 << 20;

#[derive(Debug, Clone)]
pub struct Ffmpeg {
    pub program: PathBuf,
}

impl Ffmpeg {
    #[must_use]
    pub fn source(&self, media: Media) -> FfmpegSource {
        FfmpegSource {
            program: self.program.clone(),
            media,
        }
    }
}

fn arguments(media: &Media) -> Vec<OsString> {
    let mut arguments: Vec<OsString> = Vec::new();
    let mut add = |items: &[&str]| arguments.extend(items.iter().map(OsString::from));
    add(&["-nostdin", "-hide_banner", "-loglevel", "error"]);
    // No "file" or "concat": a playlist from the internet must not read this machine's disk.
    add(&["-protocol_whitelist", "http,https,tcp,tls,crypto"]);
    add(&["-rw_timeout", "15000000"]);
    if matches!(media.protocol.as_str(), "http" | "https") {
        add(&[
            "-reconnect",
            "1",
            "-reconnect_streamed",
            "1",
            "-reconnect_delay_max",
            "5",
        ]);
    }
    let headers = header_block(media);
    if !headers.is_empty() {
        add(&["-headers", &headers]);
    }
    add(&["-i", &media.stream_url]);
    add(&["-map", "0:a:0", "-vn", "-sn", "-dn"]);
    add(&[
        "-ac",
        &CHANNELS.to_string(),
        "-ar",
        &SAMPLE_RATE.to_string(),
    ]);
    add(&["-f", "f32le", "pipe:1"]);
    arguments
}

/// HTTP headers in the form `ffmpeg` wants. Anything that could start a new line is dropped.
fn header_block(media: &Media) -> String {
    media
        .headers
        .iter()
        .filter(|(name, value)| {
            !name.is_empty()
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                && !value.chars().any(char::is_control)
        })
        .map(|(name, value)| format!("{name}: {value}\r\n"))
        .collect()
}

/// A lazy input: `ffmpeg` starts when songbird wants the audio and dies when it drops it.
pub struct FfmpegSource {
    program: PathBuf,
    media: Media,
}

#[async_trait]
impl Compose for FfmpegSource {
    fn create(&mut self) -> Result<AudioStream<Box<dyn MediaSource>>, AudioStreamError> {
        Err(AudioStreamError::Unsupported)
    }

    async fn create_async(
        &mut self,
    ) -> Result<AudioStream<Box<dyn MediaSource>>, AudioStreamError> {
        let mut command = Command::new(&self.program);
        command
            .args(arguments(&self.media))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut process = ProcessGroup::spawn(command, "ffmpeg")
            .map_err(|error| AudioStreamError::Fail(Box::new(error)))?;
        let (Some(stdout), Some(stderr)) = (
            process.child_mut().stdout.take(),
            process.child_mut().stderr.take(),
        ) else {
            return Err(AudioStreamError::Fail("ffmpeg has no output pipes".into()));
        };
        tokio::spawn(log_messages(stderr));
        let stream = AsyncAdapterStream::new(Box::new(Pcm(stdout)), BUFFER);
        let owned = Owned {
            stream,
            _process: Mutex::new(process),
        };
        Ok(AudioStream {
            input: Box::new(RawAdapter::new(owned, SAMPLE_RATE, CHANNELS)),
        })
    }

    fn should_create_async(&self) -> bool {
        true
    }
}

/// Passes what `ffmpeg` complains about to the log, where addresses are hidden. This also has
/// to keep the pipe empty, or `ffmpeg` would stop when it filled.
async fn log_messages(stderr: ChildStderr) {
    let mut lines = BufReader::new(stderr).split(b'\n');
    while let Ok(Some(line)) = lines.next_segment().await {
        tracing::warn!("ffmpeg: {}", String::from_utf8_lossy(&line).trim_end());
    }
}

/// Ties the process to the reader songbird holds. songbird's own adapter can sit waiting on
/// a stalled stream after the track is gone, so the kill must not depend on it.
struct Owned {
    stream: AsyncAdapterStream,
    _process: Mutex<ProcessGroup>,
}

impl Read for Owned {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.stream.read(buffer)
    }
}

impl Seek for Owned {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        self.stream.seek(position)
    }
}

impl MediaSource for Owned {
    fn is_seekable(&self) -> bool {
        false
    }

    fn byte_len(&self) -> Option<u64> {
        None
    }
}

struct Pcm(ChildStdout);

impl AsyncRead for Pcm {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.0).poll_read(context, buffer)
    }
}

impl AsyncSeek for Pcm {
    fn start_seek(self: Pin<&mut Self>, _position: SeekFrom) -> io::Result<()> {
        Err(io::ErrorKind::Unsupported.into())
    }

    fn poll_complete(self: Pin<&mut Self>, _context: &mut Context<'_>) -> Poll<io::Result<u64>> {
        Poll::Ready(Err(io::ErrorKind::Unsupported.into()))
    }
}

#[async_trait]
impl AsyncMediaSource for Pcm {
    fn is_seekable(&self) -> bool {
        false
    }

    async fn byte_len(&self) -> Option<u64> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers_cannot_smuggle_extra_lines() {
        let media = Media {
            title: String::new(),
            stream_url: "https://example.com/live.m3u8".into(),
            protocol: "m3u8_native".into(),
            ext: "mp4".into(),
            acodec: None,
            duration: None,
            is_live: true,
            headers: [
                ("User-Agent".to_owned(), "ok".to_owned()),
                ("X-Bad".to_owned(), "a\r\nHost: evil".to_owned()),
                ("Bad Name".to_owned(), "x".to_owned()),
            ]
            .into(),
        };
        assert_eq!(header_block(&media), "User-Agent: ok\r\n");
        let arguments = arguments(&media);
        assert!(!arguments.iter().any(|a| a == "-reconnect"));
        let input = arguments.iter().position(|a| a == "-i").unwrap();
        assert_eq!(arguments[input + 1], "https://example.com/live.m3u8");
    }
}
