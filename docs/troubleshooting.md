# Troubleshooting

Start here. This shows what the bot did last:

```sh
sudo journalctl -u cratedeck -n 100 --no-pager
```

and this follows it live while you try a command (`Ctrl+C` to leave):

```sh
sudo journalctl -u cratedeck -f
```

The log never contains your token, and web addresses in it are cut down to the site name, because
full ones can include your server's public IP address. `systemctl status cratedeck` is different:
it shows the full command of a running `ffmpeg`, address included, so do not post that publicly.

## The bot does not start

| The log says | Do this |
| --- | --- |
| `Discord rejected the token` | Reset the token on Discord and enter it again ([install.md](install.md), step 4), then `sudo systemctl restart cratedeck` |
| `Discord refused the intents` | Switch on **Message Content Intent** ([discord-setup.md](discord-setup.md), step 3) |
| `` set `owner` in ... `` | Put your user ID in `/etc/cratedeck/config.toml` |
| `mistake in the config file` | The line below it says what is wrong |
| `systemd passed no token to this service` | Check that `/etc/cratedeck/token` exists and that the service file has the `LoadCredential` line, then `sudo systemctl daemon-reload` |
| `cannot run /opt/cratedeck/...` | Repeat step 3 of the install |
| `could not talk to Discord` | Check the server's internet connection and DNS (below) |

## The bot is online but does not answer

- Only the owner gets answers in this build. Check that `owner` is **your** user ID.
- With the default prefix you must mention the bot itself, not a role with the same name.
- The bot needs View Channel and Send Messages in that text channel.

## "I am unable to connect"

Give the bot **Connect** and **Speak** on that voice channel.

## It says "Added ..." but you hear nothing

Send the output of `sudo journalctl -u cratedeck -n 100 --no-pager` along with the link.
A line starting `could not play` names the reason. Also check that the bot is not server-muted
and that your own volume for the bot is not at zero (right-click the bot in the voice channel).

Voice needs outgoing UDP. A strict firewall on the server or router can block it.

## YouTube problems

YouTube changes often and blocks some addresses. Errors such as
`Sign in to confirm you're not a bot` or `No video formats found` usually mean that. PO tokens,
which help with this, arrive in phase 3. Until then, a newer yt-dlp may help; updating from the
web panel is planned for phase 4.

If a long YouTube song stutters or stops early, send the log. This build downloads a song in one
request, while yt-dlp would fetch it in pieces to avoid being slowed down.

## DNS does not work

The service uses its own DNS servers, listed in `/etc/cratedeck/resolv.conf`. If your network
blocks them, put a **public** DNS server there (an address on your home network will not work),
then `sudo systemctl restart cratedeck`.

## Locked vault, forgotten password

Not built yet. Both arrive with the web panel in phase 3.
