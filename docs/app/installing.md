# Installing and uninstalling

[Español](../es/app/instalar.md)

## Windows
Download it from the `/download` page of the website. Open it, choose whether you want a desktop shortcut and press **Install**. It installs only for your user and
doesn't ask for administrator permission. It comes in Spanish and English.

The installer is not digitally signed yet, so Windows may show “Windows protected your PC”. Press **More info → Run anyway**.

If you already had it, installing over it doesn't touch your instances, worlds or accounts.

## Uninstalling
From **Settings → Apps → Installed apps**. Close the launcher and the game first.

| | Box unchecked | With “Also move my instances and worlds to the trash” |
|---|---|---|
| Program and shortcuts | Removed | Removed |
| Microsoft accounts | Signed out on this computer | Signed out on this computer |
| Instances and worlds | Kept | Moved to the trash |
| Game files (versions, Java) | Kept | Deleted |
| Settings | Kept | Deleted |

The box starts unchecked. If you chose your own data folder, only the folders the launcher creates there are touched
(`instances`, `versions`, `libraries`, `assets`, `runtime`, `loaders`, `imports`), and all of them go to the trash.

If something can't be moved to the trash, you are told and the program is not removed.

## Linux
The launcher comes as a Flatpak and is installed, updated and uninstalled with your system: from your app store
(GNOME Software, Discover) or with `flatpak`. The instructions are on the download page, `/download`. The testing version is installed with:

```
flatpak install --user https://launcher.decatron.net/flatpak/net.decatron.launcher-beta.flatpakref
```

To uninstall it: `flatpak uninstall net.decatron.launcher`. Your instances and worlds stay in
`~/.var/app/net.decatron.launcher/`; to delete them too, add `--delete-data`.

What the Flatpak asks for, and why:
- Network: downloading Minecraft, Java and mods, and signing in with Microsoft.
- Display, sound and graphics card: the launcher and the game.
- Home folder: importing from other launchers and choosing another data folder.
- System keyring: storing the key for your accounts.
- Discord: the presence on your profile.

The trash is your computer's: what you delete from the launcher can be recovered there.

## Without a window
```
"<installer>.exe" --silent [--no-desktop]
"<program folder>\uninstall.exe" --uninstall --silent [--remove-data]
```

## If you compile it
```sh
npm run build:setup
LAUNCHER_PAYLOAD=/full/path/to/the/app cargo build --release -p launcher-setup
packaging/flatpak/build.sh beta     # Flatpak in packaging/flatpak/repo
```
