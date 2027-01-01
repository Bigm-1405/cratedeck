//! Real decoding with songbird and a real `ffmpeg`, fed by a small web server on this machine.
//! `ffmpeg` must be installed.

use std::{
    fs,
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use cratedeck_audio::{Ffmpeg, Media, Route, input, route};
use songbird::{
    Config, Driver,
    input::{
        Input, LiveInput,
        codecs::{get_codec_registry, get_probe},
    },
};
use symphonia::core::audio::SampleBuffer;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    process::Command,
};

const RATE: u32 = 48_000;

struct Server {
    address: SocketAddr,
    requests: Arc<Mutex<Vec<String>>>,
}

impl Server {
    /// Serves the files in `folder`, plus two streams: one endless, one that goes quiet.
    async fn start(folder: &Path) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let (folder, seen) = (folder.to_owned(), Arc::clone(&requests));
        tokio::spawn(async move {
            while let Ok((socket, _)) = listener.accept().await {
                tokio::spawn(serve(socket, folder.clone(), Arc::clone(&seen)));
            }
        });
        Self { address, requests }
    }

    fn url(&self, name: &str) -> String {
        format!("http://{}/{name}", self.address)
    }
}

async fn serve(mut socket: TcpStream, folder: PathBuf, seen: Arc<Mutex<Vec<String>>>) {
    let mut request = Vec::new();
    let mut chunk = [0; 1024];
    while !request.windows(4).any(|w| w == b"\r\n\r\n") {
        match socket.read(&mut chunk).await {
            Ok(0) | Err(_) => return,
            Ok(n) => request.extend_from_slice(&chunk[..n]),
        }
    }
    let request = String::from_utf8_lossy(&request).into_owned();
    seen.lock().unwrap().push(request.clone());
    let path = request.split_whitespace().nth(1).unwrap_or("/");
    let name = path.trim_start_matches('/');

    if name.starts_with("endless") || name.starts_with("stall") {
        let head = "HTTP/1.1 200 OK\r\nContent-Type: audio/wav\r\nConnection: close\r\n\r\n";
        if socket.write_all(head.as_bytes()).await.is_err()
            || socket.write_all(&wav_header()).await.is_err()
        {
            return;
        }
        // ffmpeg wants one to two seconds of audio before it puts any out. Two and a half is
        // also small enough to fit in the buffers behind it, so that it then sits waiting for
        // the network and does not notice that nobody is reading any more.
        let second = vec![0x11; (RATE * 4) as usize];
        let half = &second[..second.len() / 2];
        for part in [&second[..], &second[..], half] {
            if socket.write_all(part).await.is_err() {
                return;
            }
        }
        if name.starts_with("stall") {
            tokio::time::sleep(Duration::from_secs(600)).await;
        }
        while socket.write_all(&second).await.is_ok() {}
        return;
    }

    let response = match fs::read(folder.join(name)) {
        Ok(body) => {
            let mut response = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .into_bytes();
            response.extend_from_slice(&body);
            response
        }
        Err(_) => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_vec(),
    };
    let _ = socket.write_all(&response).await;
}

/// A WAV header for 48 kHz stereo 16-bit audio of unknown length.
fn wav_header() -> Vec<u8> {
    let mut header = b"RIFF\xff\xff\xff\xffWAVEfmt \x10\0\0\0\x01\0\x02\0".to_vec();
    header.extend_from_slice(&RATE.to_le_bytes());
    header.extend_from_slice(&(RATE * 4).to_le_bytes());
    header.extend_from_slice(b"\x04\0\x10\0data\xff\xff\xff\xff");
    header
}

/// Writes a short tone to `folder/name` with ffmpeg.
async fn tone(folder: &Path, name: &str, options: &[&str]) {
    let status = Command::new(ffmpeg_program())
        .args(["-nostdin", "-loglevel", "error", "-f", "lavfi"])
        .args([
            "-i",
            "sine=frequency=440:duration=3",
            "-ac",
            "2",
            "-ar",
            "48000",
        ])
        .args(options)
        .arg(folder.join(name))
        .current_dir(folder)
        .status()
        .await
        .expect("ffmpeg must be installed to run these tests");
    assert!(status.success(), "could not make {name}");
}

fn media(url: String, protocol: &str, ext: &str, acodec: &str) -> Media {
    Media {
        title: "test".into(),
        stream_url: url,
        protocol: protocol.into(),
        ext: ext.into(),
        acodec: Some(acodec.into()),
        duration: None,
        is_live: false,
        headers: [("User-Agent".to_owned(), "cratedeck-test".to_owned())].into(),
    }
}

/// The distribution's own binary, where there is one: some machines put a wrapper script first
/// on the PATH.
fn ffmpeg_program() -> PathBuf {
    let packaged = PathBuf::from("/usr/bin/ffmpeg");
    if packaged.exists() {
        packaged
    } else {
        "ffmpeg".into()
    }
}

fn build(media: &Media) -> Input {
    let ffmpeg = Ffmpeg {
        program: ffmpeg_program(),
    };
    input(media, &reqwest::Client::new(), &ffmpeg)
}

async fn make_playable(input: Input) -> Result<Input, String> {
    tokio::time::timeout(
        Duration::from_secs(30),
        input.make_playable_async(get_codec_registry(), get_probe()),
    )
    .await
    .map_err(|_| "timed out".to_owned())?
    .map_err(|error| error.to_string())
}

/// Decodes like songbird would. Returns the number of sample frames and the loudest sample.
async fn decode(input: Input) -> Result<(usize, f32), String> {
    let Input::Live(LiveInput::Parsed(mut parsed), _) = make_playable(input).await? else {
        return Err("not parsed".into());
    };
    tokio::task::spawn_blocking(move || {
        let (mut frames, mut peak) = (0, 0.0_f32);
        while let Ok(packet) = parsed.format.next_packet() {
            if packet.track_id() != parsed.track_id {
                continue;
            }
            let Ok(audio) = parsed.decoder.decode(&packet) else {
                continue;
            };
            let mut samples = SampleBuffer::<f32>::new(audio.capacity() as u64, *audio.spec());
            frames += audio.frames();
            samples.copy_interleaved_ref(audio);
            peak = samples.samples().iter().fold(peak, |p, s| p.max(s.abs()));
        }
        (frames, peak)
    })
    .await
    .map_err(|error| error.to_string())
}

/// Roughly three seconds of tone came out.
async fn assert_plays(media: Media, expected: Route) {
    assert_eq!(route(&media), expected, "{}", media.stream_url);
    let (frames, peak) = decode(build(&media)).await.unwrap();
    let seconds = frames as f64 / f64::from(RATE);
    assert!(
        (2.5..4.0).contains(&seconds),
        "{}: {seconds} s",
        media.stream_url
    );
    assert!(peak > 0.05, "{}: silent ({peak})", media.stream_url);
}

#[tokio::test(flavor = "multi_thread")]
async fn plain_files_are_decoded_by_songbird_itself() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::start(folder.path()).await;
    for (name, ext, codec, encoder) in [
        ("opus.webm", "webm", "opus", "libopus"),
        ("vorbis.ogg", "ogg", "vorbis", "libvorbis"),
        ("opus.opus", "opus", "opus", "libopus"),
        ("a.mp3", "mp3", "mp3", "libmp3lame"),
        ("a.flac", "flac", "flac", "flac"),
        ("a.wav", "wav", "pcm_s16le", "pcm_s16le"),
    ] {
        tone(folder.path(), name, &["-c:a", encoder]).await;
        assert_plays(
            media(server.url(name), "http", ext, codec),
            Route::Symphonia,
        )
        .await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn hls_and_mp4_are_decoded_through_ffmpeg() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::start(folder.path()).await;

    // HLS with MPEG-TS segments, as Twitch sends it.
    tone(
        folder.path(),
        "ts.m3u8",
        &[
            "-c:a",
            "aac",
            "-f",
            "hls",
            "-hls_time",
            "1",
            "-hls_playlist_type",
            "vod",
        ],
    )
    .await;
    // HLS with fragmented MP4 segments, as SoundCloud and Vimeo may send it.
    tone(
        folder.path(),
        "mp4.m3u8",
        &[
            "-c:a",
            "aac",
            "-f",
            "hls",
            "-hls_time",
            "1",
            "-hls_playlist_type",
            "vod",
            "-hls_segment_type",
            "fmp4",
        ],
    )
    .await;
    tone(folder.path(), "a.m4a", &["-c:a", "aac"]).await;

    assert_plays(
        media(server.url("ts.m3u8"), "m3u8_native", "mp4", "mp4a.40.2"),
        Route::Ffmpeg,
    )
    .await;
    assert_plays(
        media(server.url("mp4.m3u8"), "m3u8_native", "mp4", "mp4a.40.2"),
        Route::Ffmpeg,
    )
    .await;
    assert_plays(
        media(server.url("a.m4a"), "http", "m4a", "mp4a.40.2"),
        Route::Ffmpeg,
    )
    .await;

    let requests = server.requests.lock().unwrap();
    for request in requests.iter() {
        assert_eq!(request.matches("User-Agent:").count(), 1, "{request}");
        assert!(
            request.contains("User-Agent: cratedeck-test\r\n"),
            "{request}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_web_playlist_cannot_read_files_on_this_machine() {
    let folder = tempfile::tempdir().unwrap();
    let secret = tempfile::tempdir().unwrap();
    tone(secret.path(), "secret.ts", &["-c:a", "aac"]).await;
    let server = Server::start(folder.path()).await;
    for (name, segment) in [
        (
            "file.m3u8",
            format!("file://{}", secret.path().join("secret.ts").display()),
        ),
        (
            "path.m3u8",
            secret.path().join("secret.ts").display().to_string(),
        ),
    ] {
        let playlist =
            format!("#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXTINF:3.0,\n{segment}\n#EXT-X-ENDLIST\n");
        fs::write(folder.path().join(name), playlist).unwrap();
        let result = decode(build(&media(server.url(name), "m3u8", "mp4", "aac"))).await;
        assert!(
            matches!(result, Err(_) | Ok((0, _))),
            "{name} played a local file: {result:?}"
        );
    }
}

/// `ffmpeg` writes its complaints to a pipe. If nobody emptied it, `ffmpeg` would stop when it
/// filled, and the song with it.
#[tokio::test(flavor = "multi_thread")]
async fn a_talkative_ffmpeg_is_not_held_up() {
    let ffmpeg = Ffmpeg {
        program: Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake/noisy.sh"),
    };
    let media = live("http://127.0.0.1:9/noisy".to_owned());
    let begun = Instant::now();
    let (frames, _) = decode(input(&media, &reqwest::Client::new(), &ffmpeg))
        .await
        .unwrap();
    assert!(frames >= 90_000, "{frames}");
    // The stand-in gives up on its complaints after 10 seconds, if they are not read.
    assert!(begun.elapsed() < Duration::from_secs(8), "too slow");
}

/// `ffmpeg` processes whose command line mentions `url`.
fn running(url: &str) -> usize {
    fs::read_dir("/proc")
        .unwrap()
        .filter_map(|entry| fs::read(entry.ok()?.path().join("cmdline")).ok())
        .filter(|line| {
            let line = String::from_utf8_lossy(line);
            let program = line.split('\0').next().unwrap_or_default();
            program.ends_with("ffmpeg") && line.contains(url)
        })
        .count()
}

async fn assert_gone(url: &str) {
    // Well inside ffmpeg's own 15 second network timeout.
    for _ in 0..30 {
        if running(url) == 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("ffmpeg is still running for {url}");
}

/// A live track that is really running: some of its audio has been decoded.
async fn started(url: &str) -> Input {
    let mut input = make_playable(build(&live(url.to_owned()))).await.unwrap();
    let input = tokio::task::spawn_blocking(move || {
        let Input::Live(LiveInput::Parsed(parsed), _) = &mut input else {
            panic!("not parsed");
        };
        for _ in 0..3 {
            parsed.format.next_packet().expect("no audio from ffmpeg");
        }
        input
    })
    .await
    .unwrap();
    // Let ffmpeg hand over everything it has.
    tokio::time::sleep(Duration::from_millis(500)).await;
    input
}

fn live(url: String) -> Media {
    Media {
        is_live: true,
        ..media(url, "http", "wav", "pcm_s16le")
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn dropping_a_live_track_kills_ffmpeg() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::start(folder.path()).await;
    // "stall" is the hard case: ffmpeg is waiting for the network, so closing its output
    // pipe alone would not stop it.
    for name in ["endless.wav", "stall.wav"] {
        let begun = Instant::now();
        let url = server.url(name);
        let playable = started(&url).await;
        assert_eq!(running(&url), 1, "{name}");
        // songbird drops tracks on its own threads, not on the async runtime.
        std::thread::spawn(move || drop(playable)).join().unwrap();
        assert_gone(&url).await;
        // Past this, ffmpeg's own network timeout could have ended it and proved nothing.
        assert!(
            begun.elapsed() < Duration::from_secs(10),
            "{name}: too slow"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn dropping_the_voice_driver_kills_ffmpeg() {
    let folder = tempfile::tempdir().unwrap();
    let server = Server::start(folder.path()).await;
    let url = server.url("stall-driver.wav");
    let begun = Instant::now();
    let playable = started(&url).await;

    // What `stop` does: the call and its driver go away while a track is loaded.
    let mut driver = Driver::new(Config::default());
    let handle = driver.play_input(playable);
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(running(&url), 1);
    drop(handle);
    drop(driver);
    assert_gone(&url).await;
    assert!(begun.elapsed() < Duration::from_secs(10), "too slow");
}
