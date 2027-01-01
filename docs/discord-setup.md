# Set up the bot on Discord

> The developer portal names below come from Discord's developer documentation. The names in the
> Discord app itself (step 5) are from memory and not verified.

## 1. Create the application

1. Open <https://discord.com/developers/applications> and log in.
2. **New Application**, give it the name your bot should have, and create it.
3. On the **General Information** page, copy the **Application ID**. You need it in step 4.

## 2. Get the token

1. Open the **Bot** page.
2. Under **Token**, use **Reset Token** and copy the token. Discord shows it only once.

The token is the password of your bot. Do not paste it into a chat, a screenshot or a file you
share. If it leaks, reset it: the old one stops working.

## 3. Turn on the Message Content intent

Still on the **Bot** page, under **Privileged Gateway Intents**, switch on
**Message Content Intent** and save. Without it the bot refuses to start.

## 4. Invite the bot to your server

Open this address in your browser, with your Application ID in place of `APPLICATION_ID`:

```text
https://discord.com/oauth2/authorize?client_id=APPLICATION_ID&scope=bot&permissions=70642752
```

The number asks for: View Channel, Send Messages, Read Message History, Add Reactions, Embed
Links, Attach Files, Manage Messages, Use External Emojis, Connect, Speak and Change Nickname.
It does not ask for Administrator.

If your application has **Public Bot** switched off, only you can use this link.

## 5. Find your own user ID

In the Discord app: **User Settings**, **Advanced**, switch on **Developer Mode**. Then
right-click your own name and choose **Copy User ID**. This is the `owner` in the config file.
It is a long number, and it is **not** the Application ID from step 1.
