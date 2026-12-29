# Import

[Español](../es/app/importar.md)

**Import** brings a **Modrinth modpack** (`.mrpack`) or a **MultiMC or Prism Launcher instance** (its folder or an
exported `.zip`) into the launcher. A new instance is always created: the original file or instance is not touched.

## Where from
- **Instances → My instances → Import**: choose a file (`.mrpack` or `.zip`) or an instance folder (the one with
  `instance.cfg`).
- **Drop onto the window**: drag the file or folder onto the launcher.
- **Explore → Modpacks**: search Modrinth modpacks. The page lists each version with its Minecraft and loader;
  **Install** downloads the `.mrpack` (the newest stable version, or the one you pick on the page) and opens the same window.

## Before importing
The window shows:
- the name (you can change it), the pack version, Minecraft and the loader;
- how many files are downloaded and their size, and how many are copied (pack settings, or the instance's game folder);
- **Optional files**: the ones the pack lets you choose. They start unticked; only the ones you tick are downloaded;
- for MultiMC/Prism, the memory and Java arguments that are brought over;
- warnings, if any (see below).

Press **Import**. Progress shows in the window and in **Downloads**. When it finishes, the instance appears in your
list and Minecraft with its loader is installed (with the same Java window as when creating an instance). If it fails
or you cancel, nothing is left half done.

## Possible warnings
- **The loader it asks for was not found**: the pack or instance points to a loader version its server does not
  publish. It cannot be imported like that.
- **Files that will not be downloaded**: only files from the servers Modrinth allows, with their checksum, are
  downloaded (see Security). The others are listed and skipped; the rest of the pack is installed.
- **It asks for programs the launcher does not know**: the pack asks for something besides Minecraft and the loader.
  It is imported anyway.
- **Changes that cannot be brought over** (MultiMC/Prism): jar mods, LiteLoader or other pieces specific to those
  programs. It is imported without them.
- **Settings that are not brought over** (MultiMC/Prism): another program's Java path (the automatic Java is used
  here), an invalid memory value or arguments with unclosed quotes.
- **Files that are not copied**: zip entries whose paths would leave the instance folder, or links.

## What is brought over
**Modrinth modpack (`.mrpack`)**: its Minecraft version and loader (Fabric, Quilt, Forge or NeoForge), the required
files, the optional ones you tick, and its `overrides/` folder (then `client-overrides/`, which overwrites it).
Server-only files and `server-overrides/` are not installed.

**MultiMC or Prism**: the Minecraft version and loader (from `mmc-pack.json`), the name, memory, Java arguments and
window size (from `instance.cfg`), and the whole game folder (`minecraft/` or `.minecraft/`): worlds, mods, settings,
resource packs and screenshots. Very old MultiMC instances (without `mmc-pack.json`) cannot be imported: open them once
in MultiMC or Prism so they update them.

The instance remembers which pack it came from (shown in its detail, “Imported from”). If it is from Modrinth, it can
be [updated to its new version](update-modpacks.md).

## CurseForge
CurseForge modpacks (zip with `manifest.json`) cannot be imported yet: that zip only lists each mod's numbers, and
downloading them needs CurseForge's service, which requires a key we don't have yet. The app explains this if you
choose one.

## Security
- Files from a `.mrpack` are only downloaded over `https://` from `cdn.modrinth.com`, `github.com`,
  `raw.githubusercontent.com` and `gitlab.com` (the ones Modrinth allows in its format).
- Each file must carry its checksums (SHA-1 and SHA-512, as the format requires) and is checked with SHA-1 on download.
  If it arrives different, the import fails and nothing is left behind.
- No path can leave the instance folder: `..`, paths starting with `/` or a drive (`C:`), `\` and names Windows does not
  accept are rejected. Links inside a zip are not copied.
- What is imported is read again from the file when it starts: nothing shown on screen is trusted.
- The instance is built in a temporary folder (`instances/.importando-<name>`) and gets its name only at the end. If the
  app is force-closed, that folder is deleted the next time it opens.
- `.mrpack` files downloaded from Explore are kept in `imports/` inside the data folder and deleted after importing (and
  when the app opens).
