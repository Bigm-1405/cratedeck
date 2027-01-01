#!/bin/sh
# Stands in for ffmpeg: far more complaints than a pipe holds, then two seconds of silence.
timeout 10 sh -c 'i=0
while [ $i -lt 3000 ]; do
  echo "a complaint about the stream, long and repeated enough to fill the pipe ..................." >&2
  i=$((i + 1))
done'
head -c 768000 /dev/zero
