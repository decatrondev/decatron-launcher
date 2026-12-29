# Updates

[Español](../es/app/actualizaciones.md)

The launcher checks for new versions when it opens and every 6 hours, and downloads them while you use it. **They never
install on their own:** when one is ready, a notice appears with **Update now** and **Later**.

- **Update now** closes the launcher and opens it with the new version. It takes a few seconds.
- **Later** hides the notice until the next time you open the launcher. You can also update from **Settings → Updates**.

You can't update with a game open or downloads in progress: the notice waits until they finish. Your instances, worlds
and accounts are not touched.

## If the new version doesn't open
The launcher goes back to the previous version on its own and stops offering the one that failed for 24 hours. It shows
in **Settings → Updates**. You can keep playing.

## Channels
In **Settings → Updates**:
- **Stable**: finished versions only.
- **Testing**: new versions before anyone else; they may have bugs.

Changing channel checks right away. Pressing the one you already have does nothing.

If an old version stops being usable, the update is required and the notice doesn't offer **Later**.

## Safety
- The version list is signed. If the signature is not ours, nothing is installed.
- Every download is checked against its size and fingerprint (SHA-256), when downloaded and again before installing.

## Which copies update
On Windows, those set up by the installer. On Linux (Flatpak) the launcher only lets you know about the new
version: you install it from your app store or with `flatpak update net.decatron.launcher`, and the channel is
the one you installed.

 A loose copy, or one you compiled, shows a notice in Settings: it's not an error.

Each step is written to `logs/updates.log`, inside the default data folder.
