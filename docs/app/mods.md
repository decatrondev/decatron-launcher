# Mods (Modrinth)

[Español](../es/app/mods.md)

Whole modpacks (Explore → Modpacks) are installed as a new instance: see [import](import.md).

The launcher searches and installs mods from [Modrinth](https://modrinth.com). A mod only works with a **loader**
(see [loaders](loaders.md)): a Vanilla instance can't use mods, and the app says so.

## Installing a mod
1. Open **Explore → Mods**. At the top it shows which instance mods go into (the selected one); **Change instance**
   picks another.
2. Search by name and sort by **Relevance**, **Downloads**, **Updated** or **Newest**. Only mods that work with that
   instance's Minecraft version and loader are shown. On a Quilt instance, Fabric mods appear too; on NeoForge for
   1.20.1, Forge mods too.
3. **Details** shows the summary, the versions that work for the instance and a **View on Modrinth** link.
4. Press **Install**. Before downloading anything, the app shows what will be installed:
   - the newest stable version that works (a test version only if there's no stable one, and it's marked);
   - the mods it **needs** to work (required dependencies), marked «Needed». Optional ones are not installed;
   - a notice if something it needs has no version for this instance, or if its author says it doesn't work with a mod you already have.
5. Confirm. Progress shows on the right, under **Downloads**.

## An instance's mods
In **Instances**, open one and scroll to **Mods**. It lists what's in its `mods` folder:
- mods from Modrinth show their name and version; files you put there yourself show as **Added by hand**;
- offline, new files show by name until they can be recognized;
- a mod that isn't for the instance's current loader or Minecraft version (for example after changing the loader) is marked.

Actions:
- **Turn off / Turn on**: renames `mod.jar` ↔ `mod.jar.disabled`, like other launchers. The mod stays but doesn't load.
- **Check for updates** and **Update all** (or **Update** on one): replaces the file with the new version. If the mod
  was off, it stays off. A stable version is only offered stable updates.
- **Remove**: the file goes to the system trash.
- **Open mods folder**.

## Safety
- Files are only accepted from `https://cdn.modrinth.com`, with a plain file name ending in `.jar`.
- Every file is checked against the fingerprint (SHA-1) Modrinth publishes. If it arrives different, it's rejected.
- What gets installed is read again from Modrinth at install time; addresses from the screen are not trusted.
- Icons are loaded from `cdn.modrinth.com`.
- The launcher identifies itself to Modrinth with its name, version and the project's contact address, as Modrinth
  asks. No data about you is sent.

## Where things are stored
- Mods: `instances/<instance>/minecraft/mods/`.
- `instances/<instance>/mods.json`: what was learned about each file (which mod it is), so it doesn't have to ask
  again and can list offline. Deleting it is safe: it's rebuilt.
