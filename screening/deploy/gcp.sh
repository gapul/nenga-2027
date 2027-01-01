#!/bin/sh
# Run locally. New dedicated project only. No public ingress on creation.
set -eu
name=first-dream-2027
region=us-central1
zone=us-central1-a
mode=${1:-plan}
case "$mode" in
  plan) project=example-project ;;
  provision|close) project=${GCP_PROJECT:?set the dedicated project ID} ;;
  *) exit 2 ;;
esac
compute() {
    if [ "$mode" = plan ]; then
        echo gcloud --project="$project" compute "$@"
    else
        gcloud --project="$project" compute "$@"
    fi
}
if [ "$mode" = close ]; then
    compute firewall-rules update "$name-public" --disabled
    exit
fi
if [ "$mode" = provision ]; then
    cd "$(dirname "$0")/.."
    python3 -B preflight.py
    enabled=$(gcloud --project="$project" services list --enabled --format='value(config.name)')
    for api in compute.googleapis.com iap.googleapis.com oslogin.googleapis.com; do
        printf '%s\n' "$enabled" | grep -Fxq "$api" || {
            echo "Required API missing: $api" >&2
            exit 1
        }
    done
    billing=$(gcloud billing projects describe "$project" --format='value(billingEnabled)')
    case "$billing" in True|true) ;; *) echo "Billing not enabled" >&2; exit 1 ;; esac
    existing=$(compute instances list --limit=1 --format='value(name)')
    [ -z "$existing" ] || { echo "Expected a dedicated project without existing VMs" >&2; exit 1; }
fi
compute networks create "$name" --subnet-mode=custom
compute networks subnets create "$name" --network="$name" --region="$region" --range=10.27.0.0/28
compute firewall-rules create "$name-iap" --network="$name" --direction=INGRESS --action=ALLOW \
    --source-ranges=35.235.240.0/20 --target-tags="$name" --rules=tcp:22,tcp:2222
compute firewall-rules create "$name-public" --disabled --network="$name" --direction=INGRESS \
    --action=ALLOW --source-ranges=0.0.0.0/0 --target-tags="$name-public" --rules=tcp:22,tcp:80,tcp:443
compute addresses create "$name" --region="$region"
ip=$(compute addresses describe "$name" --region="$region" --format='value(address)')
if [ "$mode" = plan ]; then ip=RESERVED_ADDRESS; fi
test -n "$ip"
compute instances create "$name" --zone="$zone" --machine-type=e2-micro \
    --image-family=debian-12 --image-project=debian-cloud --boot-disk-type=pd-standard \
    --boot-disk-size=15GB --subnet="$name" --address="$ip" --tags="$name" \
    --no-service-account --no-scopes --shielded-secure-boot --shielded-vtpm \
    --shielded-integrity-monitoring --metadata=enable-oslogin=TRUE,block-project-ssh-keys=TRUE,serial-port-enable=FALSE
