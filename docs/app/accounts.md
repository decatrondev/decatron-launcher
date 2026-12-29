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

## Your Decatron account (optional)
It is separate from the Microsoft ones and you don't need it to play. It
is used to ask to join streamers' [series](series.md). There is only one: signing in with another replaces it.

1. In **Accounts → My accounts**, scroll down to **Decatron** and press **Sign in with Decatron**.
2. decatron.net opens in your browser. Sign in if asked and accept. The launcher asks to see your profile (name and
   avatar), and to join or leave series on your behalf. You have 10 minutes.
3. Go back to the launcher: your name shows as **Connected**.

**Sign out** deletes the session from your computer and tells Decatron so it stops being valid. If there is no internet
at that moment, it is still deleted from your computer and expires on its own after 30 days.

## Remove an account
**Remove** makes the launcher forget the session on this computer. Your instances and worlds are not touched. If you
also want to take away its permission, that is done on Microsoft's page: the confirmation window has the link.

## Your session
- You only type your password on Microsoft's page: the launcher never sees it.
- The session is stored **encrypted on your computer**, in `accounts.json`. The key that opens it is in the system's
  secure storage: Credential Manager on Windows or the keyring on Linux.
- If a Linux computer has no keyring, the key stays in `accounts.key`, readable only by your user, and the app tells
  you. Once you install a keyring (for example GNOME Keyring or KWallet), the launcher uses it on its own.
- The Microsoft session is only used with Microsoft, Xbox and Mojang. It doesn't go through our servers.
- The Decatron one is only used with decatron.net. It renews itself when you open the launcher and when you use series; if you
  go 30 days without opening it, you have to sign in again.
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
