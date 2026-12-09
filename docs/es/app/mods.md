# Mods (Modrinth)

[English](../../app/mods.md)

Los modpacks completos (Explorar → Modpacks) se instalan como una instancia nueva: ver [importar](importar.md).

El launcher busca e instala mods de [Modrinth](https://modrinth.com). Un mod solo funciona con un **loader**
(ver [loaders](loaders.md)): una instancia Vanilla no puede usar mods, y la app lo dice.

## Instalar un mod
1. Abre **Explorar → Mods**. Arriba dice en qué instancia se instalan (la elegida); **Cambiar instancia** elige otra.
2. Busca por nombre y ordena por **Relevancia**, **Descargas**, **Actualizados** o **Nuevos**. Solo se muestran los
   mods que sirven para la versión de Minecraft y el loader de esa instancia. En una instancia Quilt también salen
   los de Fabric; en NeoForge para 1.20.1, también los de Forge.
3. **Ver ficha** muestra el resumen, las versiones que sirven para la instancia y el enlace **Ver en Modrinth**.
4. Pulsa **Instalar**. Antes de bajar nada, la app muestra qué se va a instalar:
   - la versión estable más nueva que sirve (una de prueba solo si no hay estable, y lleva aviso);
   - los mods que **necesita** para funcionar (dependencias obligatorias), marcados «Lo necesita». Las opcionales no se instalan;
   - un aviso si algo que necesita no tiene versión para esta instancia, o si su autor dice que no funciona con un mod que ya tienes.
5. Confirma. El avance se ve a la derecha, en **Descargas**.

## Los mods de una instancia
En **Instancias**, abre una y baja a **Mods**. Ahí está lo que hay en su carpeta `mods`:
- los de Modrinth muestran su nombre y versión; los archivos que pusiste tú salen como **Agregado a mano**;
- sin conexión, los archivos nuevos se muestran por su nombre hasta que se puedan reconocer;
- un mod que no es para el loader o la versión de Minecraft actual de la instancia (por ejemplo, tras cambiar el loader) se marca.

Acciones:
- **Apagar / Encender**: renombra `mod.jar` ↔ `mod.jar.disabled`, como los demás launchers. El mod se queda pero no se carga.
- **Buscar actualizaciones** y **Actualizar todo** (o **Actualizar** en uno): cambia el archivo por la versión nueva.
  Si el mod estaba apagado, sigue apagado. A una versión estable solo se le ofrecen actualizaciones estables.
- **Quitar**: el archivo va a la papelera del sistema.
- **Abrir carpeta de mods**.

## Seguridad
- Solo se aceptan archivos de `https://cdn.modrinth.com`, con un nombre simple que termina en `.jar`.
- Cada archivo se comprueba con la huella (SHA-1) que publica Modrinth. Si llega distinto, se rechaza.
- Lo que se instala se vuelve a leer de Modrinth al instalar: no se confía en direcciones que vengan de la pantalla.
- Los íconos se cargan desde `cdn.modrinth.com`.
- El launcher se presenta ante Modrinth con su nombre, versión y el correo de contacto del proyecto, como pide
  Modrinth. No se manda ningún dato tuyo.

## Dónde se guarda
- Mods: `instances/<instancia>/minecraft/mods/`.
- `instances/<instancia>/mods.json`: lo que se averiguó de cada archivo (qué mod es), para no volver a preguntar y
  listar sin conexión. Se puede borrar sin problema: se vuelve a armar.
