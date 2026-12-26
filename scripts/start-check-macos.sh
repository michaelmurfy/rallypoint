#!/bin/sh
# Do the macOS engines start on an Apple silicon Mac? They are cross-built on an Intel one, which cannot run them.
# No game files: Generals gets as far as its maths fingerprint and its "serious error" box, Red Alert 2 draws ten frames.
# Usage: start-check-macos.sh generals|ra2 FOLDER (the downloaded artifact)
set -eu
what=$1 folder=$(cd "$2" && pwd)
work=$(mktemp -d) && cd "$work" && export HOME="$work"
# The maths every platform has to agree on to play together (GlobalData::generateExeCRC). Change it with DetMath only.
want="sin/cos/tan 0E957ADD, inverse trig 08B19351, exp/log/pow/sqrt 97B98697, object matrices D72F1708, double precision 754FD989"
case $what in
  generals) chmod +x "$folder/generalszh"; set -- "$folder/generalszh" -win -xres 800 -yres 600 ;;
  ra2) chmod +x "$folder/RA2.app/Contents/MacOS/RA2"; codesign --verify --deep --strict "$folder/RA2.app"
    set -- "$folder/RA2.app/Contents/MacOS/RA2" --smoke-test ;;
esac
"$@" > log 2>&1 &
pid=$!
# macOS has no timeout(1), and Generals' error box waits for a click.
for _ in $(seq 90); do
  kill -0 $pid 2>/dev/null || break
  [ "$what" = generals ] && grep -q 'math fingerprint' log && break
  sleep 1
done
running=0; kill -9 $pid 2>/dev/null && running=1
code=0; wait $pid 2>/dev/null || code=$?
cat log
case $what in
  generals) grep -qF "math fingerprint: $want" log || { echo "::error::Generals did not start (exit $code), or its maths differs from the other platforms'"; exit 1; } ;;
  ra2) [ "$running$code" = 00 ] || { echo "::error::Red Alert 2 did not start (exit $code)"; exit 1; } ;;
esac
