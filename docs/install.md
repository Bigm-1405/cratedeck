# Install (test build)

This installs **one bot by hand**, so that you can hear it play. The one-script installer and the
web panel come in phase 3.

> **Tested:** every command in steps 2 to 5 on a clean Debian 13.8 system running inside a
> container, including the service start-up and its sandbox.
> **Not tested:** a real server, a real bot token, and anything you can hear.

## What you need

- A server running Debian 13 (x86_64), and an account on it that can use `sudo`.
  (No `sudo`? Log in as root and leave the word out.)
- A Discord bot token and your Discord user ID: follow [discord-setup.md](discord-setup.md) first.

## 1. Get the build onto the server

1. On GitHub, open this repository, then **Actions**, then the newest green **CI** run.
2. Under **Artifacts**, download `cratedeck-x86_64-linux`. GitHub asks you to be logged in.
3. Copy the downloaded zip to your server. From your own computer (change the name and address):

```sh
scp cratedeck-x86_64-linux.zip you@your-server:
```

## 2. Install the packages

From here on, type the commands on the server.

```bash
sudo apt update
sudo apt install -y ffmpeg curl unzip ca-certificates
mkdir -p ~/cratedeck-install
cd ~/cratedeck-install
unzip -o ~/cratedeck-x86_64-linux.zip
sha256sum -c SHA256SUMS
```

Every line of the last command must end in `OK`.

## 3. Install cratedeck, yt-dlp and Deno

The versions are fixed and the checksums are checked. **Stop if a check does not say `OK`.**

```bash
sudo install -d -m 755 /opt/cratedeck /etc/cratedeck
sudo install -m 755 cratedeck /opt/cratedeck/cratedeck

curl -fLO https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp_linux
echo "57fb976d662123be366065e364f0f4a8924007c2988c7b1ca3b309201333cc7a  yt-dlp_linux" | sha256sum -c - && sudo install -m 755 yt-dlp_linux /opt/cratedeck/yt-dlp

curl -fLO https://github.com/denoland/deno/releases/download/v2.9.10/deno-x86_64-unknown-linux-gnu.zip
echo "8ce63c0f2940d01c56d01c24669876398f2308ace98791f0648e882e09cb2b63  deno-x86_64-unknown-linux-gnu.zip" | sha256sum -c - && unzip -o deno-x86_64-unknown-linux-gnu.zip && sudo install -m 755 deno /opt/cratedeck/deno
```

## 4. Settings and token

```bash
sudo install -m 644 resolv.conf /etc/cratedeck/resolv.conf
sudo install -m 644 config.example.toml /etc/cratedeck/config.toml
sudo nano /etc/cratedeck/config.toml
```

In the editor, replace the number after `owner =` with **your** user ID. Save with `Ctrl+O`,
`Enter`, then leave with `Ctrl+X`.

Now the token. These lines keep it off the screen and out of your shell history:

```bash
sudo install -m 600 /dev/null /etc/cratedeck/token
read -rsp 'Paste the bot token, then press Enter: ' TOKEN; echo
printf '%s\n' "$TOKEN" | sudo tee /etc/cratedeck/token > /dev/null
unset TOKEN
```

## 5. Start it

```bash
sudo install -m 644 cratedeck.service /etc/systemd/system/cratedeck.service
sudo systemctl daemon-reload
sudo systemctl enable --now cratedeck
sleep 10
sudo journalctl -u cratedeck -n 20 --no-pager
```

A good start shows the versions of yt-dlp, ffmpeg and Deno, then `connected as <your bot>`.
Anything else: see [troubleshooting.md](troubleshooting.md).

The bot starts again by itself after a reboot.

## 6. Listen

Join a voice channel, then type in a text channel (use your bot's name). When you type `@`, pick
the bot itself from the list, not the role with the same name:

```text
@YourBot play https://www.youtube.com/watch?v=jNQXAC9IVRw
```

That is a 19-second clip. Then try the checklist in the phase 0 pull request.

## Install a newer test build

Repeat step 1, then:

```bash
cd ~/cratedeck-install
unzip -o ~/cratedeck-x86_64-linux.zip
sha256sum -c SHA256SUMS
sudo install -m 755 cratedeck /opt/cratedeck/cratedeck
sudo install -m 644 cratedeck.service /etc/systemd/system/cratedeck.service
sudo systemctl daemon-reload
sudo systemctl restart cratedeck
```

## Remove it

```sh
sudo systemctl disable --now cratedeck
sudo rm /etc/systemd/system/cratedeck.service
sudo systemctl daemon-reload
sudo rm -rf /opt/cratedeck /var/cache/cratedeck /var/cache/private/cratedeck
sudo rm -rf /etc/cratedeck   # this also deletes your token and settings
rm -rf ~/cratedeck-install
```

## What the service may and may not do

The bot, and the yt-dlp, Deno and ffmpeg processes it starts, run as a temporary user with no
rights of its own. They **cannot** connect to the server itself or to your home network, and use
IPv4 only. Their DNS lookups go to `1.1.1.1` (Cloudflare) and `9.9.9.9` (Quad9) instead of your
router; edit `/etc/cratedeck/resolv.conf` to change that. This means a link to something on your
own network will not play.

If your server has a public IP address on its own network card (a rented server, not a home
server), the bot can still reach services on that address.
