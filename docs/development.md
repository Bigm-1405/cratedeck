# Development

## Build and test

You need [rustup](https://rustup.rs), `ffmpeg`, `cmake` and a C compiler. On Debian or Ubuntu:

```sh
sudo apt install ffmpeg cmake build-essential
```

The Rust version is fixed in `rust-toolchain.toml` and rustup installs it for you. `cmake` builds
the Opus library from source (`.cargo/config.toml`), so the program never depends on the build
machine's copy.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
```

The tests decode real audio with `ffmpeg`, using a small web server inside the test. No test talks
to Discord. One test asks the real internet and is skipped unless you ask for it:

```sh
YTDLP=/path/yt-dlp DENO=/path/deno cargo test -p cratedeck-audio --test live -- --ignored --nocapture
```

To run a bot from a checkout, copy `config.example.toml` to `config.toml`, change the paths, put the
token in a file named `token` next to it (`chmod 600 token`), and `cargo run -p cratedeck`. Both
files are ignored by git.

## Layout

| Path | What it holds |
| --- | --- |
| `crates/audio` | Link to audio: the yt-dlp runner, the ffmpeg source, process cleanup |
| `crates/cratedeck` | The bot: configuration, Discord commands, voice, logging without full web addresses |
| `packaging` | The systemd service and its DNS file |

## How a link is played

1. `yt-dlp` is asked what is behind the link. cratedeck runs it itself: songbird's built-in wrapper
   does not put `--` before the link, so a "link" starting with `-` would be read as an option.
2. Plain Opus, Vorbis, MP3, FLAC and WAV downloads are decoded inside the bot.
3. Everything else goes through `ffmpeg`: live streams, HLS, and MP4/M4A. songbird cannot decode
   HLS segments, and an MP4 index at the end of a file needs seeking that a download does not give.
4. Every child process gets its own process group. Dropping the track (skip, stop, end of queue)
   kills the whole group, including the second process the standalone yt-dlp starts.

## Choices that are not settled

- **Where ffmpeg comes from.** Proposed: Debian's package, so security fixes arrive with `apt`.
  The update page could then show its version but not roll it back. The other way is a pinned
  static build that cratedeck downloads, checks and updates itself.
- **Links to your own network.** Blocked, because the specification says the downloader must not
  reach private networks.

## Known limits of this build

- A link is looked up when you type `play`. YouTube's stream addresses expire after about 6 hours,
  so a song that waits in the queue longer than that can fail to start. Phase 1 should look it up
  again when the song starts.
- yt-dlp asks for YouTube files to be fetched in 10 MB pieces. Plain downloads here are one request.
  Whether that matters is not tested.

## Releases

There are no releases yet. Every push is built by GitHub Actions (`.github/workflows/ci.yml`), and
the run keeps a `cratedeck-x86_64-linux` download with the program, the service file and checksums.
It is built on Ubuntu 24.04. CI fails if the program needs a newer glibc than Debian 13 has, or
any library other than glibc's own.
