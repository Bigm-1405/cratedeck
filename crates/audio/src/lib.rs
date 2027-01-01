//! Turning a link into audio that songbird can play.
//!
//! `yt-dlp` finds the media behind a link. Plain Opus, MP3, Ogg, FLAC and WAV files are
//! decoded by Symphonia. Everything else, live streams included, is decoded by `ffmpeg`.
//!
//! Neither program is ever started through a shell, and neither outlives its track.

mod ffmpeg;
mod process;
mod ytdlp;

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use songbird::input::{HttpRequest, Input};

pub use ffmpeg::{Ffmpeg, FfmpegSource};
pub use ytdlp::{Media, ResolveError, YtDlp, is_web_link};

/// Which decoder reads a piece of media.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Symphonia,
    Ffmpeg,
}

#[must_use]
pub fn route(media: &Media) -> Route {
    let plain_download = matches!(media.protocol.as_str(), "http" | "https");
    let symphonia_can_read = match media.ext.as_str() {
        "webm" => matches!(media.acodec.as_deref(), Some("opus" | "vorbis")),
        "mp3" | "ogg" | "opus" | "flac" | "wav" => true,
        // MP4 files can keep their index at the end, which a plain download cannot seek to.
        _ => false,
    };
    if plain_download && symphonia_can_read && !media.is_live {
        Route::Symphonia
    } else {
        Route::Ffmpeg
    }
}

/// Builds the songbird input for `media`. Nothing is downloaded until songbird needs it.
#[must_use]
pub fn input(media: &Media, http: &reqwest::Client, ffmpeg: &Ffmpeg) -> Input {
    match route(media) {
        Route::Symphonia => {
            let headers: HeaderMap = media
                .headers
                .iter()
                .filter_map(|(name, value)| {
                    Some((
                        HeaderName::from_bytes(name.as_bytes()).ok()?,
                        HeaderValue::from_str(value).ok()?,
                    ))
                })
                .collect();
            HttpRequest::new_with_headers(http.clone(), media.stream_url.clone(), headers).into()
        }
        Route::Ffmpeg => Input::Lazy(Box::new(ffmpeg.source(media.clone()))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn media(protocol: &str, ext: &str, acodec: &str, is_live: bool) -> Media {
        Media {
            title: "t".into(),
            stream_url: "https://example.com/a".into(),
            protocol: protocol.into(),
            ext: ext.into(),
            acodec: Some(acodec.into()),
            duration: None,
            is_live,
            headers: Default::default(),
        }
    }

    #[test]
    fn plain_audio_files_use_symphonia() {
        assert_eq!(
            route(&media("https", "webm", "opus", false)),
            Route::Symphonia
        );
        assert_eq!(route(&media("http", "mp3", "mp3", false)), Route::Symphonia);
    }

    #[test]
    fn live_hls_and_mp4_use_ffmpeg() {
        assert_eq!(route(&media("https", "webm", "opus", true)), Route::Ffmpeg);
        assert_eq!(
            route(&media("m3u8_native", "mp4", "mp4a.40.2", false)),
            Route::Ffmpeg
        );
        assert_eq!(route(&media("m3u8", "mp3", "mp3", false)), Route::Ffmpeg);
        assert_eq!(
            route(&media("https", "m4a", "mp4a.40.2", false)),
            Route::Ffmpeg
        );
        assert_eq!(route(&media("https", "webm", "none", false)), Route::Ffmpeg);
    }
}
