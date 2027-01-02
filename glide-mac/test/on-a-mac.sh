#!/bin/sh
# Runs the real app on the Mac of the build service, and writes pictures of it into the log as text.
cd "$(dirname "$0")/.."
glide=dist/Glide.app/Contents/MacOS/Glide
settings="$HOME/Library/Application Support/Glide/settings.txt"
swiftc -O test/mouse.swift -o dist/mouse
picture() {
    screencapture -x "dist/$1.png"
    sips -s format jpeg -s formatOptions 60 ${3:+-c $3} ${2:+-Z $2} "dist/$1.png" --out "dist/$1.jpg" >/dev/null 2>&1
    echo "PICTURE $1 $(base64 -i "dist/$1.jpg" | tr -d '\n')"
}
change() { # name value, then start again
    kill $pid; sleep 1
    sed -i '' "s/^$1 .*/$1 $2/" "$settings"
}
start() { "$glide" "$@" 2>&1 & pid=$!; sleep 4; }

sw_vers
"$glide" --probe
start --window
sleep 3
dist/mouse move 300 300 700 420; dist/mouse drag 300 400 620 430; picture window 1400; dist/mouse click 620 430
kill -0 $pid || { echo "GLIDE DIED"; exit 1; }
ps -o %cpu,rss,command -p $pid
change bend 1; start
dist/mouse move 300 300 600 300; sleep 1; picture glass 1400
change material 3; start
dist/mouse move 300 300 600 300; sleep 1; picture clay 1400
sleep 8; ps -o %cpu,rss,command -p $pid
kill -0 $pid || { echo "GLIDE DIED"; exit 1; }
cat "$settings"
kill $pid
