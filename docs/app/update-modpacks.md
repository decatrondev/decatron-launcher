# Update a modpack

[Español](../es/app/actualizar-modpacks.md)

If an instance comes from a Modrinth modpack, the launcher looks for a new version when you open its detail and lets you
know. It never updates by itself.

## Which instances can be updated
- Those you installed from **Explore → Modpacks**.
- Those you imported from a `.mrpack` with launcher 0.2.3 or newer, if Modrinth recognizes the file.

Those imported from a `.mrpack` before 0.2.3 and those from MultiMC or Prism can't: we don't know which Modrinth modpack
they are. Nor if Modrinth no longer has the installed version. In those cases the instance works the same.

## How to do it
1. Open the instance in **Instances → My instances** and press **View and update**.
2. Choose the version. The recommended one is selected; test versions have a label. Only versions newer than yours are
   shown, and not those for an older Minecraft: worlds don't go back properly to an old version.
3. Press **See what changes**. Both versions of the modpack are compared with your instance and you see the summary.
   Nothing has changed so far.
4. Press **Update**. If Minecraft or the loader change, they are installed at the end.

That instance's game has to be closed.

## What stays and what changes
| | What happens |
|---|---|
| Worlds, server list and screenshots | Not touched |
| Game options (`options.txt`) | Not changed. One exception: if a resource pack you have active changes its file name, that name is corrected so it stays active |
| Mods you added | They stay. If the new modpack brings the same one, only the modpack's remains. You are told which ones may not work |
| Modpack mods you removed | They don't come back |
| Mods you disabled | They stay disabled |
| Modpack mods you updated yourself | They move to the version the modpack brings |
| Mod settings | They change only where the modpack's author changed them |
| Settings changed by both you and the author | The modpack's is used, and yours is kept aside |

What is kept aside is in the instance's game folder, in `launcher-backup/<previous version>/`.

## The full copy
Before updating you can tick **Make a full copy of the instance first**; it says how much space it takes. It is ticked if
the Minecraft version changes. The copy is another instance, with its worlds: it lets you go back, and you can delete it
whenever you want.

## If something fails
Everything is downloaded and checked first, and only then are files changed. If it fails, you cancel or the app is
force-closed, the instance goes back to how it was.

## Limits
- A mod that is not on Modrinth and changes its file name can't be recognized as the same one: the summary shows it as one
  leaving and another coming in. If you had removed or disabled it, check it after updating.
- CurseForge modpacks can't be imported or updated yet.
