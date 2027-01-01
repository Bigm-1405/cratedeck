# Commands

**This is the phase 0 test build: three commands, and only the owner can use them.** Anyone else
gets no answer. Every other command of the original bot is planned; the full list is in
[parity.md](parity.md).

By default you call a command by mentioning the bot (`@YourBot stop`). If you set `prefix` to
something else, such as `!!`, type that instead (`!!stop`). Command names and text prefixes ignore
upper and lower case.

| Command | Aliases | What it does |
| --- | --- | --- |
| `play <link>` | | Plays the link, or adds it to the queue |
| `skip` | | Skips the current song |
| `stop` | `leave` | Stops, clears the queue and leaves the voice channel |

Rules:

- `play` and `skip` need you to be in a voice channel, not deafened, not the AFK channel, and in
  the same channel as the bot if it is already in one. The bot joins you if needed.
- `skip` needs something to be playing.
- The bot leaves the voice channel when the queue ends.

Not in this build: searching by words, playlists, attached files, `play` to unpause, vote skipping.
Links to your own server or home network do not play (see [install.md](install.md)).
