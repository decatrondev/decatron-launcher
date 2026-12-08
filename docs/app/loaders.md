# Loaders

[Español](../es/app/loaders.md)

A **loader** is what lets Minecraft use mods. The launcher installs four: **Fabric**, **Quilt**, **Forge** and
**NeoForge**. Mods are installed from **Explore** ([mods](mods.md)). Mods made for one loader don't work on another: pick the one the mod or modpack asks for.
**Vanilla** means Minecraft without a loader.

| Loader | From Minecraft | How it's installed |
|--------|----------------|--------------------|
| Fabric | the versions Fabric publishes | its profile file, from Fabric's servers |
| Quilt | the versions Quilt publishes | its profile file, from Quilt's servers |
| Forge | 1.7.10 | Forge's official installer, run without opening its window |
| NeoForge | 1.20.1 | NeoForge's official installer, run without opening its window |

## Creating an instance with a loader
1. In **Instances → My instances**, press **New instance**.
2. Pick the Minecraft version and, under **Loader**, the loader.
3. The loader's versions for that Minecraft appear, with the **recommended** one selected. **Test builds** are
   marked: they may have bugs.
4. Press **Create and install** (or **Create** if everything is already there). Minecraft and the loader install
   in a single download, shown on the right under **Downloads**.

If a loader has no version for the Minecraft you picked, the app says so: it's not an error, pick another
version or another loader.

## Changing or removing the loader
In the instance's **Settings**, press **Change loader**. Pick another loader or version, or **Vanilla** to remove
it. When the loader type changes, the app warns that mods don't carry over between loaders. Worlds and settings
stay. If the new loader isn't installed yet, it installs right after saving.

## Forge and NeoForge
After downloading, Forge and NeoForge prepare the game with their official installer (its «processors»). That
takes a few minutes the first time and needs **Java**:
- In automatic mode, the Java the Minecraft version asks for is used. If it's missing, the app offers to
  install it together with the loader (there's no «game only» option here, because the loader can't finish without it).
- In manual mode, the Java chosen in **Settings → Java** is used.

Forge is funded by the ads on its download page, and its installer asks to support the project when the download is
automated. When you pick Forge, the app shows a **Support Forge** button that opens its page on Patreon.

Each run leaves a log in `loaders/logs/` inside the data folder. A repair skips the steps whose files are already correct.

## Installed loaders
They appear at the top of **Instances → Versions**, with the instances that use them:
- **Repair** checks every file again and repeats the steps that are needed.
- **Remove** deletes that loader for that version. Minecraft, the libraries and the instances stay; an instance
  that used it shows «Loader not installed» with an **Install** button.

## Safety
- Every loader is downloaded from its own servers (Fabric, Quilt, Forge and NeoForge); Minecraft and Java from Mojang's.
- Every file is checked against its fingerprint (SHA-1). Where the loader's file doesn't include it, the
  fingerprint published next to the file on its server is used. Forge and NeoForge installers are checked the
  same way, and so is every file their steps produce.

## Offline
Without internet, the last saved list of loader versions is shown, with a notice. Installing needs a connection.

## The instance folder
An instance's game folder stays empty until you play for the first time: that's where the game saves worlds,
settings and screenshots. The app says so next to the folder.
