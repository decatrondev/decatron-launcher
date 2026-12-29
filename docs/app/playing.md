# Playing

[Español](../es/app/jugar.md)

## Launch the game
1. Add your Microsoft account in **Accounts** ([accounts](accounts.md)).
2. Select an instance in **Instances** ([instances](instances.md)).
3. Press **PLAY** in the right panel, or **Play** on the instance.

Before launching, the launcher checks the game files, Java and your account. If files are missing, it downloads them; if
Java is missing, it asks whether to install it. While it says **Getting ready…** you can cancel.

Launching the game needs a connection, because the account has to be checked. Playing offline is not available yet.

The instance of a [series](series.md) joins its server directly.

## While you play
- The launcher minimizes and comes back when you close the game. Change it in **Settings → Minimize when playing**.
- You can open **several instances at once**, but not the same one twice.
- What an open instance uses (its version, its loader, its mods) can't be changed or deleted until you close it.
- With Discord open, your profile shows the instance and the time played. Turn it off in **Settings → Discord presence**.
- If you close the launcher, the game stays open, but the rest of that session is not logged.

## Stop
**Stop** closes the game abruptly, after asking you: you may lose what wasn't saved. If the game responds, it's better to
quit from its menu.

## If the game closes with an error
The app tells you and offers **See the log**. If you use mods, try turning off the last ones you added.

| Notice | What to do |
|--------|------------|
| Game files are missing | The launcher downloads them again. When it finishes, press **PLAY**. |
| Java is missing | Install it with the button that appears and press **PLAY**. |
| The chosen Java doesn't work, or is too old | Choose another or go back to **Automatic**, in the instance or in **Settings**. |
| Couldn't open the game | Repair the version in **Instances → Versions**. |

## The game log
**Game log**, in the instance, shows the last things the game wrote. It is stored in `instances/<instance>/game.log`,
only on your computer: it is replaced every time you play and takes up to 20 MB.

Your session's permission is masked before saving it. Even so, check it before sharing it: it may contain your player
name and paths on your computer. The game also writes its own logs in `minecraft/logs`, and the launcher masks nothing
there.
