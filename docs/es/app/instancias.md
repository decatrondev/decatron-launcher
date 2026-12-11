# Instancias

[English](../../app/instances.md)

Una **instancia** es una copia de Minecraft con su propia versión, sus ajustes y sus mundos. Puedes tener
varias (una por serie, por ejemplo) y no se mezclan. Las versiones del juego, sus bibliotecas y Java se bajan
una sola vez y las comparten todas las instancias ([versiones y Java](versiones.md)). Para usar mods, una instancia puede tener un loader ([loaders](loaders.md)).

## Crear una instancia
1. Abre **Instancias → Mis instancias** y pulsa **Nueva instancia**.
2. Escribe un nombre (hasta 48 caracteres; se puede cambiar después) y elige la versión. Se propone la última
   oficial; también puedes ver las previas y las antiguas, o buscar por número.
3. Pulsa **Crear** (o **Crear e instalar** si la versión todavía no está en tu equipo). La instancia aparece al
   momento y la versión se instala sola, con la misma pregunta de Java que en **Versiones**. El avance se ve en
   **Descargas**.

Sin conexión solo se pueden elegir versiones ya instaladas.

## Importar
También puedes traer un modpack de Modrinth o una instancia de MultiMC o Prism con **Importar** (o soltando el archivo
sobre la ventana): ver [importar](importar.md).

## Elegir con cuál jugar
**Elegir** marca la instancia con la que vas a jugar: se muestra en **Inicio** y en el panel de la derecha, y es
la que abre el botón **JUGAR** ([jugar](jugar.md)). La primera instancia que crees queda elegida sola.

## Renombrar, duplicar, abrir carpeta y borrar
Desde **Ajustes** de cada instancia (o pulsando su tarjeta):
- **Renombrar** cambia el nombre que ves. La carpeta en el disco no cambia.
- **Duplicar** copia la instancia entera, mundos incluidos, con otro nombre. Si algo falla a mitad, no queda una
  copia a medias.
- **Abrir carpeta** abre la carpeta del juego de la instancia: mundos (`saves`), ajustes del juego, capturas.
- **Borrar** manda la carpeta de la instancia a la **papelera** de tu equipo, después de preguntarte. Se puede
  recuperar desde ahí. La versión del juego y Java no se borran. Si el disco no tiene papelera, no se borra
  nada y la app lo explica: puedes abrir la carpeta y borrarla a mano.

Si una instancia usa una versión que no está instalada (por ejemplo, porque la quitaste en **Versiones**), la
instancia no se pierde: aparece el aviso «Falta instalar la versión» con un botón para instalarla. Al quitar una
versión, la app avisa cuántas instancias la usan.

## Ajustes de cada instancia
Solo cambian esa instancia y se guardan con **Guardar**:
- **Memoria**: **Automática** usa **Ajustes → Memoria por defecto**. Si esa también es automática, se usa la que
  sugiere Mojang para la versión (por ejemplo 4 GB en 26.3) o 2 GB si no sugiere nada. **A mano**: entre 0,5 y
  256 GB. Al elegirla a mano se conservan las demás opciones que sugiere Mojang (por ejemplo el recolector de
  memoria) y solo cambia la memoria máxima.
- **Java**: **El de Ajustes** (por defecto, el Java correcto para cada versión) o **Uno propio**, que se comprueba
  antes de guardar.
- **Argumentos extra de Java**: separados por espacios, con comillas si un valor lleva espacios. Van al final, así
  que si repiten una opción, gana la tuya.
- **Tamaño de la ventana**: el del juego o uno a mano (de 320 a 16384).

Se aplican la próxima vez que abras el juego ([jugar](jugar.md)).

## Dónde se guardan
Dentro de la carpeta de datos (**Ajustes → Carpeta de datos**):

```text
instances/
  mi-serie/
    instance.json   nombre, versión y ajustes propios
    game.log        registro de la última partida
    minecraft/      la carpeta del juego: mundos, ajustes del juego, capturas
```

El nombre de la carpeta sale del nombre de la instancia (sin tildes ni símbolos) y no cambia al renombrarla. Si
cambias la carpeta de datos, tus instancias se quedan en la anterior.
