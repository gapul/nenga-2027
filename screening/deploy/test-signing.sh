#!/bin/sh
set -eu
cd "$(dirname "$0")"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/bin" "$tmp/trust"
chmod 755 "$tmp/bin" "$tmp/trust"
binary="$tmp/bin/screening"
verify="$tmp/bin/verify-screening"
signers="$tmp/trust/allowed_signers"

# Adapt the fixed VPS paths and ownership to an unprivileged disposable tree.
format="stat -c '%u:%g:%a'"
if [ "$(uname)" = Darwin ]; then
    format="stat -f '%u:%g:%Lp'"
fi
sed -e "s|for dir in .*; do|for dir in $tmp/bin $tmp/trust; do|" \
    -e "s|/usr/local/libexec/|$tmp/bin/|g" -e "s|/etc/screening-trust/|$tmp/trust/|g" \
    -e "s|0:0:|$(id -u):$(id -g):|" -e "s|stat -c '%u:%g:%a'|$format|" \
    verify-screening > "$verify"
cp /usr/bin/true "$binary"
chmod 755 "$verify" "$binary"
ssh-keygen -q -t ed25519 -N '' -f "$tmp/key"
printf 'screening-release namespaces="screening-release-v1,screening-notify-v1" %s\n' "$(cat "$tmp/key.pub")" > "$signers"
sh sign-release.sh "$tmp/key" "$binary"
chmod 644 "$binary.sig" "$signers"
"$verify"
reject() {
    if "$verify"; then
        echo "Unexpected acceptance: $1" >&2
        exit 1
    fi
}
chmod 666 "$signers"
reject writable-key
chmod 644 "$signers"
mv "$binary" "$binary.real"
ln -s "$binary.real" "$binary"
reject symlink
rm "$binary"
mv "$binary.real" "$binary"
printf 'modified' >> "$binary"
reject modified-binary
cp /usr/bin/true "$binary"
"$verify"
notify="$tmp/bin/screening-notify"
cp "$binary" "$notify"
chmod 755 "$notify"
sh sign-release.sh "$tmp/key" "$notify"
chmod 644 "$notify.sig"
"$verify" screening-notify
cp "$notify.sig" "$binary.sig"
reject wrong-purpose
rm "$binary.sig"
reject missing-signature
echo 'Release verification checks passed'
