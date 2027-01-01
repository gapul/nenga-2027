#!/bin/sh
set -eu
key=${1:?usage: sign-release.sh private-key binary}
binary=${2:?usage: sign-release.sh private-key binary}
if [ -e "$binary.sig" ] || [ -L "$binary.sig" ]; then
    echo "Existing signature: $binary.sig. Use a fresh build directory." >&2
    exit 1
fi
case ${binary##*/} in
    screening) namespace=screening-release-v1 ;;
    screening-notify) namespace=screening-notify-v1 ;;
    *) echo "Unknown release binary" >&2; exit 1 ;;
esac
ssh-keygen -Y sign -f "$key" -n "$namespace" "$binary"
