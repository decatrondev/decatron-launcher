#!/usr/bin/env bash
# Prueba de uso del actualizador con la app real (Linux, pantalla virtual), contra un servidor de
# descargas falso y con una llave de PRUEBA (la de verdad no se toca). Escenarios:
#   now       aviso de versión nueva, «Actualizar ahora», la nueva avisa que abrió y queda puesta
#   rollback  la versión nueva no abre: vuelve la anterior y la nueva queda en pausa
#   tampered  descarga alterada: se rechaza y el programa no se toca
# La «versión nueva» es un script que deja una marca. Antes: npm run tauri -w @launcher/app -- build --debug --no-bundle
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
[ -z "${DISPLAY:-}" ] || [ "${E2E_IN_XVFB:-}" = 1 ] || { echo "se corre con xvfb-run"; exit 2; }
cargo build -q -p launcher-release
tool=target/debug/launcher-release
work="$(mktemp -d)"; pids=()
cleanup() { for m in "$work"/*/home/run/doc; do fusermount -u "$m" 2>/dev/null || true; done; for p in "${pids[@]}"; do kill "$p" 2>/dev/null || true; done; rm -rf "$work"; }
trap cleanup EXIT
openssl genpkey -algorithm ed25519 -out "$work/key.pem" 2>/dev/null
export LAUNCHER_RELEASE_PUBKEY_B64="$(openssl pkey -in "$work/key.pem" -pubout -outform DER | tail -c 32 | base64)"
printf '#!/bin/sh\necho "$@" > "$HOME/marca"\nd="$(dirname "$(readlink -f "$0")")"; mkdir -p "$d/.update"; printf 9.9.9 > "$d/.update/trial-ok"\nsleep 2\n' > "$work/good"
printf '#!/bin/sh\necho "$@" > "$HOME/marca"\nexit 1\n' > "$work/broken"
head -c 5000 /dev/urandom > "$work/setup"
chmod +x "$work/good" "$work/broken"
fail=0
check() { if eval "$2"; then echo "  ✓ $1"; else echo "  ✗ $1"; fail=1; fi; }
until_ok() { for _ in $(seq 1 120); do eval "$1" && return 0; sleep 0.25; done; return 1; }

for sc in now rollback tampered; do
  echo "── $sc"
  srv="$work/$sc/srv"; home="$work/$sc/home"; dir="$home/programa"
  mkdir -p "$srv/descargas/pruebas" "$srv/descargas/archivos/9.9.9" "$dir" "$home/run"; chmod 700 "$home/run"
  new="$work/good"; [ "$sc" = rollback ] && new="$work/broken"
  cp "$new" "$srv/descargas/archivos/9.9.9/app"; cp "$work/setup" "$srv/descargas/archivos/9.9.9/setup"
  port="$(python3 -c 'import socket;s=socket.socket();s.bind(("127.0.0.1",0));print(s.getsockname()[1])')"
  a="$srv/descargas/archivos/9.9.9"
  "$tool" sign --key "$work/key.pem" --channel pruebas --version 9.9.9 --min-version 0.0.1 --published-at 2026-12-11T00:00:00Z \
    --notes-es $'Más rápido\nArreglos' --notes-en $'Faster\nFixes' --base-url "http://127.0.0.1:$port/descargas/archivos" \
    --out "$srv/descargas/pruebas" --setup "linux-x64=$a/setup" --app "linux-x64=$a/app" >/dev/null
  [ "$sc" = tampered ] && printf X | dd of="$a/app" bs=1 seek=12 conv=notrunc 2>/dev/null
  python3 -m http.server "$port" --bind 127.0.0.1 -d "$srv" >/dev/null 2>&1 & pids+=($!)
  cp target/debug/launcher-app "$dir/launcher"
  orig="$(sha256sum < "$dir/launcher")"
  printf '{"version":"0.1.0","identifier":"prueba","exe":"%s"}' "$dir/launcher" > "$dir/install.json"
  log="$home/.local/share/net.decatron.launcher/logs/updates.log"
  (cd "$dir" && exec env -u XDG_DATA_HOME -u XDG_CONFIG_HOME -u DBUS_SESSION_BUS_ADDRESS HOME="$home" XDG_RUNTIME_DIR="$home/run" \
    LAUNCHER_UPDATE_URL="http://127.0.0.1:$port/descargas" LAUNCHER_UPDATE_FIRST_MS=500 LAUNCHER_UPDATE_TRIAL_MS=8000 \
    WEBKIT_DISABLE_DMABUF_RENDERER=1 ./launcher >"$home/out" 2>&1) & pids+=($!)
  if [ "$sc" = tampered ]; then
    check "se rechaza la descarga" "until_ok 'grep -q \"descarga fallida\" \"$log\" 2>/dev/null'"
    check "el programa no se toca" '[ "$(sha256sum < "$dir/launcher")" = "$orig" ]'
  else
    check "se descarga y verifica" "until_ok 'grep -q \"descargada y verificada\" \"$log\" 2>/dev/null'"
    sleep 4
    [ -z "${E2E_SHOTS:-}" ] || import -window root "$E2E_SHOTS/e2e-$sc.png" || true
    # El aviso se abre con «Después» elegido; «Actualizar ahora» es el siguiente.
    xdotool search --onlyvisible --pid "${pids[-1]}" windowfocus >/dev/null 2>&1 || true
    xdotool key Tab; sleep 0.3; xdotool key Return
    check "la versión nueva se abre a prueba" "until_ok 'grep -q update-trial \"$home/marca\" 2>/dev/null'"
    if [ "$sc" = now ]; then
      check "queda puesta" "until_ok 'grep -q \"arrancó bien\" \"$log\"' && cmp -s \"$dir/launcher\" \"$work/good\""
      check "el recibo dice 9.9.9" "grep -q 9.9.9 \"$dir/install.json\""
    else
      check "vuelve la anterior" "until_ok 'grep -q \"vuelta atrás hecha\" \"$log\"' && [ \"\$(sha256sum < \"$dir/launcher\")\" = \"$orig\" ]"
      check "la nueva queda en pausa" "grep -q 9.9.9 \"$dir/.update-skip.json\""
      check "el recibo dice 0.1.0" "grep -q 0.1.0 \"$dir/install.json\""
      # La anterior se abre sola y no reintenta la que falló.
      sleep 8
      [ -z "${E2E_SHOTS:-}" ] || import -window root "$E2E_SHOTS/e2e-$sc-vuelta.png" || true
      check "no reintenta la fallida" "[ \"\$(grep -c 'descargada y verificada' \"$log\")\" = 1 ]"
    fi
  fi
  # Solo procesos de esta prueba: los que corren desde su carpeta.
  for p in /proc/[0-9]*; do case "$(readlink "$p/exe" 2>/dev/null)" in "$work"/*) kill "${p#/proc/}" 2>/dev/null || true;; esac; done
done
exit $fail
