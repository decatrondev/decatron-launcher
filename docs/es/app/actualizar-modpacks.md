# Actualizar un modpack

[English](../../app/update-modpacks.md)

Si una instancia viene de un modpack de Modrinth, al abrir su detalle el launcher busca si hay una versión nueva y te
avisa. Nunca se actualiza sola.

## Qué instancias se pueden actualizar
- Las que instalaste desde **Explorar → Modpacks**.
- Las que importaste desde un `.mrpack` con el launcher 0.2.3 o más nuevo, si Modrinth reconoce el archivo.

Las importadas de un `.mrpack` antes de la 0.2.3 y las de MultiMC o Prism no: no se sabe a qué modpack de Modrinth
corresponden. Tampoco si Modrinth ya no tiene la versión instalada. En esos casos la instancia funciona igual.

## Cómo se hace
1. Abre la instancia en **Instancias → Mis instancias** y pulsa **Ver y actualizar**.
2. Elige la versión. Sale marcada la recomendada; las de prueba llevan su etiqueta. Solo aparecen las más nuevas que la
   tuya, y no las de un Minecraft anterior: los mundos no vuelven bien a una versión vieja.
3. Pulsa **Ver qué cambia**. Se comparan las dos versiones del modpack con tu instancia y ves el resumen. Hasta aquí no
   se cambió nada.
4. Pulsa **Actualizar**. Si cambia Minecraft o el loader, se instalan al terminar.

El juego de esa instancia tiene que estar cerrado.

## Qué se queda y qué cambia
| | Qué pasa |
|---|---|
| Mundos, lista de servidores y capturas de pantalla | No se tocan |
| Opciones del juego (`options.txt`) | No se cambian. Única excepción: si un paquete de recursos que tienes activo cambia de nombre de archivo, se corrige ese nombre para que siga activo |
| Mods que agregaste | Se quedan. Si el modpack nuevo trae el mismo, queda solo el del modpack. Se avisa de los que quizás no sirvan |
| Mods del modpack que quitaste | No vuelven |
| Mods que desactivaste | Siguen desactivados |
| Mods del modpack que actualizaste tú | Pasan a la versión que trae el modpack |
| Ajustes de mods | Cambian solo donde los cambió el autor del modpack |
| Ajustes que cambiaron los dos, tú y el autor | Queda el del modpack, y el tuyo se guarda aparte |

Lo que se guarda aparte está en la carpeta del juego de la instancia, en `launcher-backup/<versión anterior>/`.

## La copia completa
Antes de actualizar puedes marcar **Hacer antes una copia completa de la instancia**; dice cuánto ocupa. Sale marcada si
cambia la versión de Minecraft. La copia es otra instancia, con sus mundos: sirve para volver atrás y la puedes borrar
cuando quieras.

## Si algo falla
Primero se baja y se comprueba todo, y recién después se cambian los archivos. Si falla, cancelas o la app se cierra a la
fuerza, la instancia vuelve a quedar como estaba.

## Límites
- Un mod que no está en Modrinth y cambia de nombre de archivo no se puede reconocer como el mismo: en el resumen sale
  como uno que se va y otro que entra. Si lo tenías quitado o desactivado, revísalo después de actualizar.
- Los modpacks de CurseForge todavía no se pueden importar ni actualizar.
