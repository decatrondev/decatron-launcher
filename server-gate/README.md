# Server gate

[Español](README.es.md)

An add-on for the streamer's Minecraft server. Only players accepted in their Decatron series can join, and only through “Play” in Decatron Launcher; anyone kicked or blocked in the dashboard is out within seconds. It goes only on the server: players don't install anything.

| Server | Minecraft | Java | File |
|---|---|---|---|
| Paper, Purpur, Spigot | 1.20.1 and later | the server's own | `decatron-gate-paper-<version>.jar` |
| Fabric (no Fabric API) | 26.4.1 · 1.21.1 · 1.20.1 | 25 · 21 · 17 | `decatron-gate-fabric-<minecraft>-<version>.jar` |
| NeoForge | 26.4.1 · 1.21.1 | 25 · 21 | `decatron-gate-neoforge-<minecraft>-<version>.jar` |
| Forge | 1.20.1 | 17 | `decatron-gate-forge-1.20.1-<version>.jar` |

## Install

1. Back up the world.
2. Put the file in `plugins` (Paper, Purpur, Spigot) or in `mods` (the others).
3. In the dashboard: Series > your series > Game and server > Server gate. Create the key and put the downloaded file in `plugins/DecatronGate` or in `config`.
4. In `server.properties` set `white-list=false`. Newer Minecraft versions turn it on, and it also rejects accepted players.
5. Restart. The dashboard shows “Connected”.

## Rules

- When in doubt, closed. Without a key, or with one that no longer works, only server operators (ops) get in.
- When someone presses “Play”, the launcher gets a 10-minute pass, renews it while the game is open and gives it back when it closes. No pass, no entry; if it expires, someone already playing isn't kicked.
- The streamer writes the messages shown to people who can't join, in the dashboard; empty ones use the default text. Setup warnings (no key, `online-mode=false`) don't change.
- If Decatron doesn't respond, the last saved list applies (`decatron-gate-list.json`, next to the key).
- It needs `online-mode=true`. Without it nobody gets in. Behind a proxy (Velocity, BungeeCord) it works if the proxy verifies accounts and forwards them; the server's own port must not be open to the internet.
- The server calls Decatron every 10 seconds over HTTPS; no ports to open. It sends the Minecraft version, the kind of server, the add-on version and how many are playing.

## Build

Java 25 to run Gradle; it downloads the other versions by itself.

```
./gradlew :core:test collect                 # files in build/jars
ONLY=paper,fabric-1.21.1 ./gradlew collect   # only some
```

`core/` holds the logic, without Minecraft and with tests. In `src/`: `paper`; `shared` is common to Fabric, NeoForge and Forge, `fabric`, `neoforge` and `forge` are specific to each, and `legacy` and `modern` hold what changes between Minecraft versions. Each folder in `versions/` is one published file.
