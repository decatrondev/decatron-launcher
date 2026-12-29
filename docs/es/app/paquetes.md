# Paquetes de recursos y shaders

[English](../../app/packs.md)

- **Paquetes de recursos:** cambian texturas, modelos y sonidos. Funcionan en cualquier instancia, también Vanilla.
- **Shaders:** cambian la luz, las sombras y el agua. Necesitan un mod y suelen pedir una buena tarjeta gráfica.

Los dos vienen de [Modrinth](https://modrinth.com). Los mods tienen [su propia página](mods.md).

## Instalar
1. Abre **Explorar → Recursos** o **Explorar → Shaders** y elige la instancia arriba de la búsqueda.
2. Busca, mira la ficha y pulsa **Instalar**. Solo sale lo publicado para la versión de Minecraft de la instancia.
3. Antes de bajar nada se muestra la lista, con lo que necesite para funcionar.

Lo que instalas **queda activo**: al abrir el juego ya se ve. Un paquete de recursos nuevo queda encima de los demás. Un
shader nuevo reemplaza al que estaba activo, que sigue guardado.

## El mod de los shaders
| Loader de la instancia | Mod |
|---|---|
| Fabric, Quilt y NeoForge | Iris |
| Forge, y NeoForge para 1.20.1 | Oculus |

Si falta, la ventana de instalar lo ofrece junto con lo que necesita (por ejemplo, Sodium): puedes desmarcarlo. Si no hay
versión para tu instancia (Oculus no la tiene para Forge después de la 1.20.1, al 29-12-2026), la app lo dice. Se muestran
los shaders publicados para Iris; los que son solo para OptiFine, no.

## Los de una instancia
En **Instancias**, abre una y elige **Recursos** o **Shaders**:
- **Activar / Desactivar:** cambia los ajustes del juego; el archivo no se toca.
- **Subir / Bajar** (recursos): si dos paquetes cambian lo mismo, gana el de más arriba.
- **Buscar actualizaciones**, **Actualizar** y **Actualizar todo:** el nuevo queda activo, y en su lugar, si el viejo lo estaba.
- **Quitar:** va a la papelera del sistema.
- Los `.zip` y carpetas que copies a mano también aparecen, como **Agregado a mano**.

Todo esto se hace con el juego cerrado: al salir, Minecraft vuelve a escribir sus ajustes.

## Qué cambia en los archivos del juego
- Recursos: la línea `resourcePacks` de `options.txt` y, si el paquete es de otro formato, `incompatibleResourcePacks`
  (si no, Minecraft lo desactivaría al abrir). El resto del archivo queda igual.
- Shaders: `shaderPack` y `enableShaders` en `config/iris.properties` (Iris) o `config/oculus.properties` (Oculus).
- En Minecraft anterior a 1.7 el launcher solo los instala: se eligen desde el juego.

## Dónde se guarda
- `instances/<instancia>/minecraft/resourcepacks/` y `instances/<instancia>/minecraft/shaderpacks/`.
- `instances/<instancia>/resourcepacks.json` y `shaderpacks.json`: lo que se averiguó de cada archivo. Se pueden borrar: se
  vuelven a armar.

Cada archivo viene de `https://cdn.modrinth.com`, termina en `.zip` y se comprueba con su huella (SHA-1).
