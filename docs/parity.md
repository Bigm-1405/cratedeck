# Parity table

What cratedeck has to copy from the original bot.

- **Source of truth:** [SeVile/MusicBot](https://github.com/SeVile/MusicBot) at commit `ded1cb2` (version 0.4.4.0), a fork of [jagrosh/MusicBot](https://github.com/jagrosh/MusicBot).
- **Command framework behavior** (help, prefixes, menus): [Chew/jda-chewtils](https://github.com/Chew/jda-chewtils) 2.2.1.
- Reply texts below are quoted from those projects (Apache-2.0, © John Grosh and contributors).

## Status

Phase 0 built a small part, listed below. **Everything not in that list is `planned`.**

| Status | Meaning |
| --- | --- |
| planned | Not written |
| built | Written, not tested |
| tested | Covered by an automated test, or, for anything you hear, confirmed by the owner |

### Built in phase 0

No row has been run against Discord yet.

| Item | State |
| --- | --- |
| `play <link>`: `Loading...`, then `Added ...`, `Error loading: ...` or `Error loading track.` | built |
| `skip` (the requester's case) and `stop` / `leave` with their replies | built |
| The listening rule: in voice, not deafened, the bot's channel, not AFK | tested (the rule, not the replies) |
| Joining the caller, leaving when the queue ends | built |
| Prefix and `@mention` matching without regard to case | tested |
| `@everyone` and `@here` defused | tested |
| Time display `MM:SS`, `H:MM:SS`, `LIVE` | tested |
| Invite permissions | tested |
| Only the owner passes the owner check | tested |
| Live streams, HLS and MP4 through ffmpeg, which is killed on skip and stop | tested with local files |

Where this build differs from the Java bot, on purpose or for now:

- All three commands are **owner only** (a test build; in the Java bot `play` and `skip` are for
  everyone and `stop` is a DJ command).
- `play` takes links only. Anything else: `{w} Only links work in this test build.` A playlist
  link: `{w} Playlists do not work in this test build.`
- New message, not in the Java bot: `{w} Not played: stopped while loading.` (`stop` arrived while
  a link was still loading).
- A file whose length is unknown shows `?:??`. The Java bot reads the length from the file.
- Replies never ping anyone, even if a title contains a mention.

## Placeholders used in reply texts

| Placeholder | Config key | Default |
| --- | --- | --- |
| `{s}` | success | 🎶 |
| `{w}` | warning | 💡 |
| `{e}` | error | 🚫 |
| `{load}` | loading | ⌚ |
| `{search}` | searching | 🔎 |
| `{p}` | the configured prefix (never the per-server prefix) | `@mention` |
| `<…>` | a value filled in at run time | |

## 1. How a message becomes a command

| Behavior | Status |
| --- | --- |
| Messages from bots are ignored | built |
| Prefix, alternate prefix and server prefix are matched without regard to case | tested for the prefix; the other two planned |
| The server prefix is **added** to the global ones, it does not replace them | planned |
| `@mention` works only if `prefix` or `altprefix` is `@mention`; one character (a space) is skipped after the mention | tested for `prefix` |
| Command names and aliases are matched without regard to case; arguments are the text after the first space | built |
| Deleting your command message deletes the bot's replies to it (last 200 commands) | planned |
| Replies over 2000 characters are split into at most 2 messages | planned |
| `@everyone` and `@here` in replies are defused (Cyrillic `е`); the right-to-left override character is removed | tested |

## 2. Permissions

| Level | Who passes | When refused | Status |
| --- | --- | --- | --- |
| Everyone | anyone | | planned |
| DJ | owner, Manage Server, the DJ role, or everyone if the DJ role is `@everyone` | **no reply** | planned |
| Admin | owner or Manage Server | **no reply** | planned |
| Owner | the configured owner ID | **no reply** | tested (who passes) |

Server only, unless marked "DM" in section 3. In a direct message:

```
{e} This command cannot be used in direct messages
```

Checks on every Music and DJ command (except `repeat`), in this order:

| Check | Reply when it fails |
| --- | --- |
| `settc` is set and this is another channel. The command message is deleted; the reply is a DM | `{e} You can only use that command in <#channel>!` |
| Commands marked **P**: something must be playing | `{e} There must be music playing to use that!` |
| Commands marked **L**: you are in voice, not deafened, and in the bot's channel (or the `setvc` channel) | `{e} You must be listening in <#channel or "a voice channel"> to use that!` |
| Commands marked **L**: not the AFK channel | `{e} You cannot use that command in an AFK channel!` |
| Commands marked **L**: the bot joins you if it is not in voice | `{e} I am unable to connect to <#channel>!` |

Other refusals:

```
That command cannot be used in this channel!        (channel topic has {-name}, {-music} or {-all}; {name} overrides)
{e} I need the <permission> permission in this <channel|voice channel>!
```

## 3. Commands

**L** = must be listening, **P** = music must be playing. All rows `planned` except what "Built in phase 0" lists for `play`, `skip` and `stop`.

### General

| Command | Aliases | Arguments | Help text | Notes |
| --- | --- | --- | --- | --- |
| `about` | | | shows info about the bot | DM |
| `ping` | `pong` | | checks the bot's latency | DM |
| `settings` | `status` | | shows the bots settings | |

### Music

| Command | Aliases | Arguments | Help text | Notes |
| --- | --- | --- | --- | --- |
| `lyrics` | | `[song name]` | shows the lyrics of a song | Embed Links |
| `nowplaying` | `np`, `current` | | shows the song that is currently playing | Embed Links |
| `play` | | `<title\|URL\|subcommand>` | plays the provided song | L |
| `play playlist` | `play pl` | `<name>` | plays the provided playlist | L |
| `playlists` | `pls` | | shows the available playlists | |
| `queue` | `list` | `[pagenum]` | shows the current queue | P, Add Reactions, Embed Links |
| `remove` | `delete` | `<position\|ALL>` | removes a song from the queue | L P |
| `search` | `ytsearch` | `<query>` | searches Youtube for a provided query | L, Embed Links |
| `scsearch` | | `<query>` | searches Soundcloud for a provided query | L, Embed Links |
| `seek` | | `[+ \| -] <HH:MM:SS \| MM:SS \| SS>\|<0h0m0s \| 0m0s \| 0s>` | seeks the current song | L P; DJ or the requester |
| `shuffle` | | | shuffles songs you have added | L P |
| `skip` | `voteskip` | | votes to skip the current song | L P |

### DJ

| Command | Aliases | Arguments | Help text | Notes |
| --- | --- | --- | --- | --- |
| `forceremove` | `forcedelete`, `modremove`, `moddelete`, `modelete` | `<user>` | removes all entries by a user from the queue | P, Embed Links |
| `forceskip` | `modskip` | | skips the current song | P |
| `movetrack` | `move` | `<from> <to>` | move a track in the current queue to a different position | P |
| `pause` | | | pauses the current song | P |
| `playnext` | | `<title\|URL>` | plays a single song next | L |
| `repeat` | | `[off\|all\|single]` | re-adds music to the queue when finished | no channel or voice checks |
| `skipto` | `jumpto` | `<position>` | skips to the specified song | P |
| `stop` | `leave` | | stops the current song and clears the queue | |
| `volume` | `vol` | `[0-150]` | sets or shows volume | |

### Admin

| Command | Aliases | Arguments | Help text |
| --- | --- | --- | --- |
| `prefix` | `setprefix` | `<prefix\|NONE>` | sets a server-specific prefix |
| `queuetype` | | `[linear\|fair]` | changes the queue type |
| `setdj` | | `<rolename\|NONE>` | sets the DJ role for certain music commands |
| `setskip` | `setskippercent`, `skippercent`, `setskipratio` | `<0 - 100>` | sets a server-specific skip percentage |
| `settc` | | `<channel\|NONE>` | sets the text channel for music commands |
| `setvc` | | `<channel\|NONE>` | sets the voice channel for playing music |

### Owner

| Command | Aliases | Arguments | Help text | Notes |
| --- | --- | --- | --- | --- |
| `autoplaylist` | | `<name\|NONE>` | sets the default playlist for the server | |
| `debug` | | | shows debug info | DM |
| `playlist` | | `<append\|delete\|make\|setdefault>` | playlist management | DM |
| `playlist make` | `create` | `<name>` | makes a new playlist | DM |
| `playlist delete` | `remove` | `<name>` | deletes an existing playlist | DM |
| `playlist append` | `add` | `<name> <URL> \| <URL> \| ...` | appends songs to an existing playlist | DM |
| `playlist setdefault` | `default` | `<playlistname\|NONE>` | same as `autoplaylist` | |
| `playlist all` | `available`, `list` | | lists all available playlists | |
| `setavatar` | | `<url>` (or an attached image) | sets the avatar of the bot | DM |
| `setgame` | | `[action] [game]` | sets the game the bot is playing | DM |
| `setgame stream` | `twitch`, `streaming` | `<username> <game>` | sets the game the bot is playing to a stream | DM |
| `setgame listen` | `listening` | `<title>` | sets the game the bot is listening to | DM |
| `setgame watch` | `watching` | `<title>` | sets the game the bot is watching | DM |
| `setname` | | `<name>` | sets the name of the bot | DM |
| `setstatus` | | `<status>` | sets the status the bot displays | DM |
| `shutdown` | | | safely shuts down | DM |
| `eval` | | | | **left out** |

### Help

| Behavior | Status |
| --- | --- |
| `help` (word is configurable) sends a DM: `**<bot>** commands:`, then one line per command: `` `{p}name args` - help text ``, grouped under `__Music__:`, `__DJ__:`, `__Admin__:`, `__Owner__:` (the first group has no header) | planned |
| Owner commands are listed only for the owner; subcommands are not listed | planned |
| Footer: `For additional help, contact **<owner>**#<discriminator>` | planned |
| The bot reacts with `{s}` in the channel. If the DM is blocked: `{w} Help cannot be sent because you are blocking Direct Messages.` | planned |

## 4. Replies (exact text)

All `planned`, except the ones listed under "Built in phase 0".

### ping, about, settings

```
Ping: ...                                  then edited to:
Ping: <ms>ms | Websocket: <ms>ms
```

`about` embed: author `All about <bot>!`, then

```
Hello! I am **<bot>**, a music bot that is [easy to host yourself!](https://github.com/jagrosh/MusicBot) (v<version>)
I am owned by **<owner>** using JDA-Utilities's [Commands Extension](...) (<version>) and the [JDA library](...) (<version>)
Type `{p}help` to see my commands!
Please [`invite`](<link>) me to your server!        (only if the bot is public)

Some of my features include:
{s} High-quality music playback
{s} FairQueue™ Technology
{s} Easy to host yourself
```

Fields `Stats` (servers, `1 shard`), `Users` (unique, total), `Channels` (text, voice); footer `Last restart` with the start time. cratedeck must reword the library line and the link: it is not a JDA bot.

`settings`: text `🎧 **` newline `<bot>** settings:` and an embed:

```
Text Channel: Any | **#<name>**
Voice Channel: Any | <#channel>
DJ Role: None | **<role>**
Custom Prefix: None | `<prefix>`
Repeat Mode: Off | **All** | **Single**
Queue Type: Fair | **Linear**
Default Playlist: None | **<name>**
```

Footer `<n> servers | <m> audio connections`.

### play and playnext

```
{s} Resumed **<title>**.                       (play with no arguments while paused, DJ)
{e} Only DJs can unpause the player!

{w} Play Commands:                             (play with no arguments)
`{p}play <song title>` - plays the first result from Youtube
`{p}play <URL>` - plays the provided song, playlist, or stream
`{p}play playlist <name>` - plays the provided playlist

{w} Please include a song title or URL!        (playnext with no arguments)

{load} Loading... `[<input>]`                  then edited to one of:
{s} Added **<title>** (`<length>`) to begin playing
{s} Added **<title>** (`<length>`)  to the queue at position <n>
{w} This track (**<title>**) is longer than the allowed maximum: `<length>` > `<max>`
{w} No results found for `<input>`.
{e} Error loading: <message>
{e} Error loading track.

{w} This track has a playlist of **<n>** tracks attached. Select 📥 to load playlist.
{s} Loaded **<n>** additional tracks!

{s} Found a playlist with `<n>` entries; added to the queue!
{s} Found playlist **<name>** with `<n>` entries; added to the queue!
{w} Tracks longer than the allowed maximum (`<max>`) have been omitted.
{w} The playlist (**<name>**)  could not be loaded or contained 0 entries
{w} All entries in this playlist (**<name>**) were longer than the allowed maximum (`<max>`)
```

`< >` around the input is removed. With no text, an attached file is played. If a direct load finds nothing, the text is searched on YouTube. A `t=` time in a YouTube link sets the start position. `playnext` puts one track at the front of the queue.

### play playlist

```
{e} Please include a playlist name.
{e} I could not find `<name>.txt` in the Playlists folder.
{load} Loading playlist **<name>**... (<n> items)        then edited to:
{w} No tracks were loaded!
{s} Loaded **<n>** tracks!
The following tracks failed to load:
`[<i>]` **<item>**: <reason>
```

Reasons: `No matches found.`, `This track is longer than the allowed maximum`, `Failed to load track: <message>`. Cut at 1994 characters with ` (...)`.

### playlists

```
{w} Playlists folder does not exist and could not be created!
{e} Failed to load available playlists!
{w} There are no playlists in the Playlists folder!
{s} Available playlists:
`<a>` `<b>`
Type `@<bot> play playlist <name>` to play a playlist
```

### search, scsearch

```
{e} Please include a query.
{search} Searching... `[<query>]`
{s} Search results for `<query>`:
`[<length>]` [**<title>**](<url>)              (4 lines, numbered 1⃣ to 4⃣)
{s} Added **<title>** (`<length>`) to begin playing | to the queue at position <n>
{w} This track (**<title>**) is longer than the allowed maximum: `<length>` > `<max>`
{w} No results found for `<query>`.
{e} Error loading: <message>
{e} Error loading track.
```

### queue

```
{w} There is no music in the queue!            (with the now-playing or "no music" embed)

<▶|⏸> **<current title>**                      (page title)
{s} Current Queue | <n> entries | `<total time>` | <⏩|🔢> `<Linear|Fair>` | <🔁|🔂>

`<n>.` `[<length>]` [**<title>**](<url>) - <@user>      (entry)
```

### nowplaying

```
{s} **Now Playing in <#voice-channel>...**
{s} **Now Playing...**                         (nothing playing)
```

Embed: author = requester and avatar; title = track, linked; color = the bot's role color; footer `Source: <uploader>`; thumbnail only for YouTube with `npimages`. Description:

```
<▶|⏸> ▬▬▬🔘▬▬▬▬▬▬▬▬ `[<position>/<length>]` <🔇 0 | 🔈 under 30 | 🔉 under 70 | 🔊>
```

Nothing playing: title `No music playing`, description `⏹ ▬▬▬▬▬▬▬▬▬▬▬▬ <volume icon>`.

### lyrics

```
{e} There must be music playing to use that!
{e} Lyrics for `<title>` could not be found! Try entering the song name manually (`lyrics [song name]`)
{w} Lyrics for `<title>` found but likely not correct: <url>       (over 15000 characters)
```

The second sentence appears only when no song name was given. Long lyrics are split into several embeds (at a blank line, else newline, else space, before 2000 characters).

### remove, shuffle, skip, seek

```
{e} There is nothing in the queue!
{w} You don't have any songs in the queue!
{s} Successfully removed your <n> entries.
{e} Position must be a valid integer between 1 and <n>!
{s} Removed **<title>** from the queue
{s} Removed **<title>** from the queue (requested by **<user>** | someone)
{e} You cannot remove **<title>** because you didn't add it!

{e} You don't have any music in the queue to shuffle!
{w} You only have one song in the queue!
{s} You successfully shuffled your <n> entries.

{s} Skipped **<title>**                        (requester, or skip ratio 0)
{s} You voted to skip the song `[<v> votes, <needed>/<listeners> needed]`
{w} You already voted to skip this song `[<v> votes, <needed>/<listeners> needed]`
{s} Skipped **<title>** (requested by **<user>**) | (autoplay)

{e} This track is not seekable.
{e} You cannot seek **<title>** because you didn't add it!
{e} Invalid seek! Expected format: [+ | -] <HH:MM:SS | MM:SS | SS>|<0h0m0s | 0m0s | 0s>
Examples: `1:02:23` `+1:10` `-90`, `1h10m`, `+90s`
{e} Cannot seek to `<time>` because the current track is `<length>` long!
{e} An error occurred while trying to seek: <message>
{s} Successfully seeked to `<position>/<length>`!
```

### DJ commands

```
{e} You need to mention a user!
{e} There is nothing in the queue!
{e} Unable to find the user!
Found multiple users:                          (menu of **<name>**#<discriminator>)
{w} **<name>** doesn't have any songs in the queue!
{s} Successfully removed `<n>` entries from <name>.

{s} Skipped **<title>** (requested by **<user>**) | (autoplay)          (forceskip)

{e} Please include two valid indexes.
{e} Please provide two valid indexes.
{e} Can't move a track to the same position.
{e} `<n>` is not a valid position in the queue!
{s} Moved **<title>** from position `<a>` to `<b>`.

{w} The player is already paused! Use `{p}play` to unpause!
{s} Paused **<title>**. Type `{p}play` to unpause!

{e} Valid options are `off`, `all` or `single` (or leave empty to toggle between `off` and `all`)
{s} Repeat mode is now `<Off|All|Single>`

{e} `<text>` is not a valid integer!
{e} Position must be a valid integer between 1 and <n>!
{s} Skipped to **<title>**

{s} The player has stopped and the queue has been cleared.

<icon> Current volume is `<v>`
{e} Volume must be a valid integer between 0 and 150!
<icon> Volume changed from `<a>` to `<b>`
```

`repeat` also accepts `true`/`on` (all), `false` (off) and `one` (single).

### Admin commands

```
{e} Please include a prefix or NONE
{s} Prefix cleared.
{s} Custom prefix set to `<prefix>` on *<server>*

<⏩|🔢> Current queue type is: `<type>`.
{e} Invalid queue type. Valid types are: [linear|fair]
<⏩|🔢> Queue type was set to `<type>`.

{e} Please include a role name or NONE
{s} DJ role cleared; Only Admins can use the DJ commands.
{w} No Roles found matching "<text>"
{s} DJ commands can now be used by users with the **<role>** role.

{e} The provided value must be between 0 and 100!
{s} Skip percentage has been set to `<n>%` of listeners on *<server>*
{e} Please include an integer between 0 and 100 (default is 55). This number is the percentage of listening users that must vote to skip a song.

{e} Please include a text channel or NONE
{s} Music commands can now be used in any channel
{w} No Text Channels found matching "<text>"
{s} Music commands can now only be used in <#channel>

{e} Please include a voice channel or NONE
{s} Music can now be played in any channel
{w} No Voice Channels found matching "<text>"
{s} Music can now only be played in <#channel>

{w} Multiple <roles|text channels|voice channels> found matching "<text>":
 - <entry>                                     (up to 6 lines)
**And <n> more...**
```

### Owner commands

```
{e} Please include a playlist name or NONE
{s} Cleared the default playlist for **<server>**
{e} Could not find `<name>.txt`!
{s} The default playlist for **<server>** is now `<name>`

{w} Playlist Management Commands:              (playlist with no subcommand; one line per subcommand)
{e} Please provide a name for the playlist!
{s} Successfully created playlist `<name>`!
{e} Playlist `<name>` already exists!
{e} I was unable to create the playlist: <message>
{e} Playlist `<name>` doesn't exist!
{s} Successfully deleted playlist `<name>`!
{e} I was unable to delete the playlist: <message>
{e} Please include a playlist name and URLs to add!
{s} Successfully added <n> items to playlist `<name>`!
{e} I was unable to append to the playlist: <message>

{e} Invalid or missing URL
{s} Successfully changed avatar.
{e} Failed to set avatar.
{e} Could not load from provided URL.

{s} **<bot>** is now playing `<game>` | is no longer playing anything.
{s} **<bot>** is now streaming `<game>`
{s} **<bot>** is now listening to `<title>`
{s} **<bot>** is now watching `<title>`
{e} The game could not be set!
{e} Please include a twitch username and the name of the game to 'stream'
{e} Please include a title to listen to!
{e} Please include a title to watch!

{s} Name changed from `<old>` to `<new>`
{e} Name can only be changed twice per hour!
{e} That name is not valid!

{e} Please include one of the following statuses: `ONLINE`, `IDLE`, `DND`, `INVISIBLE`
{s} Set the status to `<STATUS>`
{e} The status could not be set!

{w} Shutting down...
```

`debug` uploads `debug_information.txt` (or replies `Debug Information: …` without the Attach Files permission).

## 5. Reaction menus and live messages

| Menu | Reactions | Who | Timeout | At the end | Status |
| --- | --- | --- | --- | --- | --- |
| Load the rest of a playlist (`play`, link with a selected track; needs Add Reactions) | 📥 🚫 | anyone | 30 s | reactions removed | planned |
| Search results (`search`, `scsearch`) | 1⃣ 2⃣ 3⃣ 4⃣ ❌, or type the number | the searcher | 60 s | menu message deleted | planned |
| Multiple users (`forceremove`) | 1⃣ to 4⃣ ❌ | the DJ | 60 s | | planned |
| Queue pages (`queue`), 10 per page, only if more than one page | ◀ ⏹ ▶, pages wrap, footer `Page <n>/<N>` | the caller | 60 s | reactions removed | planned |

| Live behavior | Status |
| --- | --- |
| The last now-playing message in each server is edited every 5 s; it stops when the message is deleted, editing fails, or nothing is playing (last edit shows "No music playing"). Off when `npimages` is on | planned |

## 6. Queue, playback and presence behavior

| Behavior | Status |
| --- | --- |
| **Fair queue** (default): a new song goes after your last queued song, just before anyone else would get a second turn | planned |
| **Linear queue**: a new song goes to the end. Switching type keeps the current order | planned |
| Repeat: when a song ends normally, `all` re-adds it at the end, `single` at the front. Skips do not re-add | planned |
| Vote skip: needed = ceil(listeners × ratio); listeners = non-bot, not deafened; server ratio, else `skipratio`. Votes reset on each song | planned |
| Queue empty: play the server's default playlist (it always yields to requested songs), else leave voice unless `stayinchannel` | leaving is built; the rest planned |
| On startup, if a server has both a default playlist and a `setvc` channel, join and play | planned |
| Alone (everyone else deafened or a bot) for `alonetimeuntilstop` seconds: stop, clear, leave. Checked every 5 s | planned |
| A song that fails mid-play is only logged; the next one starts | built |
| Presence: "loading..." and DND until ready. Default game `Playing Type @<bot> help` | planned |
| `songinstatus`: "Listening to `<title>`", only while the bot is in voice in at most one server | planned |
| Time display `H:MM:SS` / `MM:SS`, `LIVE` for streams | tested |

## 7. Settings (`config.txt`)

"Panel" means a labeled field in the web panel (phase 3). Before phase 3 these live in a local test config file.

| Key | Default | Meaning | In cratedeck | Status |
| --- | --- | --- | --- | --- |
| `token` | none | Discord bot token | Vault secret | planned |
| `owner` | `0` | Owner's user ID | Panel | planned |
| `prefix` | `@mention` | Global prefix | Panel | planned |
| `altprefix` | `NONE` | Second prefix | Panel | planned |
| `help` | `help` | Help command word | Panel | planned |
| `game` | `DEFAULT` | Activity (`NONE`, `Playing X`, `Listening to X`, `Watching X`, `Streaming user title`) | Panel | planned |
| `status` | `ONLINE` | `ONLINE`, `IDLE`, `DND`, `INVISIBLE` | Panel | planned |
| `songinstatus` | `false` | Song title as activity | Panel | planned |
| `success`, `warning`, `error`, `loading`, `searching` | see above | Reply emojis | Panel | planned |
| `npimages` | `false` | Thumbnails in now playing | Panel | planned |
| `stayinchannel` | `false` | Stay when the queue ends | Panel | planned |
| `maxtime` | `0` (no limit) | Longest track, seconds | Panel | planned |
| `maxytplaylistpages` | `10` | Playlist size limit, ×100 tracks | Panel | planned |
| `skipratio` | `0.55` | Vote skip share | Panel | planned |
| `alonetimeuntilstop` | `0` (off) | Seconds alone before leaving | Panel | planned |
| `playlistsfolder` | `Playlists` | Playlist folder | Per bot, fixed by the app | planned |
| `aliases { … }` | see section 3 | Custom aliases per command | Panel | planned |
| `loglevel` | `info` | Log detail | Panel | planned |
| `lyrics.default` | `A-Z Lyrics` | **Never read by the Java code** | Dropped, reported on import | planned |
| `transforms` | `{}` | URL rewriting | Not supported, reported on import | planned |
| `ytroutingplanner`, `ytipblocks` | `NONE`, `[]` | IP rotation | Not supported, reported on import | planned |
| `ytpotoken`, `ytvisitordata` | placeholders | Manual YouTube tokens | Ignored, reported on import | planned |
| `updatealerts` | `true` | DM the owner about new Java versions | Left out | planned |
| `eval`, `evalengine` | `false`, `Nashorn` | Run code from chat | Left out | planned |

## 8. Per-server settings (`serversettings.json`)

Keyed by server ID. All imported.

| Key | Type | Default | Status |
| --- | --- | --- | --- |
| `text_channel_id` | string | none | planned |
| `voice_channel_id` | string | none | planned |
| `dj_role_id` | string | none | planned |
| `volume` | number | 100 | planned |
| `default_playlist` | string | none | planned |
| `repeat_mode` | `OFF`, `ALL`, `SINGLE` | `OFF` | planned |
| `repeat` (old, boolean) | `true` means `ALL` | | planned |
| `prefix` | string | none | planned |
| `skip_ratio` | number, `-1` = unset | unset | planned |
| `queue_type` | `LINEAR`, `FAIR` | `FAIR` | planned |

## 9. Playlist files

One `.txt` file per playlist. One URL or `ytsearch:` query per line. Lines starting `#` or `//` are comments; `#shuffle` or `//shuffle` shuffles on load. New names: spaces become `_`, and `* ? | \ / " : < >` are removed. Status: planned.

## 10. Invite permissions and intents

| Item | Value | Status |
| --- | --- | --- |
| Permissions (`RECOMMENDED_PERMS`) | View Channel, Send Messages, Read Message History, Add Reactions, Embed Links, Attach Files, Manage Messages, Use External Emojis, Connect, Speak, Change Nickname | tested |
| Gateway intents | Guilds, Guild Messages, Direct Messages, Message Content (privileged), Guild Message Reactions, Guild Voice States | built |
| Startup | Java exits if "Public Bot" is on or the bot is verified | see section 12 |

## 11. Audio sources

| Source | Plan | Risk, from reading the library source (not yet run) | Status |
| --- | --- | --- | --- |
| YouTube videos | yt-dlp | Datacenter IPs are often blocked. Looking up a video works; playing it is not tested. Playlists planned | built |
| SoundCloud, Bandcamp, Vimeo | yt-dlp; HLS through ffmpeg | Real sites not tested | built |
| Twitch and other live streams | yt-dlp, then ffmpeg (decided by the owner) | Tested with local HLS (TS and fMP4 segments) and a local endless stream. Real sites not tested | built |
| Direct URLs and radio streams | yt-dlp, then songbird or ffmpeg | AAC+ and `.m3u`/`.pls` links unverified | built |
| Local files | one configured folder only | Java allows **any** path on the server | planned |

cratedeck runs yt-dlp itself, with `--` before anything a user typed. songbird's built-in wrapper does not add `--`, so text starting with `-` would run as a yt-dlp option.

The Java bot also registers Nico Nico, getyarn, Beam (shut down) and DuncteBot extras. They are not in the requested source list; see section 12.

## 12. Java quirks: decisions needed

**The owner has not accepted these, and nothing is built on the recommendations.** The last column
is what would be built if they are accepted. (Private addresses are already blocked, because the
specification itself requires that of the downloader. Row 9 is about whether that is also wanted
for people who play links from their home network.)

| # | Java behavior | Recommendation |
| --- | --- | --- |
| 1 | With the default prefix, help lines in `play`, `pause` and `playlist` say `@mentionplay` | Fix: show `@<bot> play` |
| 2 | `settings` title has a stray line break inside `**` | Fix |
| 3 | `help` footer shows `#0000` for new-style usernames | Fix: drop the number |
| 4 | `remove` ignores the owner and an `@everyone` DJ role when removing other people's songs | Fix: use the normal DJ rule |
| 5 | `@mention` only works when configured as a prefix | Keep parity |
| 6 | The bot refuses to run if "Public Bot" is on | Keep. The requested warning for "off" then becomes an information note, or it would show on every healthy bot |
| 7 | The bot leaves the Discord Bot List server and posts a notice there | Drop |
| 8 | `shutdown` stops the whole program | With several bots: stop only that bot |
| 9 | Any user can play any HTTP URL (including your LAN) and any local file | Change: block private addresses; local files from one folder (required by the spec) |
| 10 | Lyrics are scraped from web pages | Replace with the LRCLIB API (no key; not yet verified); reply texts unchanged |
| 11 | A song that fails mid-play is silent | Add a short error message |
| 12 | Nico Nico, getyarn, DuncteBot sources | Drop |

## 13. Deliberate changes required by the spec

`eval`, the desktop window and Java update alerts are left out. There is no manual YouTube token setting. Local files come from one configured folder only.

## 14. Tests

The two Java tests do not protect much:

- `FairQueueTest` only checks the queue **length** after 100 adds. It would pass with no fairness at all.
- `TimeUtilTest` checks time parsing. It is worth porting as is (including `99:9:999`, `1h2m3m4s5s`, `+5`/`-5`, and the rejected inputs).

cratedeck needs its own ordering tests for the fair queue, vote-skip counts and DJ rules. Status: planned.
