# Resource packs and shaders

[Español](../es/app/paquetes.md)

- **Resource packs:** change textures, models and sounds. They work in any instance, Vanilla too.
- **Shaders:** change light, shadows and water. They need a mod and usually a good graphics card.

Both come from [Modrinth](https://modrinth.com). Mods have [their own page](mods.md).

## Install
1. Open **Explore → Resources** or **Explore → Shaders** and pick the instance above the search.
2. Search, check the details and press **Install**. Only what is published for the instance's Minecraft version is shown.
3. The list is shown before downloading anything, with whatever it needs to work.

What you install **is turned on**: you will see it when you open the game. A new resource pack goes above the others. A new
shader replaces the active one, which stays saved.

## The shader mod
| Instance loader | Mod |
|---|---|
| Fabric, Quilt and NeoForge | Iris |
| Forge, and NeoForge for 1.20.1 | Oculus |

If it is missing, the install window offers it together with what it needs (Sodium, for example): you can uncheck it. If
there is no version for your instance (Oculus has none for Forge after 1.20.1, as of 2026-12-29), the app says so. Shaders
published for Iris are shown; OptiFine-only ones are not.

## The ones in an instance
In **Instances**, open one and pick **Resources** or **Shaders**:
- **Turn on / Turn off:** changes the game settings; the file is not touched.
- **Move up / Move down** (resources): if two packs change the same thing, the higher one wins.
- **Check for updates**, **Update** and **Update all:** the new one is on, and in the same place, if the old one was.
- **Remove:** goes to the system trash.
- `.zip` files and folders you copy by hand show up too, as **Added by hand**.

Do all this with the game closed: Minecraft rewrites its settings when it exits.

## What changes in the game's files
- Resources: the `resourcePacks` line in `options.txt` and, if the pack has another format, `incompatibleResourcePacks`
  (otherwise Minecraft would turn it off on start). The rest of the file stays the same.
- Shaders: `shaderPack` and `enableShaders` in `config/iris.properties` (Iris) or `config/oculus.properties` (Oculus).
- On Minecraft before 1.7 the launcher only installs them: pick them from the game.

## Where it is stored
- `instances/<instance>/minecraft/resourcepacks/` and `instances/<instance>/minecraft/shaderpacks/`.
- `instances/<instance>/resourcepacks.json` and `shaderpacks.json`: what was found out about each file. You can delete them:
  they are rebuilt.

Every file comes from `https://cdn.modrinth.com`, ends in `.zip` and is checked against its hash (SHA-1).
