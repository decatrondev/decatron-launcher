#!/usr/bin/env bash
# Arma el Flatpak en un repositorio local (packaging/flatpak/repo), sin publicarlo.
# Uso: packaging/flatpak/build.sh [rama]   (por defecto «beta»; «stable» solo para versiones terminadas)
# Para probarlo en este equipo: flatpak --user remote-add --no-gpg-verify launcher-local packaging/flatpak/repo
#                                flatpak --user install launcher-local net.decatron.launcher
set -euo pipefail
cd "$(dirname "$0")"
branch="${1:-beta}"
id=net.decatron.launcher
mapfile -t b < <(node -p 'const b=require("../../brand.json"); [b.name, b.slug, b.domain, b.repo, b.contact, b.org].join("\n")')
name=${b[0]} slug=${b[1]} domain=${b[2]} repo=${b[3]} contact=${b[4]} org=${b[5]}
version="$(node -p 'require("../../apps/launcher/src-tauri/tauri.conf.json").version')"
today="$(date -u +%F)"

mkdir -p gen
cat > "gen/$id.desktop" <<DESK
[Desktop Entry]
Type=Application
Name=$name
Comment=Minecraft launcher
Comment[es]=Launcher de Minecraft
Exec=$slug
Icon=$id
Terminal=false
Categories=Game;
Keywords=minecraft;mods;modpacks;
StartupWMClass=$slug
DESK
cat > "gen/$id.metainfo.xml" <<META
<?xml version="1.0" encoding="UTF-8"?>
<component type="desktop-application">
  <id>$id</id>
  <name>$name</name>
  <summary>Minecraft launcher with mods and modpacks</summary>
  <summary xml:lang="es">Launcher de Minecraft con mods y modpacks</summary>
  <metadata_license>CC0-1.0</metadata_license>
  <project_license>AGPL-3.0-only</project_license>
  <developer id="net.decatron"><name>$org</name></developer>
  <description>
    <p>Play Minecraft with your Microsoft account, your instances, mods and modpacks. Not an official Minecraft product.</p>
    <p xml:lang="es">Juega Minecraft con tu cuenta de Microsoft, tus instancias, mods y modpacks. No es un producto oficial de Minecraft.</p>
  </description>
  <launchable type="desktop-id">$id.desktop</launchable>
  <url type="homepage">https://$domain</url>
  <url type="vcs-browser">$repo</url>
  <update_contact>$contact</update_contact>
  <content_rating type="oars-1.1"/>
  <releases><release version="$version" date="$today"/></releases>
</component>
META
flatpak-builder --force-clean --default-branch="$branch" --repo=repo --disable-rofiles-fuse build "$id.yml"
echo "Listo: $id ($branch, $version) en packaging/flatpak/repo"
