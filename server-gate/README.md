# Server gate

[Español](README.es.md)

A Fabric mod for the streamer's Minecraft server. Only the players accepted in their Decatron series can join, and only with “Play” in Decatron Launcher; whoever is kicked out or blocked in the dashboard leaves within seconds. It goes only on the server: players don't install anything, and it doesn't need Fabric API.

| Minecraft | Java | File |
|---|---|---|
| 26.4.1 | 25 | `decatron-gate-fabric-26.4.1-<version>.jar` |
| 1.21.1 | 21 | `decatron-gate-fabric-1.21.1-<version>.jar` |
| 1.20.1 | 17 | `decatron-gate-fabric-1.20.1-<version>.jar` |

## Install

1. Back up the world. The server needs [Fabric](https://fabricmc.net/use/server/).
2. Put the file in `mods`.
3. In the dashboard: Series > your series > Game and server > Server gate. Create the key and put the downloaded file in `config`.
4. In `server.properties` set `white-list=false`. In newer Minecraft versions it comes turned on and also rejects accepted players.
5. Restart. The dashboard shows “Connected”.

## Rules

- When in doubt, closed. Without a key, or with one that no longer works, only server operators (ops) get in.
- Pressing “Play” gets the launcher a 10-minute pass, renewed while the game is open and returned when it closes. Without a pass nobody joins; if it expires, those already playing aren't removed.
- If Decatron doesn't respond, the last saved list applies (`config/decatron-gate-list.json`).
- It needs `online-mode=true`. Without it, nobody gets in.
- The server calls Decatron every 10 seconds over HTTPS; no ports to open. It sends the Minecraft version, the mod version and how many are playing.

## Build

Java 25 to run Gradle; it downloads the other versions by itself.

```
./gradlew :core:test collect      # jars in build/jars
ONLY=1.21.1 ./gradlew collect     # a single version
```

`core/` holds the logic, without Minecraft and with tests. `src/shared/` is the Fabric side; `src/legacy/` and `src/modern/` are what changes between Minecraft versions. Each folder in `versions/` is one version.
