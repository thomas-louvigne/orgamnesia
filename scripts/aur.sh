#!/usr/bin/env bash
# Publish the version of packaging/arch-release/PKGBUILD on the AUR. Run it right
# after pushing main with a new version: it waits for the Release workflow (the
# tag vX.Y.Z, then the .pkg.tar.zst attached to the release), publishes, then
# pushes main for the checksum commit of orgamnesia-bin.
#
#   scripts/aur.sh        both packages
#   scripts/aur.sh src    orgamnesia      (built from the tag vX.Y.Z)
#   scripts/aur.sh bin    orgamnesia-bin  (the .pkg.tar.zst attached to the release)
#
# The AUR clones are in ~/aur (AUR_DIR to change it), cloned there if missing.
set -euo pipefail
cd "$(dirname "$0")/.."
what="${1:-all}"
aur="${AUR_DIR:-$HOME/aur}"
v=$(sed -n 's/^pkgver=//p' packaging/arch-release/PKGBUILD)
url=$(sed -n 's/^url="\(.*\)"/\1/p' packaging/arch-release/PKGBUILD)
pkg="$url/releases/download/v$v/orgamnesia-$v-1-x86_64.pkg.tar.zst"

# The SSH key's passphrase is asked now, not after the wait: both servers once
echo "Unlocking the SSH key (GitHub, AUR)…"
git ls-remote origin HEAD >/dev/null
ssh -o BatchMode=no aur@aur.archlinux.org help >/dev/null 2>&1 \
    || { echo "The AUR refuses the SSH key." >&2; exit 1; }

# The AUR clones, made now if missing (a new machine, a cleaned home), not after the wait
case "$what" in src) pkgs=(orgamnesia) ;; bin) pkgs=(orgamnesia-bin) ;; *) pkgs=(orgamnesia orgamnesia-bin) ;; esac
for p in "${pkgs[@]}"; do
    [[ -d "$aur/$p/.git" ]] && continue
    echo "Cloning $p from the AUR into $aur/$p…"
    mkdir -p "$aur"
    git clone -q "ssh://aur@aur.archlinux.org/$p.git" "$aur/$p"
done

# Each round uses the key (git ls-remote), so the agent keeps it unlocked:
# its idle limit is 30 min, its total limit 2 h, hence the 110 min here.
# A failed workflow (CI or Release) of main's commit stops the wait (public API,
# 60 requests an hour without a token: one round every 90 s).
runs="https://api.github.com/repos/${url#https://github.com/}/actions/runs?head_sha=$(git rev-parse origin/main)"
echo "Waiting for the release v$v on GitHub (Ctrl+C to stop)…"
deadline=$((SECONDS + 110 * 60))
until git ls-remote --exit-code --tags origin "refs/tags/v$v" >/dev/null \
      && { [[ "$what" == src ]] || curl -fsIL -o /dev/null "$pkg"; }; do
    (( SECONDS < deadline )) || { echo "Still no release v$v after 110 min: look at the Release workflow." >&2; exit 1; }
    if curl -fsSL "$runs" 2>/dev/null | grep -q '"conclusion": *"\(failure\|cancelled\)"'; then
        echo " a workflow of main's commit failed (CI or Release): $url/actions" >&2; exit 1
    fi
    printf '.'; sleep 90
done
echo " ready."

# Copy PKGBUILD and .SRCINFO from $1 to the AUR clone $2, commit, push
publish() {
    git -C "$2" pull -q --rebase
    cp "$1/PKGBUILD" "$1/.SRCINFO" "$2/"
    git -C "$2" add PKGBUILD .SRCINFO
    if git -C "$2" diff --cached --quiet; then echo "$2: already up to date"; return; fi
    git -C "$2" commit -q -m "$(basename "$2") $v"
    git -C "$2" push origin HEAD:master   # the AUR only takes master
    echo "$2: $v published"
}

if [[ "$what" == all || "$what" == src ]]; then
    publish packaging/arch-release "$aur/orgamnesia"
fi

if [[ "$what" == all || "$what" == bin ]]; then
    sum=$(curl -fsSL "$pkg" | sha256sum | cut -d' ' -f1) && [[ "$sum" != e3b0c442* ]] \
        || { echo "The release has no $pkg yet (job Arch Linux package)." >&2; exit 1; }
    sed -i "s/^pkgver=.*/pkgver=$v/; s/^pkgrel=.*/pkgrel=1/; s/^sha256sums_x86_64=.*/sha256sums_x86_64=('$sum')/" packaging/arch-bin/PKGBUILD
    scripts/srcinfo.sh packaging/arch-bin
    files=(packaging/arch-bin/PKGBUILD packaging/arch-bin/.SRCINFO)
    git diff --quiet HEAD -- "${files[@]}" || git commit -q -m "orgamnesia-bin $v: checksum of the release's package" -- "${files[@]}"
    publish packaging/arch-bin "$aur/orgamnesia-bin"
    git push -q origin main
    echo "main pushed (checksum of orgamnesia-bin)"
fi
