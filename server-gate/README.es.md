# Puerta del servidor

[English](README.md)

Un complemento para el servidor de Minecraft del streamer. Solo entran los jugadores aceptados en su serie de Decatron, y solo con «Jugar» en Decatron Launcher; a quien se expulsa o bloquea en el panel lo saca en segundos. Va solo en el servidor: los jugadores no instalan nada.

| Servidor | Minecraft | Java | Archivo |
|---|---|---|---|
| Paper, Purpur, Spigot | desde 1.20.1 | la del servidor | `decatron-gate-paper-<versión>.jar` |
| Fabric (sin Fabric API) | 26.4.1 · 1.21.1 · 1.20.1 | 25 · 21 · 17 | `decatron-gate-fabric-<minecraft>-<versión>.jar` |
| NeoForge | 26.4.1 · 1.21.1 | 25 · 21 | `decatron-gate-neoforge-<minecraft>-<versión>.jar` |
| Forge | 1.20.1 | 17 | `decatron-gate-forge-1.20.1-<versión>.jar` |

## Instalar

1. Haz una copia del mundo.
2. Pon el archivo en `plugins` (Paper, Purpur, Spigot) o en `mods` (los demás).
3. En el panel: Series > tu serie > Juego y servidor > Puerta del servidor. Crea la clave y pon el archivo descargado en `plugins/DecatronGate` o en `config`.
4. En `server.properties` pon `white-list=false`. En las versiones nuevas de Minecraft viene encendida y rechaza también a los aceptados.
5. Reinicia. El panel muestra «Conectada».

## Reglas

- Ante la duda, cerrada. Sin clave, o con una que ya no sirve, solo entran los administradores del servidor (ops).
- Al pulsar «Jugar», el launcher consigue un pase de 10 minutos, lo renueva mientras el juego está abierto y lo devuelve al cerrarlo. Sin pase no se entra; si vence, a quien ya juega no se le saca.
- Los mensajes que ve quien no puede entrar los escribe el streamer en el panel; los vacíos usan el texto de fábrica. Los avisos de configuración (sin clave, `online-mode=false`) no cambian.
- Si Decatron no responde, vale la última lista guardada (`decatron-gate-list.json`, junto a la clave).
- Necesita `online-mode=true`. Sin eso no entra nadie. Detrás de un proxy (Velocity, BungeeCord) sirve si este comprueba las cuentas y las manda; el puerto del servidor no debe quedar abierto a internet.
- El servidor llama a Decatron cada 10 segundos por HTTPS; no hay que abrir puertos. Manda la versión de Minecraft, el tipo de servidor, la versión del complemento y cuántos juegan.

## Compilar

Java 25 para correr Gradle; las otras versiones las baja solo.

```
./gradlew :core:test collect                 # archivos en build/jars
ONLY=paper,fabric-1.21.1 ./gradlew collect   # solo algunos
```

`core/` tiene la lógica, sin Minecraft y con pruebas. En `src/`: `paper`; `shared` es lo común a Fabric, NeoForge y Forge, `fabric`, `neoforge` y `forge` lo propio de cada uno, y `legacy` y `modern` lo que cambia entre versiones de Minecraft. Cada carpeta de `versions/` es un archivo publicado.
