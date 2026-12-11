#!/usr/bin/env bash
# Prueba de uso del instalador y el desinstalador con sus ventanas de verdad (Linux, pantalla virtual).
# La «app» es un script que deja una marca al abrirse; usa una carpeta personal descartable.
# Antes: npm run build:setup. Correr: E2E_IN_XVFB=1 xvfb-run -a -s "-screen 0 1000x700x24" scripts/e2e-setup.sh
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
[ "${E2E_IN_XVFB:-}" = 1 ] || { echo "se corre con xvfb-run"; exit 2; }
work="$(mktemp -d)"; pid=""
cleanup() { [ -z "$pid" ] || kill "$pid" 2>/dev/null || true; fusermount -u "$work/run/doc" 2>/dev/null || true; rm -rf "$work"; }
trap cleanup EXIT
printf '#!/bin/sh\necho ok > "$HOME/abierta"\n' > "$work/app"
LAUNCHER_PAYLOAD="$work/app" cargo build -q -p launcher-setup
slug="$(node -p 'require("./brand.json").slug')"; name="$(node -p 'require("./brand.json").name')"
home="$work/home"; mkdir -p "$home/Desktop" "$work/run"; chmod 700 "$work/run"
inst="$home/.local/opt/$slug"; data="$home/.local/share/net.decatron.launcher"; cfg="$home/.config/net.decatron.launcher"
fail=0
check() { if eval "$2"; then echo "  ✓ $1"; else echo "  ✗ $1"; fail=1; fi; }
until_ok() { for _ in $(seq 1 60); do eval "$1" && return 0; sleep 0.25; done; return 1; }
shot() { [ -z "${E2E_SHOTS:-}" ] || import -window root "$E2E_SHOTS/setup-$1.png" || true; }
start() {
  env -u XDG_DATA_HOME -u XDG_CONFIG_HOME -u DBUS_SESSION_BUS_ADDRESS HOME="$home" TMPDIR="$work" XDG_RUNTIME_DIR="$work/run" \
    LAUNCHER_SETUP_LANG=es WEBKIT_DISABLE_DMABUF_RENDERER=1 WEBKIT_DISABLE_COMPOSITING_MODE=1 "$@" >"$work/out" 2>&1 & pid=$!
  win=""; for _ in $(seq 1 60); do win="$(xdotool search --onlyvisible --name "^$name\$" 2>/dev/null | head -1 || true)"; [ -n "$win" ] && break; sleep 0.25; done
  [ -n "$win" ] || { echo "  ✗ no se abrió la ventana"; cat "$work/out"; exit 1; }
  sleep 1.5; eval "$(xdotool getwindowgeometry --shell "$win")"
}
click() { xdotool mousemove $((X + $1)) $((Y + $2)) click 1; sleep 0.4; }
ended() { until_ok '! kill -0 $pid 2>/dev/null'; }
receipt() { [ -f "$inst/install.json" ]; }

echo "── instalar"
start target/debug/launcher-setup; shot bienvenida
click 560 345                       # Instalar
check "instala el programa" "until_ok receipt && cmp -s '$inst/$slug' '$work/app'"
sleep 1; shot listo
check "accesos en el menú y el escritorio" "[ -f '$home/.local/share/applications/net.decatron.launcher.desktop' ] && [ -f '$home/Desktop/net.decatron.launcher.desktop' ]"
click 540 345                       # Abrir
check "abre el launcher y se cierra" "until_ok '[ -f \"$home/abierta\" ]' && ended"
check "no deja su carpeta temporal" "! ls -d '$work/$slug'-setup-* 2>/dev/null"

use() { mkdir -p "$data/instances/serie/minecraft/saves/mundo" "$data/versions/1" "$cfg"; echo x > "$data/instances/serie/minecraft/saves/mundo/level.dat"; echo x > "$cfg/accounts.json"; }
echo "── desinstalar dejando los mundos"
use; start "$inst/uninstall" --uninstall; shot desinstalar
click 552 345                       # Desinstalar
check "quita el programa y los accesos" "until_ok '[ ! -e \"$inst\" ]' && [ ! -e '$home/Desktop/net.decatron.launcher.desktop' ]"
sleep 1; shot desinstalado
check "quita las sesiones" "[ ! -e '$cfg/accounts.json' ]"
check "los mundos quedan" "[ -f '$data/instances/serie/minecraft/saves/mundo/level.dat' ]"
click 572 345; check "se cierra" ended   # Cerrar

echo "── desinstalar con todo"
HOME="$home" target/debug/launcher-setup --silent --no-desktop; check "instala sin ventana y sin acceso" "receipt && [ ! -e '$home/Desktop/net.decatron.launcher.desktop' ]"
use; start "$inst/uninstall" --uninstall
click 58 180; shot casilla          # la casilla
click 552 345
check "quita el programa" "until_ok '[ ! -e \"$inst\" ]'"
check "los mundos están en la papelera" "[ -f '$home/.local/share/Trash/files/instances/serie/minecraft/saves/mundo/level.dat' ]"
check "no queda la carpeta de datos" "[ ! -e '$data/instances' ] && [ ! -e '$data/versions' ]"
sleep 1; click 572 345; check "se cierra" ended
exit $fail
