# Changes

What is under a version here becomes the text of its release, and what the program shows before it updates. So it is written for
those who use Smooth: what they will notice, in plain words.

## 0.6.112

### New

- Apps on the bar can be put in groups. Drag one onto another, wait until it goes in, let go, and give the group a name. A click opens the group.
  In there you drag apps to sort them, and drag one out to take it out of the group. A right click renames the group or takes it apart.
- The bar can sort itself: *Settings → Bar → Group apps by theme* puts apps of a kind together, such as games, browsers or AI. It is off until
  you turn it on.

### Better

- The name of a button on the bar no longer lies on top of the panel that this button has opened.

### Fixed

- You can change the Wi-Fi network again where Windows keeps the networks around you from programs because location is off. The panel then lists the
  networks this computer already knows, connects to them, and says why it cannot show the others.

## 0.6.111

### New

- The Dynamic Island is drawn anew. What plays, the time and your notifications each have a block of their own, and what waits for you is red.
  A ring around the picture on the left shows how far a song, a timer or the battery is.
- Netflix, Disney+, Prime Video, YouTube, Twitch, Crunchyroll and twenty more show their own logo in the island and in the home panel, in place of
  the one of the browser.
- More to do in the open island: a slider for the volume and the brightness, one minute more, pause and stop for a timer, and draw, copy and delete
  for a screenshot. A notification has room for two lines.
- The bar has a ground of its own for each group, the time above the date, and a name under each gauge. An app shows on its icon how many
  notifications it has left.

### Better

- Smooth takes far less memory: 123 MB came down to 39 MB on the computer it was measured on, with the desktop hidden. The moving wallpaper runs on
  the graphics card that needs the least power, and lets go of it when nobody has seen the desktop for a minute.
- The content of the island moves with its shape, and the island is not painted while nobody can see it.

### Fixed

- The island no longer opens and closes over and over under the pointer, and does not shrink away while you use it. What it tells stays for as long
  as you point at it, up to 20 seconds.
- Turning the wheel over a song shows the volume in the place of its line, and the song stays.
- "Time is up" waits until it could be seen.
- The island no longer blows up for a moment when a video goes full screen or comes back.

## 0.6.110

### New

- The power panel is new: the three modes as large buttons, when the screen goes dark and when the computer sleeps, for the mains and the battery
  each, and the battery on top. The list of plans is only there when there is more than one.
- The Dynamic Island shows the brightness when its keys change it. By [eylyilmaz](https://github.com/fursonek/smooth/pull/653).

### Fixed

- The brightness slider was missing on laptops whose fast graphics card drives the panel by itself. Windows takes that panel for a screen on a
  cable then. Smooth now knows it by its make.
- The power mode is the one you chose, also when Windows puts another one in effect for a while, and with a plan that is made for performance or for
  saving power. Learnt from [MrCrafter32](https://github.com/fursonek/smooth/pull/1120) and
  [Bluecyph](https://github.com/fursonek/smooth/pull/786).

### From Smooth 0.6.1

What [fursonek](https://github.com/fursonek/smooth/pull/1408) has put together for the next version of the original, which is not out yet:

- The Windows taskbar no longer flashes when Explorer shows it again. By Canpake59.
- Alt+Tab goes by when windows were used, also those on other desktops, by MihCWats, and its frame stays with live previews, by adad6687.
- Ctrl+Esc opens our Start during a game too, by Pistoine, and so does a Win key that a remapping tool made from Alt, by olilllioli287.
- No key is slipped in any more when Ctrl, Alt or Shift is held before Win. By dxrk666.
- Notifications are read without having Windows write its whole list anew. By avram-florin.
- Login codes and Google passwords stay out of clipboard histories. By KevinGuest and webtools-dotcom.
- The keyboard goes back to your program when a menu of the bar closes, and a file that was busy at the start is not replaced. By feelvm.
- Tray icons are asked for again after Explorer was in front. By MihCWats.
- Numbers on another screen go on during a game, by Pistoine, and islands go back into place when the screen comes back on, by sTim1312.

## 0.6.109

### New

- The panels of the processor and the graphics card show the last minutes in a large chart, with the average and the peak.
- The home panel tells the weather next to the date, if you chose a town.
- The Dynamic Island glows in the colour of the cover while music plays.

### Better

- A new coat of paint for everything: cards with light on their upper edge, headings with a sign of their own, round buttons, softer fills in
  sliders, bars and charts.
- Switches and tabs slide to their new place instead of jumping.
- The contour lines of the Sparkle themes keep to the edges of a panel, so that what is in it is easier to read.
- The menu of an app shows its icon, and the panel of the memory how much is free.

### Fixed

- Animated Sparkle themes kept the processor busy, with a panel open nearly two of its cores. They are painted by the graphics card now, on
  laptops by the one that needs less power, and take about a quarter of that.
- The Dynamic Island no longer leaves an empty outline behind for a moment when it gets smaller.

## 0.6.108

### New

- Mute in a hurry, from any app and also in a game: *Win+Alt+K* for the microphone, *Win+Alt+D* for your microphone in Discord, *Win+Alt+H* for all
  sound in Discord, *Win+Alt+A* for the app in front. The Dynamic Island says what came of it. *Settings* → *Shortcuts* switches them off.
- One button mutes every microphone: in quick settings, in the bar while an app is listening, and in the search. It stays red as long as nobody can
  hear you. By [daviddimi](https://github.com/fursonek/smooth/pull/436).
- Hover over Discord on the bar to mute or deafen there, without leaving what you are doing. By
  [GM-galibmahin](https://github.com/fursonek/smooth/pull/844).
- The music card has the volume of its player. By [andrushikk](https://github.com/fursonek/smooth/pull/582).
- A right click on an open app in the bar mutes its sound.
- When several things play at once, the Dynamic Island shows it: the icon of the second one leans on the cover, and the open island lists the others.
  Each can be paused there, and a click puts it in front. The home panel has the same list.

### Better

- A cleaner look all over: the rows of a settings section share one card with fine lines between them, and what belongs together in quick settings,
  the home panel, sound and power stands in a card of its own.
- On a low screen the list of the home panel gets shorter, so that the calendar below it stays whole.

### Fixed

- A video that was only previewed, in a chat for example, no longer stays in the island once it is paused. By
  [Canpake59](https://github.com/fursonek/smooth/pull/1222).

## 0.6.107

### Fixed

- The Dynamic Island and the bar no longer lie over a video that Spotify or another player shows all over its maximised window. They leave once the
  mouse has rested for a moment, and are back as soon as it moves.

## 0.6.106

### New

- The panel of the graphics card tells apart what it is busy with: 3D and compute, video, copying, and its memory with how much is taken. Click one
  and the list below shows the programs that use that part.
- Brightness and volume show their percentage inside the slider. *Settings* → *Appearance* switches it off. By
  [Querido-Fue](https://github.com/fursonek/smooth/pull/818).
- The mouse wheel can turn the months of the calendar. Switch it on under *Settings* → *Home panel*. By
  [Querido-Fue](https://github.com/fursonek/smooth/pull/817).

### Better

- Start is tidier: pinned apps, recent files and every category have a card of their own, and all icons stand in the same columns. A category shows
  its first three rows, and a click on *Show all* opens the rest.
- Panels look more modern: cards catch a little light at the top, and lists of programs have a bar behind each name to compare them at a glance.
- The panel of the AI limits is as tall as its accounts need. By [Querido-Fue](https://github.com/fursonek/smooth/pull/826).

### Fixed

- The memory of programs is what Task Manager shows. It was often about twice as much. By [vijaydotin](https://github.com/fursonek/smooth/pull/836).
- The limits of Claude are also found when its app comes from the Microsoft Store. By [vijaydotin](https://github.com/fursonek/smooth/pull/835).

## 0.6.105

### New

- Mica for the windows of other programs. *Settings* → *Appearance* → *Windows of other programs* gives their title bars Mica, Mica Alt or acrylic,
  makes the title bars of older programs dark, and has square, small or round corners. It is off until you choose something. Programs that draw their
  own title bar show no difference, games are left alone, and a right click on an app in the bar leaves its windows out. When you switch it off or
  quit Smooth, everything is as it was. Learnt from [Mica For Everyone](https://github.com/MicaForEveryone/MicaForEveryone).

## 0.6.104

### New

- Sparkle themes, ported natively from [Sparkle](https://github.com/lowserzeditexe-lab/Sparkle): choose 1 to 4 palettes (*Obsidian*, *Lapis*,
  *Amethyst*, *Scarlet*) under *Settings* → *Appearance*, with a direct link to the Sparkle project beside the title.
- Static or animated colour fades: choose uniform crossfade or an 8-direction wipe, with configurable duration from 0.5 s to 6.0 s.
- Topographic contour lines rendered across panels, bar islands and the Dynamic Island, with continuous background motion, cursor distortion,
  radial pointer glow and click ripples.

## 0.6.103

### New

- Updates install themselves. A notification says that a new version is here, it is put in place at a calm moment (no game, no full screen, no
  open panel), and another notification says when it is done. *Settings* → *About* → *Install new versions by themselves* switches this off.
  To get this version, click *Update now* one last time.

## 0.6.102

### Better

- Notifications no longer pile up. Repeated ones, old ones and too many from one app go by themselves, also from the list of Windows. What agents
  such as Codex report is kept for three hours, a login code for half an hour, the rest for a day. *Settings* → *Notifications* has other times, and
  *Always* keeps them all.
- Opening an app clears its notifications. This can be switched off.
- All notifications of an app are one row in the home panel, with the last one and their number. A click opens the group.

## 0.6.101

### Fixed

- A new installation looked like plain Smooth. The Dynamic Island, the bar of liquid glass, the island with processor, graphics card and memory
  and the new order of the bar are now there from the start. If you never moved the islands of your bar, it changes once with this update.
  Everything can be set back in the settings.
- A song goes to the place you click or drag to, and no longer jumps back.

### New

- The banners of Windows stay hidden while the island shows your notifications. Alarms and calls keep theirs. *Settings* has a switch for it.
- The time and the weather are at the end of the island. The limits of Claude and Codex can be put back there in the settings.

### Better

- The song has more room in the island, with a line that shows where it is.
- Several notifications of one app are shown one after another, with their number, and are grouped in the home panel.
- A notification stays while the pointer is on it.

## 0.6.100

The first release of smooth-island, an alternative version of Smooth. It has everything of Smooth 0.6.0. Its numbers are those of the Smooth it is
based on, with 100 added at the end.

### New

- A Dynamic Island at the top of the screen, apart from the bar. It makes room for the windows under it and takes a shade of them.
- The limits of Claude Code and Codex next to the time or the song, each with its logo.
- A bar of liquid glass, and icons that grow in a wave under the pointer.
- Processor, graphics card and memory in one island, and a panel with the programs that use the graphics card the most.
- Login codes from mails can be copied by themselves.
- Notifications of a phone connected through Phone Link.
- An animated wallpaper, and Start sorted into apps, games, tools and others.
- A persistence mode that keeps Smooth running.

### Better

- Updates come from the releases of smooth-island.

## 0.6.0

### New

- Smooth speaks 16 languages: English, Czech, German, Spanish, French, Italian, Hungarian, Polish, Portuguese, Vietnamese, Turkish,
  Russian, Japanese, Korean, and Chinese in both ways of writing. It follows the language of Windows, or the one you choose under
  Settings → General.
- "Dentist tomorrow 3pm" works in all of them, and so does a timer. Smooth also understands the languages of the keyboards you have
  installed.
- A button in the corner shows the desktop, and a second click brings your windows back. Turn on "Show desktop" under Settings → Bar →
  Islands. It can be dragged along the bar like the others.
- Win and Alt+Tab can open Smooth in full-screen games too. They follow what you chose under Settings → Shortcuts.
- Win+N opens the notifications, Win+Ctrl+V the volume of each app, and Ctrl+Esc opens Start.
- The clipboard list has a button that clears everything you did not keep, and buttons to copy, keep and delete on the chosen row.
- The limits of Claude can come from the Claude app, without Claude Code. Choose it under Settings → AI limits.
- A click on the cover or the title of a song opens its player.
- Alt+Tab shows a picture of minimized windows.
- Your own events count down in the pill, not only those from calendar links.
- The list of Wi-Fi networks has a button to look again.
- Every download comes with a checksum and a proof that it was built from the public code.

### Better

- The settings stay open next to other windows, so you can look something up while you change them.
- Login codes from notifications are not written to the disk, unless you keep one. Those that older versions kept there are removed.
- Notifications are read only while something shows them, and only when there are new ones.
- The bars of the player follow the music, also when it is quiet or plays on another output.
- Live wallpapers keep moving while a panel is open.
- Panels leave the disks and the power settings alone until something shows them, so they open faster.
- Search finds names with more accents without typing them, and knows more kinds of web addresses.
- Chinese, Japanese and Korean text is drawn inside the field while you compose it.
- Removing Smooth leaves nothing behind that it added elsewhere.
- The language no longer depends on your region. With Windows in English, Smooth is in English.

### Fixed

- The Start menu of Windows should no longer open together with ours. That happened with games like Counter-Strike 2, on a busy PC, and
  next to PowerToys. If it still does for you, tell us in which game.
- Start opens only when Win was pressed alone, not after a longer shortcut.
- The taskbar of Windows hides also when Smooth starts before it. A restart of Explorer is no longer held up, and icons in the background
  come back after it.
- With space reserved for the bar, windows end where it begins again.
- The bar stays while the menu of an icon in the background is open. Their menus open next to them, and a double click reaches them.
- Notifications of Windows make their sound again.
- Smooth joins WPA3 and older WPA networks, and keeps a saved network when joining fails.
- The brightness of a laptop screen is right on battery, and quick settings notice the charger and waking up.
- Previews of windows come back after the graphics driver was reset.
- A window closed in Alt+Tab no longer leaves a gap, and a last row that is not full stands in the middle.
- "Draw on it" opens the picture in newer versions of the Snipping Tool.
- Space on a button no longer types a space into the search field as well.
- Cleared notifications stay cleared.
- The pill names only programs that really use the microphone.
- The limits of Codex come from the newest session of the account you use.
- Events that repeat once a quarter, every two weeks or on extra dates show on the right days.
- Login codes that look like a year are found, and telephone numbers are not taken for one.
- The calculator reads 5,000 as five thousand, and a price is no longer taken for a time.
- A copy of more than 500 files is kept whole.
- "Run as administrator" keeps what a shortcut hands to its program.
- Steam games are in Start once, not twice.

More than fifty people made this version. For the languages, thank you @AlexBrin, @ltwpzhg3794-cmyk, @NikolaJyun, @giorno3247, @nazunamoe,
@networkchannel, @pavelsiller, @ardakrt, @aquirozdev, @DeadforKen, @miguepaintball, @VitorAf0nso, @luh3o, @recn1, @23xjzjdfqif123175,
@Carpethuret and @Taekominami! For everything else, thank you @4i8, @9050nasser, @AakashMutum, @adityasinha-4real, @akashsaladi,
@benoitzelsmann, @BlackSoul1337, @CJKaufman, @cremedebacuri, @Danielxpj, @daviddimi, @demacrook, @DizaDesire, @dxrk666, @fransobral,
@GOLDSTEALTH, @Hasher95, @Incognito391, @Istiak-ahamed, @lemon079, @lunar-me, @mirpri, @MMETehrani, @Normolo, @p4c1f1cu5, @pyrosensei,
@RevKM, @rudycelekli, @saltlake002, @ssh-gaurav, @uqruu8, @vijaydotin, @vladimirdeynichenko, @VoolFI71, @webtools-dotcom, @X1nDi, @Xiasts,
@yrCodem, @yuvrajsarvaiya505-lgtm, @damian5602, @melkor2193 and @brnmadalena, and everyone who wrote down what went wrong!

## 0.5.0

### New

- Icons of programs in the background can be pinned to the bar. Choose "Pin icons" in quick settings, or go to Settings → Bar → Tray
  icons.
- With a bar on every screen, each can show only the apps that have a window there. It is "Open apps" under Settings → Bar.
- Panels can float beside the bar, so nothing on it moves when they open. Turn on "Floating panels" under Settings → Bar.
- The preview of a player has buttons for previous, pause and next, and they reach that player and no other.
- The volume of each app is one click away: the arrow next to the volume in quick settings.
- The size of the app icons on the bar can be chosen, from 16 to 32 pixels.
- A middle click can close an app instead of opening a new window. There is a switch for it under Settings → Bar.
- The disk island can show how busy the disk is instead of the free space.
- The accent can be the one of Windows. That also follows programs with moving wallpapers when they set it.
- The brightness of a screen that shows HDR can be changed.

### Better

- Search finds files on all disks when Windows is set to index them.
- New programs show up in Start within seconds, and uninstalled ones leave it.
- A click on a notification opens what it is about when the program says where that is.
- The bar steps aside for more games, not only those from Steam.
- Another tab or another page of the settings changes only what is new, and the rest no longer blinks. Changing a colour or a size no
  longer takes you back to the top of the page.
- Icons in the notification area are sharp.
- A picture of the wallpaper stands in for the glass on Windows 10, and the icons there are no longer empty boxes. Smooth is still made
  for Windows 11.

### Fixed

- SourceTree and other programs that show their progress on the taskbar no longer crash at their start.
- Menus of icons in the background stay open, and the bar no longer covers their last entries.
- Pinned profiles of Chrome and Brave have their own icon, open, and keep their windows to themselves.
- The bar comes back over maximized windows that draw their own title bar.
- Programs that dim the screen or draw on it no longer make the bar go away.
- Alt+Tab goes to the previous window even when the pointer lies over another one.
- Turning off the bar on other screens no longer crashes Smooth when the settings are open on one of them.
- A laptop beside a bigger screen has its brightness back, and a screen that cannot be dimmed no longer dims another one.
- Events made in other time zones show at the right time. Events on weekdays stay away from the weekend, and those that give their length
  have one.
- "timer 1.5h" runs for an hour and a half, not for fifteen hours.
- A screenshot flies into the pill once, not twice.
- The preview of a colour stays in sight while you pick it.

Most of this was made by people who joined in since the last version. Thank you @yanexx01, @W4L0KI, @marotherwise, @ardakrt, @till-tus,
@AetherLapse, @usopp-sama, @VitorAf0nso, @desmonub, @juminai, @MihCWats, @samu-el, @Kukzze, @yrCodem, @uqruu8, @arex6240,
@Jnyananjan, @dlndaii, @n3vzery, @electr0x0 and everyone who wrote down what went wrong!

## 0.4.1

### Fixed

- Maximized windows end where the bar begins. The space for the bar was not kept before, so it covered their edge.
- Pinned programs like Steam and Proton VPN have their icon back, and open with a click.
- Icons of programs in the background stay in the list. Some of them, Proton VPN for one, were gone after a moment.
- Windows of programs that run as administrator come back when you click them on the bar.
- Pins keep the order they have on the Windows taskbar, also when some of the programs are open already.
- Smooth no longer closes right after its start on some versions of Windows when there are a few notifications.
- The bar no longer waits for the Windows taskbar to answer. That could make it hang, most of all on older versions of Windows 11.
- Events that repeat every month show all their dates, and "the second Tuesday" or "the last working day" are understood.

### Better

- Win+B goes to the icons of programs in the background. The arrow keys move between them, and Shift+F10 or the menu key opens their
  menu.

Most of this comes from people who found the cause or sent the fix. Thank you @sakazux, @sh-ayu, @pyrosensei, @pabloescobar-reborn,
@sivasaiboggu and @MortezaFp!

## 0.4.0

### New

- Win+V opens what you copied: texts, links, colours, files, and pictures large enough to see. Type to search, and Enter puts it
  right where you were typing. What you need often can be kept for good.
- A screenshot flies into the pill and waits there for a few seconds. Drag it into a chat or a folder, or point at it for a closer
  look and draw on it. It goes away by itself and stays in the list. If you would rather not see it, there is a switch under
  *Settings → Notifications*.
- Everything in the list can be dragged out into any program.

### Better

- The bar no longer comes out over a game or a video in full screen when the pointer gets to the edge of the screen.

## 0.3.1

### Better

- A program started from Start, from search or from the bar has the keyboard at once. Before, you often had to click into it first,
  most of all with browsers.

## 0.3.0

### New

- The menu of an app in Start and in search opens the location of its file, and uninstalls it after a question. Apps from the Store
  also have a way to their settings there.
- The menu of an app on the bar opens the location of its file too.

### Better

- Menus over a panel are frosted, so that the text under them no longer shines through.

## 0.2.0

The first version to download, and the first that can replace itself with the next one.

### New

- Smooth looks for new versions. The pill says when there is one, a click shows what is new, and one more click brings it. If the
  new version does not start, the old one takes its place again.
- Windows can be moved by dragging their preview out of the bar, also to another screen.
- The agents of T3 Code can speak up in the pill when they need an answer. It is off until you switch it on under Notifications.
- Apps found by searching can be pinned to Start.

### Better

- Alt+Tab lays windows out wider than tall, so two or three of them are next to each other.
- A bar that hides comes back faster, and spreads out from where the pointer is.
- AI limits take less room: small rings on the bar, everything else after a click.
