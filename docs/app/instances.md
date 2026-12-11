# Instances

[Español](../es/app/instancias.md)

An **instance** is a copy of Minecraft with its own version, settings and worlds. You can have several (one per
series, for example) and they don't mix. Game versions, their libraries and Java are downloaded once and shared
by every instance ([versions and Java](versions.md)). To use mods, an instance can have a loader ([loaders](loaders.md)).

## Create an instance
1. Open **Instances → My instances** and press **New instance**.
2. Type a name (up to 48 characters; it can be changed later) and choose the version. The latest release is
   suggested; you can also see previews and old versions, or search by number.
3. Press **Create** (or **Create and install** if the version is not on your computer yet). The instance appears
   right away and the version installs on its own, with the same Java question as in **Versions**. Progress shows
   in **Downloads**.

Offline you can only choose versions that are already installed.

## Import
You can also bring in a Modrinth modpack or a MultiMC or Prism instance with **Import** (or by dropping the file onto
the window): see [import](import.md).

## Choose which one to play
**Select** marks the instance you are going to play: it shows on **Home** and in the right panel, and it is the one
the **PLAY** button opens ([playing](playing.md)). The first instance you create is selected automatically.

## Rename, duplicate, open folder and delete
From each instance's **Settings** (or by pressing its card):
- **Rename** changes the name you see. The folder on disk doesn't change.
- **Duplicate** copies the whole instance, worlds included, with another name. If something fails halfway, no
  half-made copy is left behind.
- **Open folder** opens the instance's game folder: worlds (`saves`), game settings, screenshots.
- **Delete** moves the instance folder to your computer's **trash**, after asking you. It can be restored from
  there. The game version and Java are not deleted. If the drive has no trash, nothing is deleted and the app
  explains it: you can open the folder and delete it by hand.

If an instance uses a version that is not installed (for example, because you removed it in **Versions**), the
instance is not lost: it shows «Version not installed» with a button to install it. When removing a version, the
app tells you how many instances use it.

## Per-instance settings
They only change that instance and are stored with **Save**:
- **Memory**: **Automatic** uses **Settings → Default memory**. If that is automatic too, the amount Mojang
  suggests for the version is used (for example 4 GB in 26.3), or 2 GB if it suggests nothing. **Manual**: between
  0.5 and 256 GB. With a manual amount the other options Mojang suggests (for example the garbage collector) are
  kept and only the maximum memory changes.
- **Java**: **From Settings** (by default, the right Java for each version) or **A specific one**, which is checked
  before saving.
- **Extra Java arguments**: separated by spaces, with quotes if a value has spaces. They go last, so if they repeat
  an option, yours wins.
- **Window size**: the game default or a manual one (from 320 to 16384).

They apply the next time you launch the game ([playing](playing.md)).

## Where they are stored
Inside the data folder (**Settings → Data folder**):

```text
instances/
  my-series/
    instance.json   name, version and own settings
    game.log        log of the last time you played
    minecraft/      the game folder: worlds, game settings, screenshots
```

The folder name comes from the instance name (without accents or symbols) and doesn't change when you rename it.
If you change the data folder, your instances stay in the previous one.
