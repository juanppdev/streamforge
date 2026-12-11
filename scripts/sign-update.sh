#!/usr/bin/env bash
set -euo pipefail
: "${STREAMFORGE_SIGNING_KEY:?Missing Ed25519 PEM private key}"
umask 077
key=$(mktemp)
trap 'rm -f "$key"' EXIT
printf '%s\n' "$STREAMFORGE_SIGNING_KEY" > "$key"
actual=$(openssl pkey -in "$key" -pubout -outform DER | tail -c 32 | xxd -p -c 32)
expected=$(tr -d '\r\n' < assets/update-public-key.hex)
[[ "$actual" == "$expected" ]] || { echo 'Signing key mismatch'; exit 1; }
openssl pkeyutl -sign -rawin -inkey "$key" -in dist/update.json -out dist/update.json.sig
