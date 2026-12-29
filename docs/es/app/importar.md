# Importar

[English](../../app/import.md)

Con **Importar** traes al launcher un **modpack de Modrinth** (`.mrpack`) o una **instancia de MultiMC o Prism
Launcher** (su carpeta o un `.zip` exportado). Siempre se crea una instancia nueva: el archivo o la instancia
original no se tocan.

## Desde dónde
- **Instancias → Mis instancias → Importar**: eliges un archivo (`.mrpack` o `.zip`) o una carpeta de instancia
  (la que tiene `instance.cfg`).
- **Soltar sobre la ventana**: arrastra el archivo o la carpeta encima del launcher.
- **Explorar → Modpacks**: busca modpacks de Modrinth. La ficha muestra cada versión con su Minecraft y su loader;
  **Instalar** baja el `.mrpack` (la versión estable más nueva, o la que elijas en la ficha) y abre la misma ventana.

## Antes de importar
La ventana muestra:
- el nombre (lo puedes cambiar), la versión del pack, Minecraft y el loader;
- cuántos archivos se bajan y cuánto pesan, y cuántos se copian (ajustes del pack, o la carpeta del juego de la instancia);
- **Archivos opcionales**: los que el pack deja elegir. Salen desmarcados; se bajan solo los que marques;
- en MultiMC/Prism, la memoria y los argumentos de Java que se traen;
- avisos, si los hay (ver abajo).

Pulsa **Importar**. El avance se ve en la ventana y en **Descargas**. Al terminar, la instancia aparece en tu lista y
se instala Minecraft con su loader (con la misma ventana de Java que al crear una instancia). Si falla o cancelas,
no queda nada a medias.

## Avisos posibles
- **No se encontró el loader que pide**: el pack o la instancia apuntan a una versión del loader que su servidor no
  publica. No se puede importar así.
- **Archivos que no se bajarán**: solo se bajan archivos de los servidores que permite Modrinth y con su huella
  (ver Seguridad). Los demás se listan y se saltan; el resto del pack sí se instala.
- **Pide programas que el launcher no conoce**: el pack pide algo además de Minecraft y el loader. Se importa igual.
- **Cambios que no se pueden traer** (MultiMC/Prism): jar mods, LiteLoader u otras piezas propias de esos programas.
  Se importa sin ellas.
- **Ajustes que no se traen** (MultiMC/Prism): la ruta de Java de otro programa (aquí se usa el Java automático),
  una memoria inválida o argumentos con comillas sin cerrar.
- **Archivos que no se copian**: entradas del zip con rutas que saldrían de la carpeta de la instancia, o enlaces.

## Qué se trae
**Modpack de Modrinth (`.mrpack`)**: su versión de Minecraft y su loader (Fabric, Quilt, Forge o NeoForge), los
archivos obligatorios, los opcionales que marques, y su carpeta `overrides/` (y después `client-overrides/`, que pisa
a la anterior). Los archivos marcados solo para servidor y `server-overrides/` no se instalan.

**MultiMC o Prism**: la versión de Minecraft y el loader (de `mmc-pack.json`), el nombre, la memoria, los argumentos
de Java y el tamaño de ventana (de `instance.cfg`), y toda la carpeta del juego (`minecraft/` o `.minecraft/`):
mundos, mods, ajustes, paquetes de recursos y capturas. Las instancias muy viejas de MultiMC (sin `mmc-pack.json`)
no se pueden importar: ábrelas una vez en MultiMC o Prism para que las actualicen.

La instancia guarda de qué pack viene (se ve en su detalle, «Importada de»). Si es de Modrinth, se puede
[actualizar a su versión nueva](actualizar-modpacks.md).

## CurseForge
Los modpacks de CurseForge (zip con `manifest.json`) todavía no se pueden importar: ese zip solo trae los números de
cada mod, y para bajarlos hace falta el servicio de CurseForge, que necesita una llave que aún no tenemos. La app lo
explica si eliges uno.

## Seguridad
- Los archivos de un `.mrpack` solo se bajan por `https://` de `cdn.modrinth.com`, `github.com`,
  `raw.githubusercontent.com` y `gitlab.com` (los que permite Modrinth en su formato).
- Cada archivo debe traer sus huellas (SHA-1 y SHA-512, como pide el formato) y se comprueba con la SHA-1 al bajarlo.
  Si llega distinto, la importación falla y no queda nada.
- Ninguna ruta puede salir de la carpeta de la instancia: se rechazan `..`, rutas que empiezan en `/` o en una unidad
  (`C:`), `\`, y nombres que Windows no acepta. Los enlaces dentro de un zip no se copian.
- Lo que se importa se vuelve a leer del archivo al empezar: no se confía en lo que muestra la pantalla.
- La instancia se arma en una carpeta temporal (`instances/.importando-<nombre>`) y recibe su nombre recién al
  terminar. Si la app se cierra a la fuerza, esa carpeta se borra la próxima vez que se abre.
- Los `.mrpack` bajados desde Explorar se guardan en `imports/` dentro de la carpeta de datos y se borran después de
  importar (y al abrir la app).
