# Accounts

[Español](../es/app/cuentas.md)

To play you need a **Microsoft account** that owns **Minecraft: Java Edition**. You add it once and the launcher
remembers it.

## Add an account
1. Open **Accounts → My accounts** and press **Add account**.
2. Press **Sign in with the browser**: Microsoft's page opens. Sign in with the account you use for Minecraft. You have
   10 minutes.
3. Go back to the launcher: your player name shows in the list and in the right panel, and the account is now in use.

If the browser doesn't work, press **Use a code**: the launcher shows a code and an address, which you can open in any
browser (your phone's too). **Don't share that code or type one someone else sends you:** it is a known scam to get into
other people's accounts.

## Several accounts
You can add as many as you want. You play with the one marked **In use**; to change it, press **Use** on another one.

## Remove an account
**Remove** makes the launcher forget the session on this computer. Your instances and worlds are not touched. If you
also want to take away its permission, that is done on Microsoft's page: the confirmation window has the link.

## Your session
- You only type your password on Microsoft's page: the launcher never sees it.
- The session is stored **encrypted on your computer**, in `accounts.json`. The key that opens it is in the system's
  secure storage: Credential Manager on Windows or the keyring on Linux.
- If a Linux computer has no keyring, the key stays in `accounts.key`, readable only by your user, and the app tells
  you. Once you install a keyring (for example GNOME Keyring or KWallet), the launcher uses it on its own.
- The session is only used with Microsoft, Xbox and Mojang. It doesn't go through our servers.
- It renews itself when you play and, if it hasn't been checked for a day, when you open the launcher. If you don't open
  it for a long time or change your password, Microsoft may ask you to sign in again. It's not an error.

## If something fails
The app explains each problem. The most common ones:

| Notice | What to do |
|--------|------------|
| This account doesn't own Minecraft: Java Edition | You may have signed in with another account. If it's the right one, the game has to be bought. |
| You need to choose a player name | Open the official Minecraft launcher once. With Game Pass it is required the first time. |
| This account has no Xbox profile | Sign in once at xbox.com with that account. |
| It's a child account | An adult has to add it to their Microsoft family and allow it to play. |
| The secure storage is locked | Unlock your computer's keyring and press **Retry**. Your accounts are still saved. |

To launch the game, see [Playing](playing.md).
