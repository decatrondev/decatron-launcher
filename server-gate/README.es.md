# Puerta del servidor

[English](README.md)

Un mod de Fabric para el servidor de Minecraft del streamer. Solo entran los jugadores aceptados en su serie de Decatron, y solo con «Jugar» en Decatron Launcher; a quien se expulsa o bloquea en el panel lo saca en segundos. Va solo en el servidor: los jugadores no instalan nada, y no necesita Fabric API.

| Minecraft | Java | Archivo |
|---|---|---|
| 26.4.1 | 25 | `decatron-gate-fabric-26.4.1-<versión>.jar` |
| 1.21.1 | 21 | `decatron-gate-fabric-1.21.1-<versión>.jar` |
| 1.20.1 | 17 | `decatron-gate-fabric-1.20.1-<versión>.jar` |

## Instalar

1. Haz una copia del mundo. El servidor necesita [Fabric](https://fabricmc.net/use/server/).
2. Pon el archivo en `mods`.
3. En el panel: Series > tu serie > Juego y servidor > Puerta del servidor. Crea la clave y pon el archivo descargado en `config`.
4. En `server.properties` pon `white-list=false`. En las versiones nuevas de Minecraft viene encendida y rechaza también a los aceptados.
5. Reinicia. El panel muestra «Conectada».

## Reglas

- Ante la duda, cerrada. Sin clave, o con una que ya no sirve, solo entran los administradores del servidor (ops).
- Al pulsar «Jugar», el launcher consigue un pase de 10 minutos y lo renueva mientras el juego está abierto y lo devuelve al cerrarlo. Sin pase no se entra; si vence, a quien ya juega no se le saca.
- Si Decatron no responde, vale la última lista guardada (`config/decatron-gate-list.json`).
- Necesita `online-mode=true`. Sin eso no entra nadie.
- El servidor llama a Decatron cada 10 segundos por HTTPS; no hay que abrir puertos. Manda la versión de Minecraft, la del mod y cuántos juegan.

## Compilar

Java 25 para correr Gradle; las otras versiones las baja solo.

```
./gradlew :core:test collect      # archivos en build/jars
ONLY=1.21.1 ./gradlew collect     # una sola versión
```

`core/` tiene la lógica, sin Minecraft y con pruebas. `src/shared/` es el lado de Fabric; `src/legacy/` y `src/modern/`, lo que cambia entre versiones de Minecraft. Cada carpeta de `versions/` es una versión.
