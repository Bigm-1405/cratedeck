# Updates and backups

**The updater is planned for phase 4. Nothing here is automatic yet.**

To install a newer test build, see [install.md](install.md). There is no database yet, so the only
things to back up are `/etc/cratedeck/config.toml` and your token.

## Pinned versions in this build

| Program | Version | Comes from |
| --- | --- | --- |
| yt-dlp | 2026.12.12 | its GitHub release, checksum checked |
| Deno | 2.9.10 | its GitHub release, checksum checked |
| ffmpeg | whatever Debian 13 ships (7.1) | `apt`, so security fixes arrive with `apt upgrade` |
