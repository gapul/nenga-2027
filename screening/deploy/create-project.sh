#!/bin/sh
# This stage may create one project. Never link billing or enable compute.
set -eu
id=${GCP_PROJECT:?set a new project ID}
printf '%s\n' "$id" | grep -Eq '^[a-z][a-z0-9-]{4,28}[a-z0-9]$' || exit 2
case "${1:-plan}" in
    plan) echo "gcloud projects create $id --name=First-Dream-2027"; exit ;;
    create) gcloud projects create "$id" --name=First-Dream-2027 ;;
    check) ;;
    *) exit 2 ;;
esac
state=$(gcloud projects describe "$id" --format='value(lifecycleState)')
test "$state" = ACTIVE
billing=$(gcloud billing projects describe "$id" --format='value(billingEnabled)')
case "$billing" in
    False|false) echo "$id ACTIVE, billing disabled" ;;
    *) echo "Cannot confirm billing is disabled" >&2; exit 1 ;;
esac
