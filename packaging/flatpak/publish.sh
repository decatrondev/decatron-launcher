#!/usr/bin/env bash
# Arma el Flatpak, lo firma y lo publica en https://<dominio>/flatpak/ (repositorio propio, como Mirai Shin).
# Uso: packaging/flatpak/publish.sh [beta|stable]   (beta = canal de pruebas; stable solo para versiones terminadas)
# La llave de firma está en ~/.launcher-flatpak-gpg (sin copia en el repo); la pública, en launcher-flatpak.gpg.
set -euo pipefail
cd "$(dirname "$0")"
branch="${1:-beta}"
case "$branch" in beta|stable) ;; *) echo "rama inválida: $branch"; exit 2;; esac
gpg_home="$HOME/.launcher-flatpak-gpg"
publish_dir="${FLATPAK_PUBLISH_DIR:-/var/www/html/launcher-flatpak}"
key="$(gpg --homedir "$gpg_home" --list-secret-keys --with-colons | awk -F: '/^sec/{print $5; exit}')"
[ -n "$key" ] || { echo "no hay llave de firma en $gpg_home"; exit 1; }
id=net.decatron.launcher
mapfile -t b < <(node -p 'const b=require("../../brand.json"); [b.name, b.slug, b.domain].join("\n")')
name=${b[0]} slug=${b[1]} domain=${b[2]}
url="https://$domain/flatpak/repo/"
pub="$(base64 -w0 launcher-flatpak.gpg)"

./build.sh "$branch"
flatpak build-sign --gpg-sign="$key" --gpg-homedir="$gpg_home" repo "$id" "$branch"
flatpak build-update-repo --gpg-sign="$key" --gpg-homedir="$gpg_home" --title="$name" --generate-static-deltas --prune repo

mkdir -p "$publish_dir"
rsync -a --delete repo/ "$publish_dir/repo/"
ref="$publish_dir/$id.flatpakref"; [ "$branch" = beta ] && ref="$publish_dir/$id-beta.flatpakref"
cat > "$ref.new" <<REF
[Flatpak Ref]
Title=$name
Name=$id
Branch=$branch
Url=$url
SuggestRemoteName=$slug
IsRuntime=false
RuntimeRepo=https://dl.flathub.org/repo/flathub.flatpakrepo
GPGKey=$pub
REF
cat > "$publish_dir/$slug.flatpakrepo.new" <<REPO
[Flatpak Repo]
Title=$name
Url=$url
Homepage=https://$domain
DefaultBranch=$branch
GPGKey=$pub
REPO
mv "$ref.new" "$ref"; mv "$publish_dir/$slug.flatpakrepo.new" "$publish_dir/$slug.flatpakrepo"
chmod -R a+rX "$publish_dir"
echo "Publicado ($branch). Instalar: flatpak install --user https://$domain/flatpak/$(basename "$ref")"
