# Versions and Java

[Español](../es/app/versiones.md)

A **version** is Minecraft as Mojang publishes it (for example 1.21.4 or 26.3). Installing it puts on your
computer everything it needs: the game, its libraries, its sounds and languages, and the logging configuration.

## Installing a version
1. Open **Instances → Versions**.
2. Pick the type: **Official**, **Previews** (Mojang's test versions, they may have bugs) or **Old** (beta and
   alpha). Searching by number includes every type.
3. Press **Install**.
4. If the version needs a Java you don't have yet, the launcher asks first:
   - **Install Java and the game**: downloads both at once.
   - **Game only**: downloads only the game; it asks again next time you install or repair that version.
5. Progress shows on the right, under **Downloads**. You can cancel at any time; what was already downloaded is kept.

## Repair and remove
- **Repair** checks the fingerprint of every file of the version and downloads again only the missing or damaged ones.
- **Remove** deletes that version's game. Libraries, sounds and Java stay, because other versions share them.

## Java
Each version asks for a different Java (for example Java 8 for 1.16.5 and older, Java 21 for 1.21.4 and Java 25
for 26.3). In **Settings → Java**:
- **Automatic** (default): the Java each version asks for is used. It is downloaded from Mojang's servers, the
  same one the official launcher uses, and you are asked before it is installed.
- **Choose one**: you pick a Java program on your computer (`java`, or `javaw.exe` on Windows). The launcher
  checks that it works and warns you when installing a version that asks for another Java.

On computers Mojang doesn't publish Java for (for example Linux on ARM) automatic mode can't install it: the app
explains this and you have to pick one by hand.

## Safety
- The game and Java are **always downloaded from Mojang's official servers**; the launcher doesn't redistribute them.
- Every file is checked against the fingerprint (SHA-1) Mojang publishes. If it arrives different, it is rejected
  and requested again (up to 3 times); if it's still wrong, the install stops and the version is not marked as installed.
- Disk space is checked before starting.

## Offline
Without internet the last saved version list is shown (with a notice) or, if there is none, only the installed
versions. Installing something new needs a connection.

## Data folder
**Settings → Data folder** shows where everything is stored and lets you change or open it. When you change it,
what was already downloaded stays in the previous folder. Inside, the same folder layout as Minecraft is used:
`versions/`, `libraries/`, `assets/` and `runtime/` (Java).

## Discord presence
With Discord open on the same computer, your profile shows «In the launcher» (or «Playing», with the time), the instance (name, Minecraft version and loader) and a button to download it.
Turn it off in **Settings → Discord presence**. If Discord isn't open, the launcher waits and retries on its own.

## Playing
Launching the game needs a Microsoft account ([accounts](accounts.md)) and an instance with that version
([instances](instances.md)). How to play: [playing](playing.md).
