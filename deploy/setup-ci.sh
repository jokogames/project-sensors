#!/usr/bin/env bash
# One-time (or rotation) setup of the CI deploy key for PC Sensors.
# Creates ~/.ssh/project-sensors-ci, authorizes it on root@jokogames.com (also in
# /root/.ssh/instance_keys, which Scaleway's scw-fetch-ssh-keys keeps at boot),
# and stores the private key in the repository's DEPLOY_SSH_KEY secret.
set -euo pipefail
HOST=${1:-jokogames.com}
KEY="$HOME/.ssh/project-sensors-ci"
REPO=jokogames/project-sensors

[ -f "$KEY" ] || ssh-keygen -q -t ed25519 -N "" -C project-sensors-ci -f "$KEY"
pub=$(cat "$KEY.pub")
ssh "root@$HOST" "touch /root/.ssh/instance_keys /root/.ssh/authorized_keys \
    && (grep -qxF '$pub' /root/.ssh/instance_keys || echo '$pub' >> /root/.ssh/instance_keys) \
    && (grep -qxF '$pub' /root/.ssh/authorized_keys || echo '$pub' >> /root/.ssh/authorized_keys)"
gh secret set DEPLOY_SSH_KEY --repo "$REPO" < "$KEY"
gh secret set DEPLOY_HOST --repo "$REPO" --body "$HOST"
gh secret set DEPLOY_USER --repo "$REPO" --body root
ssh -o BatchMode=yes -i "$KEY" "root@$HOST" true && echo "CI key OK"
# The failed deployment of the last tag, again, now that the key works.
run=$(gh run list --repo "$REPO" --event push -L 1 --json databaseId -q ".[0].databaseId")
gh run rerun "$run" --repo "$REPO" --failed && echo "Deploy started again: gh run watch $run --repo $REPO"
