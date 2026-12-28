#!/usr/bin/env bash
# Publica una versión de Windows en <downloads de brand.json> con la lista de versiones firmada (ed25519).
#
#   scripts/publish-release.sh <versión> <estable|pruebas> --ci <id de la corrida de «release»>
#       [--reuse] [--min-version <v>] [--notes-es <t>] [--notes-en <t>]
#   (las notas van una por línea: separarlas con \n)
#
# - Los archivos van a <carpeta>/archivos/<versión>/ con nombres fijos y no se pisan nunca.
# - La lista del canal se reemplaza al final y de golpe (mv), después de comprobarlo todo.
# - La llave privada está en /root/.secrets: se lee con sudo, nunca se copia ni se muestra.
# - Variables para pruebas: DESCARGAS_DIR, DESCARGAS_URL, SIGNING_KEY, SKIP_REMOTE_CHECK=1.
# El Flatpak de Linux se publica aparte: packaging/flatpak/publish.sh.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
brand() { node -p "require('$ROOT/brand.json')['$1']"; }
SLUG="$(brand slug)"
DESCARGAS_DIR="${DESCARGAS_DIR:-/var/www/html/launcher-descargas}"
DESCARGAS_URL="${DESCARGAS_URL:-$(brand downloads)}"
SIGNING_KEY="${SIGNING_KEY:-/root/.secrets/decatron-launcher-signing.key}"

[ $# -ge 2 ] || { sed -n '2,13p' "$0"; exit 2; }
VERSION="$1"; CHANNEL="$2"; shift 2
[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]] || { echo "versión inválida: $VERSION"; exit 2; }
case "$CHANNEL" in estable|pruebas) ;; *) echo "canal inválido: $CHANNEL"; exit 2;; esac

TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT
REUSE=0; MIN=""; NOTES_ES="Versión $VERSION"; NOTES_EN="Version $VERSION"; CI=""; SETUP=""; APP=""
while [ $# -gt 0 ]; do
  case "$1" in
    --ci) CI="$2"; shift 2;;
    --setup) SETUP="$2"; shift 2;;   # solo pruebas locales
    --app) APP="$2"; shift 2;;       # solo pruebas locales
    --reuse) REUSE=1; shift;;
    --min-version) MIN="$2"; shift 2;;
    --notes-es) NOTES_ES="$(printf '%b' "$2")"; shift 2;;
    --notes-en) NOTES_EN="$(printf '%b' "$2")"; shift 2;;
    *) echo "argumento desconocido: $1"; exit 2;;
  esac
done

if [ -n "$CI" ]; then
  REPO="$(git -C "$ROOT" remote get-url origin | sed -E 's#(git@github.com:|https://github.com/)##; s#\.git$##')"
  [ "$(gh run view "$CI" -R "$REPO" --json workflowName,conclusion -q '.workflowName + " " + .conclusion')" = "release success" ] \
    || { echo "la corrida $CI no es una «release» terminada bien"; exit 1; }
  sha="$(gh run view "$CI" -R "$REPO" --json headSha -q .headSha)"
  [ "$(gh api "repos/$REPO/contents/apps/launcher/src-tauri/tauri.conf.json?ref=$sha" -q .content | base64 -d | node -p 'JSON.parse(require("fs").readFileSync(0)).version')" = "$VERSION" ] \
    || { echo "la corrida $CI no es de la versión $VERSION"; exit 1; }
  gh run download "$CI" -R "$REPO" -n launcher-release-windows -D "$TMP/ci"
  SETUP="$TMP/ci/launcher-setup.exe"; APP="$TMP/ci/launcher-app.exe"
fi
[ -s "$SETUP" ] && [ -s "$APP" ] || { echo "faltan el instalador y la app (--ci)"; exit 2; }

# Nombres públicos fijos.
mkdir -p "$TMP/files"
NAMES=("$SLUG-setup-$VERSION-windows-x64.exe" "$SLUG-app-$VERSION-windows-x64.exe")
cp "$SETUP" "$TMP/files/${NAMES[0]}"; cp "$APP" "$TMP/files/${NAMES[1]}"
FILE_ARGS=(--setup "windows-x64=$TMP/files/${NAMES[0]}" --app "windows-x64=$TMP/files/${NAMES[1]}")

DEST="$DESCARGAS_DIR/archivos/$VERSION"
if [ -e "$DEST" ]; then
  # Los mismos archivos en otro canal (pasar de pruebas a estable): solo si son idénticos.
  [ "$REUSE" = 1 ] || { echo "la versión $VERSION ya está publicada (no se pisa: sube la versión, o usa --reuse para otro canal)"; exit 1; }
  for n in "${NAMES[@]}"; do cmp -s "$TMP/files/$n" "$DEST/$n" || { echo "$n no es idéntico al ya publicado"; exit 1; }; done
else
  [ "$REUSE" != 1 ] || { echo "--reuse pide una versión ya publicada, y $VERSION no lo está"; exit 1; }
fi

cargo build -q -p launcher-release --manifest-path "$ROOT/Cargo.toml"
TOOL="$ROOT/target/debug/launcher-release"
# Sin --min-version se mantiene la mínima que ya tenía el canal (la versión nueva no es obligatoria).
if [ -z "$MIN" ]; then
  MIN="$(node -p "require('$DESCARGAS_DIR/$CHANNEL/manifest.json').minVersion" 2>/dev/null || true)"
  [ -n "$MIN" ] || MIN="0.0.0"   # canal nuevo: nada obligatorio
fi
SUDO=sudo; [ -r "$SIGNING_KEY" ] && SUDO=""
$SUDO "$TOOL" sign --key "$SIGNING_KEY" --channel "$CHANNEL" --version "$VERSION" --min-version "$MIN" \
  --published-at "$(date -u +%Y-%m-%dT%H:%M:%SZ)" --notes-es "$NOTES_ES" --notes-en "$NOTES_EN" \
  --base-url "$DESCARGAS_URL/archivos" --out "$TMP/out" "${FILE_ARGS[@]}" >/dev/null
[ -z "$SUDO" ] || sudo chown -R "$(id -u):$(id -g)" "$TMP/out"
"$TOOL" verify --manifest "$TMP/out/manifest.json" --sig "$TMP/out/manifest.json.sig" --channel "$CHANNEL" "${FILE_ARGS[@]}"

mkdir -p "$DEST" "$DESCARGAS_DIR/$CHANNEL"
for n in "${NAMES[@]}"; do [ -e "$DEST/$n" ] || cp "$TMP/files/$n" "$DEST/$n"; done
chmod -R a+rX "$DESCARGAS_DIR"
for f in manifest.json.sig manifest.json; do
  cp "$TMP/out/$f" "$DESCARGAS_DIR/$CHANNEL/.$f.new"; chmod a+r "$DESCARGAS_DIR/$CHANNEL/.$f.new"
  mv "$DESCARGAS_DIR/$CHANNEL/.$f.new" "$DESCARGAS_DIR/$CHANNEL/$f"
done
echo "publicado $VERSION en $CHANNEL: $DESCARGAS_URL/$CHANNEL/manifest.json"

# De punta a punta por la dirección pública.
if [ "${SKIP_REMOTE_CHECK:-0}" != 1 ]; then
  C="$TMP/remote"; mkdir -p "$C"
  curl -fsS "$DESCARGAS_URL/$CHANNEL/manifest.json" -o "$C/manifest.json"
  curl -fsS "$DESCARGAS_URL/$CHANNEL/manifest.json.sig" -o "$C/manifest.json.sig"
  for n in "${NAMES[@]}"; do curl -fsS "$DESCARGAS_URL/archivos/$VERSION/$n" -o "$C/$n"; done
  "$TOOL" verify --manifest "$C/manifest.json" --sig "$C/manifest.json.sig" --channel "$CHANNEL" \
    --setup "windows-x64=$C/${NAMES[0]}" --app "windows-x64=$C/${NAMES[1]}"
  echo "comprobado por la dirección pública"
fi
