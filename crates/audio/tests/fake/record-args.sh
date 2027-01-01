#!/bin/sh
# Stands in for yt-dlp: writes the arguments it got to the file named in the link.
for last; do :; done
printf '%s\n' "$@" > "${last#*file=}"
echo '{"title":"Fake","url":"https://cdn.example/a.webm","protocol":"https","ext":"webm","acodec":"opus","duration":3}'
