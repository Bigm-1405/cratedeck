#!/bin/sh
# Stands in for a yt-dlp that never answers. Like the real standalone build, it has a child.
for last; do :; done
sleep 60 &
echo $! > "${last#*file=}"
wait
