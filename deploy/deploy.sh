#!/usr/bin/env bash
# Publishes the PC Sensors download page at https://<host>/project-sensors/. The executable itself
# is served by the GitHub release (releases/latest/download/pc-sensors.exe); the page only shows
# its version, size and SHA-256. Run by the CI on a version tag; works by hand as well.
#
#   deploy/deploy.sh --host <host> --exe <path to pc-sensors.exe> --version <x.y.z>
#                    [--user <user>]          default root
#                    [--key <private key>]    default ~/.ssh/id_ed25519
#                    [--stage-only]           build the page into target/site, upload nothing
#
# The machine needs only Apache serving /var/www/html at the site root; the first run creates the
# project's directory. The host and the user are always given on the command line, never written here.
set -euo pipefail
cd "$(dirname "$0")/.."

host=
user=root
key="$HOME/.ssh/id_ed25519"
exe=
version=
stage_only=false
while (($#)); do
    case "$1" in
        --host) shift; host="$1" ;;
        --user) shift; user="$1" ;;
        --key) shift; key="$1" ;;
        --exe) shift; exe="$1" ;;
        --version) shift; version="$1" ;;
        --stage-only) stage_only=true ;;
        *) echo "unknown option: $1" >&2; exit 2 ;;
    esac
    shift
done

say() { printf '\033[36m==> %s\033[0m\n' "$*"; }
die() { echo "error: $*" >&2; exit 1; }

[[ -f "$exe" ]] || die "no executable at '$exe' (--exe)"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+ ]] || die "--version must look like 1.2.3"
if ! $stage_only; then
    [[ -n "$host" ]] || die "--host is required"
    [[ -f "$key" ]] || die "no SSH key at $key (--key)"
fi

web_dir=/var/www/html/project-sensors
stage=target/site

say "staging the page"
rm -rf "$stage"
mkdir -p "$stage"
size=$(awk -v b="$(wc -c < "$exe")" 'BEGIN { printf "%.1f Mo", b / 1048576 }')
sha=$(sha256sum "$exe" | cut -d ' ' -f 1)
sed -e "s|__VERSION__|$version|g" \
    -e "s|__SIZE__|$size|g" \
    -e "s|__SHA256__|$sha|g" \
    -e "s|__DATE__|$(date -u +%Y-%m-%d)|g" \
    deploy/site/index.html > "$stage/index.html"
if $stage_only; then
    say "staged, nothing uploaded: $stage"
    exit 0
fi

ssh_opts=(-i "$key" -o BatchMode=yes -o ConnectTimeout=20)
remote="$user@$host"

say "uploading to $host"
ssh "${ssh_opts[@]}" "$remote" "install -d -m 755 $web_dir"
scp "${ssh_opts[@]}" "$stage/index.html" "$remote:$web_dir/.index.html.new"
# A rename is atomic: a visitor gets either the old page or the new one.
ssh "${ssh_opts[@]}" "$remote" "chmod 644 $web_dir/.index.html.new && mv -f $web_dir/.index.html.new $web_dir/index.html"

url="https://$host/project-sensors/"
say "checking $url"
code=$(curl -s -o /dev/null -w '%{http_code}' "$url")
[[ "$code" == 200 ]] || die "the page answered $code"
curl -s "$url" | grep -q "$version" || die "the page does not show version $version"
printf '\033[32mPC Sensors %s is online at %s\033[0m\n' "$version" "$url"
