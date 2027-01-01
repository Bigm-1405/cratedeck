# cratedeck

Self-hosted Discord music bots in Rust, to be managed from one web panel. A rebuild of
[JMusicBot](https://github.com/jagrosh/MusicBot) as forked by
[SeVile](https://github.com/SeVile/MusicBot), for Debian 13 on x86_64.

## Status

**Early test build. It is not usable as a music bot yet, and nobody has heard it play.**

| Phase | What | State |
| --- | --- | --- |
| 0 | One bot plays a link you can hear | built; waiting for the listening test |
| 1 | All original Discord features | planned |
| 2 | Several bots at once | planned |
| 3 | Web panel, token vault, invite links, installer | planned |
| 4 | Updates from the panel | planned |
| 5 | Spotify and Apple Music links | planned |

## What works in this build

- `play <link>`, `skip` and `stop`, for the owner only. See [commands](docs/commands.md).
- Tested without Discord: decoding audio files, HLS and MP4, stopping the helper processes, and
  installing and starting the service on a clean Debian 13.
- **Not tested:** anything with a real bot: joining voice, sound, skip and stop in a live channel,
  live streams from real sites.

## Requirements

- A Debian 13 (x86_64) server
- A Discord bot token ([how to get one](docs/discord-setup.md))

## Quick start

1. [Create the bot on Discord](docs/discord-setup.md)
2. [Install it on your server](docs/install.md)

## Documentation

| Page | |
| --- | --- |
| [Install](docs/install.md) | Debian setup and the systemd service |
| [Discord setup](docs/discord-setup.md) | Token, intent, invite link |
| [Commands](docs/commands.md) | What you can type |
| [Troubleshooting](docs/troubleshooting.md) | When something goes wrong |
| [Development](docs/development.md) | Building, testing, design |
| [Parity table](docs/parity.md) | Everything to copy from the original bot, with its state |
| [Web panel](docs/web-panel.md) | planned |
| [Spotify and Apple Music](docs/spotify-apple-music.md) | planned |
| [Updates and backups](docs/updates-backup.md) | planned |
| [Security](SECURITY.md) · [Changelog](CHANGELOG.md) | |

## License

Apache License 2.0, see [LICENSE](LICENSE). Behavior and reply texts come from JMusicBot and its
fork; see [NOTICE](NOTICE).
