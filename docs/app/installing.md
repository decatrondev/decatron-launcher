# Installing and uninstalling

[Español](../es/app/instalar.md)

## Windows
Open the installer, choose whether you want a desktop shortcut and press **Install**. It installs only for your user and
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

## Without a window
```
"<installer>.exe" --silent [--no-desktop]
"<program folder>\uninstall.exe" --uninstall --silent [--remove-data]
```

## If you compile it
```sh
npm run build:setup
LAUNCHER_PAYLOAD=/full/path/to/the/app cargo build --release -p launcher-setup
```
