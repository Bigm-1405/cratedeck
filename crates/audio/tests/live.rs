//! A check against the real internet, skipped unless asked for:
//!
//! `YTDLP=/path/yt-dlp DENO=/path/deno cargo test -p cratedeck-audio --test live -- --ignored --nocapture`
//!
//! `LINK` picks another link. This shows what yt-dlp returns; it does not play anything.

use std::{path::PathBuf, time::Duration};

use cratedeck_audio::{YtDlp, route};

#[tokio::test]
#[ignore = "needs the internet and a real yt-dlp"]
async fn resolve_a_real_link() {
    let ytdlp = YtDlp {
        program: std::env::var_os("YTDLP").map_or_else(|| "yt-dlp".into(), PathBuf::from),
        deno: std::env::var_os("DENO").map(PathBuf::from),
        time_limit: Duration::from_secs(60),
    };
    let link = std::env::var("LINK")
        .unwrap_or_else(|_| "https://www.youtube.com/watch?v=jNQXAC9IVRw".to_owned());
    let media = ytdlp.resolve(&link).await.unwrap();
    println!(
        "title: {}\nprotocol: {}  container: {}  codec: {:?}\nlength: {:?}  live: {}\nplayed by: {:?}",
        media.title,
        media.protocol,
        media.ext,
        media.acodec,
        media.duration,
        media.is_live,
        route(&media),
    );
}
