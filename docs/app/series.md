# Series

[Español](../es/app/series.md)

A series is a Minecraft server that a streamer runs with Decatron. In **Series** you see what's available, ask to join
and follow your request. The streamer decides who plays.

## What you need
- Your Decatron account connected, so the streamer knows who is asking to join.
- Your Minecraft: Java Edition account in use ([accounts](accounts.md)).

If you connected Decatron before series existed, the launcher asks you to sign in again to accept the new permission.
It's not an error.

## Ask to join
1. In **Series**, choose one from **Open to everyone** or type the code the streamer gave you. A link ending in the code
   works too.
2. Check who can join, the version, the dates and the rules, and press **Ask to join**.
3. Check which Minecraft account you'll play with, accept the rules and answer the question, if there are any.
4. Press **Send request**.

Each series allows one Minecraft account per Decatron account.

## What each status means

| Status | What happens |
|--------|--------------|
| In review | The streamer hasn't replied yet. You can close the launcher: the request stays saved. |
| Accepted | You're in. Once the streamer has the server ready, you'll be able to play. |
| Not accepted | The streamer said no. Only they can change it. |
| Out of the series | You were in and the streamer removed you. |
| Ended | The series is over and its server can no longer be joined. |

**Withdraw request** and **Leave the series** free up your spot. You can ask to join again afterwards.

## Play
1. Once accepted, open the series and press **Get ready to play**. The launcher creates a separate instance with the
   series' modpack and version. Your other instances are not touched.
2. Press **Play**: Minecraft opens and joins the server directly. It works the same from the instance.

You have to play with the same Minecraft account you asked to join with.

The server address isn't shown. If the streamer installed the server gate, you can only join with **Play**: not by typing
the address in Multiplayer or from another launcher. While the game stays open you can leave and reconnect; keep the
launcher open too. Once you close the game, press **Play** again to get back in.

**If the series changes** its version or modpack, you have to update before playing: the **Update** button appears in the
series. Your settings, shaders and resource packs stay. If it moves to a different modpack, a new instance is created and
the previous one stays as a regular instance.

### If the modpack includes files from the streamer
Almost every mod is downloaded from Modrinth. A streamer can also upload their own: before installing them, the launcher shows
you the list and asks. A mod is a program that runs on your computer and nobody reviewed those, so accept only if you trust the
streamer. If you cancel, nothing is installed. If one of them changes later, it asks again.

When the streamer publishes a change, you'll see what changed next to the **Update** button.

## The series' instance
- The streamer decides the version, loader and mods: the launcher doesn't let you change them there.
- You can add [resource packs and shaders](packs.md). Shaders need the modpack to include Iris or Oculus.
- If you want it your way, duplicate it: the copy no longer belongs to the series.
- If the series ends or you're no longer in it, the instance stays on your computer, but it doesn't join the server.
  Delete it whenever you want.

If **Play** opens Minecraft without joining the server, the launcher tells you why: the address is missing, the series
ended, you have to sign in with Decatron again or Decatron didn't respond.

## How the series looks
Each streamer gives their series its own look: logo, color, banner, background and social links. You see it on the series page
and also on **Home** when its instance is selected, with the **Play** button in its color. The social buttons open in your
browser. When you select another instance, the launcher goes back to its usual look.

If the streamer picked a color that is hard to read, the launcher makes it lighter or darker. Offline you see the name, the
color and the links, but not the images. This isn't an error.

## The look inside Minecraft
The streamer can also design how Minecraft looks in their series: loading, joining, the menu, the pause screen and the one
shown when you disconnect. You see it when you press **Play**; there is nothing to install by hand.

- It works in series with Fabric or without mods (26.4.1, 1.21.1 and 1.20.1), NeoForge (26.4.1 and 1.21.1) and Forge (1.20.1). In the rest, Minecraft looks the same as always.
- With Forge and NeoForge, their own loading screen comes first, then the series one.
- In a series without mods, the launcher adds Fabric to the instance, on its own and only once: when getting it ready or when
  you press **Play**. Your worlds and settings stay. If it can't, Minecraft opens without the look and it tries again next time.
- Only the series' instance changes. The game's buttons are still there: the ones the streamer left out are under **More**.
- The design updates itself when you play. Without a connection, the last one you downloaded is used.
- It can show live data: whether the server is online and how many are playing, the latest news post, the rules, the
  networks and the next event, in your time. The launcher refreshes them every minute while Minecraft is open. Without a connection you see the last ones you
  downloaded, without the server status.
- It can have a song, instead of Minecraft's menu music. It starts when the game finishes loading and fades out when you join
  the world. To turn it off, press **Music** in the menu: the launcher remembers it for that series. You set the volume with
  **Music** in Minecraft's sound options. If you stream, ask the streamer whether the song is copyrighted.

If Minecraft closes with an error shortly after opening, the next time it opens without the series look and the launcher
tells you.

## Testing a draft (for the streamer)
If you uploaded your own modpack in the Decatron panel, you can open it before publishing:

1. Open your series with the same Decatron account. **Your draft** appears at the top, and only you can see it.
2. Press **Test draft**. It's installed in a separate instance; the series one isn't touched.
3. Press **Play** and leave Minecraft on the menu for about 30 seconds. The panel marks it as tested.

The draft doesn't join the series server. Reaching the menu means the mods load together, but it doesn't guarantee that
everything works inside the world or on every computer. When you no longer need it, delete that instance from **Instances**.

## Calendar
If the streamer added events, the series page shows **Next event** with its day, time and how long is left, and the following
ones below. The next one is also shown on **Home** when the series' instance is the selected one.

- The time is your computer's. If it doesn't match what the streamer said, it's because you are in different countries.
- **Rescheduled**: that date was moved. **Canceled**: there's no event that day; the others stay the same.
- It updates every five minutes while the launcher is open. Without a connection you see the last ones you downloaded.

If you don't see this part, the streamer hasn't added events or they have ended. This isn't an error.

### Notices before an event
If the streamer turned them on and accepted you in the series, the launcher lets you know 10, 30 or 60 minutes before,
depending on what they chose.

- The notice appears at the top, on any screen of the launcher, and goes away by itself when the event starts. If the launcher
  is minimized or behind another window, it also appears as a Windows or Linux notification.
- The launcher has to be open. If you close it, there are no notices.
- To stop getting them for one series, uncheck **Let me know 30 minutes before each event** (or whichever applies) in its calendar. To stop getting any, turn
  them off in **Settings** → **Series notices**.
- If you only see it inside the launcher, your system has notifications turned off or is in “Do not disturb”. This isn't an
  error.

## News and sponsors
The streamer can publish news on the series page. The one they pinned comes first, marked **Pinned**; the rest go from newest
to oldest. If there are more than three, press **See all posts** to read them.

The series' sponsors may appear at the end of the page. Those with a website open in your browser. The streamer chooses them,
and they are only shown in the launcher: never inside Minecraft.

If you don't see these parts, the streamer hasn't added any. This isn't an error.

## What is sent
- To Decatron: your Minecraft name and ID, your answer and whether you accepted the rules.
- To Mojang: a check that the account is yours, the same one made when joining any server.
- Your Microsoft session isn't sent to Decatron.
- The streamer and their team see your Decatron name, your Minecraft name and your answer.

## If something fails

If the server says to join with “Play” and you just pressed it, wait a few seconds and reconnect. It's not an error.

| Message | What to do |
|---------|------------|
| You don't meet the requirement | It's checked with the Twitch and Kick accounts linked in Decatron. Make sure they're the ones you use on that channel. |
| We couldn't find that series | Check the code with the streamer. |
| That Minecraft account already asked to join | Another Decatron account used it in that series. Sign in with that one, or use a different Minecraft account. |
| Your account can't play online | Check your Xbox account's privacy settings. If it's a child account, an adult in the family has to allow it. |
| Mojang isn't responding | Try again in a few minutes. |
