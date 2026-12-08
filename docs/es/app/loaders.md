# Loaders

[English](../../app/loaders.md)

Un **loader** es lo que permite que Minecraft use mods. El launcher instala cuatro: **Fabric**, **Quilt**,
**Forge** y **NeoForge**. Los mods se instalan desde **Explorar** ([mods](mods.md)). Los mods hechos para un loader no funcionan en otro: elige el que pida el mod o el
modpack. **Vanilla** es Minecraft sin loader.

| Loader | Desde Minecraft | Cómo se instala |
|--------|-----------------|-----------------|
| Fabric | las versiones que publica Fabric | su archivo de perfil, desde los servidores de Fabric |
| Quilt | las versiones que publica Quilt | su archivo de perfil, desde los servidores de Quilt |
| Forge | 1.7.10 | el instalador oficial de Forge, sin abrir su ventana |
| NeoForge | 1.20.1 | el instalador oficial de NeoForge, sin abrir su ventana |

## Crear una instancia con loader
1. En **Instancias → Mis instancias**, pulsa **Nueva instancia**.
2. Elige la versión de Minecraft y, en **Loader**, el loader.
3. Aparecen las versiones de ese loader para ese Minecraft, con la **recomendada** marcada. Las **de prueba**
   llevan aviso: pueden tener errores.
4. Pulsa **Crear e instalar** (o **Crear** si ya está todo). Minecraft y el loader se instalan en una sola
   descarga, que se ve a la derecha, en **Descargas**.

Si un loader no tiene versión para el Minecraft elegido, la app lo dice: no es un error, elige otra versión u
otro loader.

## Cambiar o quitar el loader
En **Ajustes** de la instancia, pulsa **Cambiar loader**. Elige otro loader u otra versión, o **Vanilla** para
quitarlo. Si cambia el tipo de loader, la app avisa que los mods no pasan de uno a otro. Los mundos y ajustes
se quedan. Si el loader nuevo no está instalado, se instala justo después de guardar.

## Forge y NeoForge
Después de bajar, Forge y NeoForge preparan el juego con su instalador oficial (sus «procesadores»). La primera
vez tarda unos minutos y necesita **Java**:
- En modo automático se usa el Java que pide la versión de Minecraft. Si falta, la app ofrece instalarlo junto
  con el loader (aquí no hay «solo el juego», porque el loader no puede terminar sin él).
- En modo manual se usa el Java elegido en **Ajustes → Java**.

Forge se mantiene con los anuncios de su página de descargas, y su instalador pide apoyar el proyecto cuando la
descarga se automatiza. Al elegir Forge, la app muestra un botón **Apoyar a Forge** que abre su página en Patreon.

Cada instalación deja un registro en `loaders/logs/` dentro de la carpeta de datos. Una reparación se salta los
pasos cuyos archivos ya están bien.

## Loaders instalados
Están arriba de **Instancias → Versiones**, con las instancias que los usan:
- **Reparar** vuelve a revisar cada archivo y repite los pasos que hagan falta.
- **Quitar** borra ese loader de esa versión. Minecraft, las bibliotecas y las instancias se quedan; una
  instancia que lo usaba muestra «Falta instalar el loader» con un botón **Instalar**.

## Seguridad
- Cada loader se baja de sus propios servidores (Fabric, Quilt, Forge y NeoForge); Minecraft y Java, de los de Mojang.
- Cada archivo se comprueba con su huella (SHA-1). Cuando el archivo del loader no la trae, se usa la huella que
  publica su servidor junto al archivo. Los instaladores de Forge y NeoForge se comprueban igual, y también
  cada archivo que dejan sus pasos.

## Sin conexión
Sin internet se muestra la última lista guardada de versiones del loader, con un aviso. Para instalar hace falta conexión.

## La carpeta de la instancia
La carpeta del juego de una instancia está vacía hasta que juegas por primera vez: ahí el juego guarda mundos,
ajustes y capturas. La app lo dice junto a la carpeta.
