# Security

## Reporting a problem

Use **Report a vulnerability** on this repository's Security tab if it is there. Otherwise open an
issue that says only that you found a security problem, without details, and ask how to send them.

## What this test build does

- The bot token is read from a root-only file through systemd, and is not written to the log.
- yt-dlp and ffmpeg are started without a shell. Text typed in Discord reaches yt-dlp only after
  `--`, and only if it is an `http` or `https` link.
- The bot and its helper programs run as a temporary unprivileged user, with a read-only system,
  and cannot connect to the server itself or to private network ranges.
- ffmpeg may not open local files, so a playlist from the internet cannot read them.
- Only the configured owner can use commands.

## Known limits

- The bot and its helper programs share one sandbox, so a flaw in yt-dlp or ffmpeg could reach the
  bot's own token. The panel phase puts the helpers in a separate sandbox.
- A server with a public address on its own network card can be reached at that address.
- There is no web panel, vault or updater yet.
