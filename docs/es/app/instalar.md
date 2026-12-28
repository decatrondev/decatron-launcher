# Instalar y desinstalar

[English](../../app/installing.md)

## Windows
Descárgalo de la página `/descargar` de la web. Ábrelo, elige si quieres un acceso directo en el escritorio y pulsa **Instalar**. Se instala solo para tu
usuario y no pide permisos de administrador. Se puede ver en español o en inglés.

Como el instalador aún no lleva firma digital, Windows puede mostrar «Windows protegió su PC». Pulsa **Más información →
Ejecutar de todas formas**.

Si ya lo tenías, instalarlo encima no toca tus instancias, mundos ni cuentas.

## Desinstalar
Desde **Configuración → Aplicaciones → Aplicaciones instaladas**. Cierra antes el launcher y el juego.

| | Sin marcar la casilla | Con «Mover también mis instancias y mundos a la papelera» |
|---|---|---|
| Programa y accesos directos | Se quitan | Se quitan |
| Cuentas de Microsoft | Se cierran en este equipo | Se cierran en este equipo |
| Instancias y mundos | Se quedan | Van a la papelera |
| Archivos del juego (versiones, Java) | Se quedan | Se borran |
| Ajustes | Se quedan | Se borran |

La casilla empieza sin marcar. Si elegiste tu propia carpeta de datos, ahí solo se tocan las carpetas que crea el launcher
(`instances`, `versions`, `libraries`, `assets`, `runtime`, `loaders`, `imports`), y todas van a la papelera.

Si algo no se puede mover a la papelera, se avisa y no se quita el programa.

## Linux
El launcher viene como Flatpak y se instala, actualiza y desinstala con el sistema: desde tu tienda de apps
(GNOME Software, Discover) o con `flatpak`. Las instrucciones están en la página de descarga, `/descargar`. La versión de prueba se instala con:

```
flatpak install --user https://launcher.decatron.net/flatpak/net.decatron.launcher-beta.flatpakref
```

Para desinstalarlo: `flatpak uninstall net.decatron.launcher`. Tus instancias y mundos se quedan en
`~/.var/app/net.decatron.launcher/`; para borrarlos también, agrega `--delete-data`.

Lo que pide el Flatpak, y para qué:
- Red: descargar Minecraft, Java y mods, y entrar con Microsoft.
- Pantalla, sonido y tarjeta de video: el launcher y el juego.
- Carpeta personal: importar desde otros launchers y elegir otra carpeta de datos.
- Llavero del sistema: guardar la llave de tus cuentas.
- Discord: la presencia en tu perfil.

La papelera es la de tu equipo: lo que borras desde el launcher se puede recuperar ahí.

## Sin ventana
```
"<instalador>.exe" --silent [--no-desktop]
"<carpeta del programa>\uninstall.exe" --uninstall --silent [--remove-data]
```

## Para quien compila
```sh
npm run build:setup
LAUNCHER_PAYLOAD=/ruta/completa/de/la/app cargo build --release -p launcher-setup
packaging/flatpak/build.sh beta     # Flatpak en packaging/flatpak/repo
```
