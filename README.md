<p align="center"><img src="docs/images/island-bar.png" width="100%" alt="The island with a song at the top of the screen, and the bar with processor, graphics card, memory, apps and status below"></p>
<h1 align="center">smooth-island</h1>
<p align="center">An alternative version of <a href="https://github.com/fursonek/smooth">Smooth</a>, the shell for Windows 11, with a Dynamic Island at the top of the screen.</p>
<p align="center"><a href="https://github.com/networkchannel/smooth-island/releases/latest">Download</a> · <a href="#sparkle-themes">Sparkle themes</a> · <a href="CHANGELOG.md">What is new</a> · <a href="#let-an-ai-install-it">Let an AI install it</a> · <a href="#en-français">En français</a> · <a href="https://github.com/fursonek/smooth">The original</a></p>

> **Entirely based on [fursonek/smooth](https://github.com/fursonek/smooth).** The shell, its glass, its springs and its care for your
> taskbar are the work of fursonek and the contributors of Smooth. This is a modified version of Smooth 0.6.0, not made or supported by them,
> under the same licence, the GPL 3.0. If something is wrong here, report it here and not there.

## What is different from Smooth

- **The island** sits at the top of the screen, apart from the bar. It shows the song, a timer, the next event, the volume, a login code
  or a notification, and grows for each of them. It shrinks or tucks itself away when a window needs the space under it, takes a shade of dark
  windows so that it stays visible, and comes back when the pointer rests at the top. The banners of Windows stay hidden, as the island shows
  the same notifications, one after another. Alarms and calls keep theirs.
- **The limits of Claude and Codex** are on the bar, and next to the time or the song if you want them there, each with its logo. Smooth asks the Claude Code on your computer for them.
  Antigravity is supported too, through its own command line.
- **The bar** is made of liquid glass, which can be changed. Processor, graphics card and memory share one island, and the graphics card has a panel with the
  programs that use it the most. Icons grow in a wave under the pointer.
- **Login codes from mails** are found in more of their forms, also in French, and can be copied by themselves.
- **Notifications of your phone** arrive through Phone Link.
- **Windows of other programs** can have title bars of Mica or acrylic, dark ones too, and other corners.
- **The desktop** can have an animated wallpaper that rests while windows cover it.
- **Apps** in Start are sorted into apps, games, tools and others.
- **Sparkle themes**, ported natively from the [Sparkle](https://github.com/lowserzeditexe-lab/Sparkle) project: pick 1 to 4 palettes (*Obsidian*, *Lapis*, *Amethyst*, *Scarlet*) with static or animated fades (uniform or 8-direction wipe), organic topographic contour lines, continuous motion, cursor distortion and click ripples across every panel, bar island and the Dynamic Island.
- **Persistence mode** keeps Smooth running, and above the taskbar of Windows.

Nearly all of it can be changed or switched off in the settings. The texts that only exist here are in English, French and Polish.

| | | |
|---|---|---|
| ![A song in the island](docs/images/island-music.png) | ![The date, the time and the limits of Claude and Codex](docs/images/island-limits.png) | ![A focus timer in the island](docs/images/island-timer.png) |

## Sparkle themes

Ported natively in Rust / Direct2D / DirectComposition from the **[Sparkle](https://github.com/lowserzeditexe-lab/Sparkle)** project, Sparkle themes bring its signature palettes, layered radial glows, directional fades, and interactive topographic contour lines directly onto Smooth Island's glass surfaces.

<p align="center"><img src="docs/images/sparkle-bar.png" width="100%" alt="Dynamic Island and bar styled with a Sparkle Lapis to Amethyst directional fade and topographic contour lines"></p>

### Options in *Settings → Appearance*

- **Sparkle themes (`1–4 / 4`)** — Multi-select between **Obsidian**, **Lapis**, **Amethyst**, and **Scarlet** (or **Off** to return to Dark / Light / Like Windows). A direct **[Sparkle project](https://github.com/lowserzeditexe-lab/Sparkle) ↗** shortcut sits right beside the title.
- **Fade** — Blend 2 to 4 selected Sparkle colours together. Switching it on with a single colour automatically adds a second palette, just like Sparkle.
- **Animate fade** — Switch between a static multi-stop directional gradient and a smooth cosine-eased cycle across the selected palettes.
- **Fade mode** — Choose **Uniform** crossfade or **Directional** wipe.
- **Direction** — Pick any of 8 directions (`0°`–`315°` in `45°` steps: up, up-right, right, down-right, down, down-left, left, up-left) for both static gradients and directional wipes.
- **Duration** — Set the transition duration from `0.5 s` to `6.0 s` (`0.5 s` steps).
- **Contour lines** — Render Sparkle's organic topographic curves across panels, bar islands, and the Dynamic Island.
- **Animate background** — Keep the contour waves flowing continuously in phase across every surface (paused automatically when hidden or when Windows animations are off).
- **React to cursor** — Smoothly distort contour lines near the pointer with a radial halo glow, highlight nearby strokes, and trigger expanding ripples on click.

### Showcase

| Settings — Multi-colour fade, mode, 8-way direction & duration | Settings — Obsidian, contour lines, background motion & cursor reaction |
|---|---|
| ![Sparkle settings with 3 selected colours, directional fade, direction picker and Sparkle project link](docs/images/sparkle-settings.png) | ![Sparkle settings in Obsidian showing contour lines, animate background and react to cursor options](docs/images/sparkle-obsidian.png) |

| Quick Settings — Amethyst | Home Panel — Lapis × Scarlet (static `135°` gradient) |
|---|---|
| ![Quick Settings styled with Sparkle Amethyst palette and contour lines](docs/images/sparkle-quick.png) | ![Home panel styled with a static 135 degree Lapis to Scarlet Sparkle gradient and contour lines](docs/images/sparkle-home.png) |

### En français

**smooth-island** est une version alternative de [Smooth](https://github.com/fursonek/smooth), entièrement basée sur ce projet de fursonek et de
ses contributeurs. Elle ajoute une Dynamic Island en haut de l'écran, les limites de Claude Code et de Codex, une barre en verre liquide, la
carte graphique à côté du processeur et de la mémoire, la copie des codes reçus par mail, ainsi que les **thèmes Sparkle** issus du projet
[Sparkle](https://github.com/lowserzeditexe-lab/Sparkle) (multi-sélection de 1 à 4 palettes *Obsidienne*, *Lapis*, *Améthyste* et *Écarlate*,
fondu fixe ou animé uniforme/directionnel sur 8 directions, durée réglable, lignes de contour topographiques animées, réaction au curseur et
ondes au clic, accessibles dans *Paramètres → Apparence* avec un lien direct vers le projet Sparkle). Tout se règle dans les paramètres. Téléchargez `smooth.exe`
depuis la [dernière version](https://github.com/networkchannel/smooth-island/releases/latest), puis essayez-la sans rien changer avec `smooth.exe --try`.

Vous passez par une IA (Claude Code, Codex, Antigravity…) ? Collez-lui [ce prompt](#let-an-ai-install-it) : elle l’installe et répond dans votre langue.

## What Smooth is

The rest of this page comes from Smooth and holds for this version too. Its pictures show the original.

![Dark theme: quick settings, home panel and Start above the bar](docs/images/dark.jpg)

Smooth takes the place of the taskbar, the Start menu, Alt+Tab and the quick settings. It is one native program
written in Rust, drawn by the compositor that Windows itself uses. No browser engine, no background service, no account.

> **State: early.** It runs, and it is careful with your taskbar, but it is young, so expect
> rough edges. `smooth --try` starts it next to the normal taskbar and changes nothing.

## What it does

**The bar** has one island per thing: apps, date and weather, memory, processor, disks, network, AI plan limits, GitHub
activity, screen time, wallpaper. Drag islands and apps to reorder them, or an app onto another to make a group. Icons grow under the pointer, windows show live
previews that can be dragged to where the window should go, a program that wants you turns amber. It appears on every
screen, at the bottom or at the top, and always in the middle, whatever is on it. It can hide by itself, always or only
while a window reaches it: touch the edge of the screen and it comes out from under the pointer, spreading to both
sides.

Hover over a player on the bar to play, pause or skip tracks from its window preview. Smooth shows the controls the
player offers to Windows when it can match the app to a single media session. Turn off *Settings → Home panel → Music*
to hide these controls.

**It answers to the touch.** Icons give way when pressed and hop when they open something, until its window is there. Buttons
light up from the point of the click, islands rise to meet the pointer. There is a calm style without the bounces, and
three speeds.

**The pill** in the middle shows what matters now: the music with a live sound wave, a running timer, the next event, a
notification, a volume change, a microphone or camera in use, a login code to copy. Click it and it becomes the home panel:

- player with seeking, mute and per-app volume, plus a timer and focus mode;
- stash: the last things you copied, and files you dropped on the pill, ready to be dragged out again into any program;
- to-do list, notifications, calendar. “Dentist at 3 pm tomorrow” is enough to add an event.

Drag the volume slider or scroll over it to adjust the player. Click the speaker to mute it. If Smooth cannot match the
player to a single app, the card offers a shortcut to the volume mixer.

**What you copied** opens with <kbd>Win</kbd>+<kbd>V</kbd>: texts, links, colours, files, and pictures you can actually see.
Type to search, arrows to choose, and <kbd>Enter</kbd> puts it right where you were typing. What you use often can be kept for good.

**A screenshot** flies into the pill and waits there for a few seconds. Drag it straight into a chat or a folder, or point at it for a
closer look and draw on it. If you do nothing, it goes away by itself, and is in the list if you need it later.

![The clipboard list and a screenshot in the pill](docs/images/clipboard.jpg)

**Start and search** open with the Windows key: apps, Steam games, settings, files, sums, a few words with a meaning
of their own (`timer 10`, `yt lo-fi`, `gh rust`), and the web. A right click on an app pins it, runs it as administrator, shows where
its file is, or uninstalls it.

**Alt+Tab** shows live windows. Type to filter, press a number to jump, Delete to close.

**AI plan limits** of all your accounts are one small mark on the bar, a ring for each that empties as the plan is used,
quiet until little is left. A click shows how much of every limit is left, when it starts over, and whether it will last at
this pace. The numbers come from what other programs keep on your computer: [T3 Code](https://github.com/pingdotgg/t3code)
(every account you use in it), the Claude app, Claude Code, Codex, or [any file or address of your own](#limits-from-anywhere).

**Agents.** If you let several of them work in T3 Code, the pill can tell you when one is done, has a question or needs your
permission, and a click opens that thread. Off until you switch it on under *Notifications*.

**Quick settings** hold Wi-Fi, Bluetooth, sound output, a volume for every app, brightness (external monitors too), power
mode, colour picker, night light, and the icons other programs keep in the notification area.

![Light theme: weather, home panel and Start](docs/images/light.jpg)

Colours follow the wallpaper. There is a dark and a light theme, keyboard control everywhere, names and values for screen readers,
and no movement when Windows is told to show no animations.

**Languages:** English, Čeština, Deutsch, Español, Français, Italiano, Magyar, Polski, Português, Tiếng Việt, Türkçe, Русский, 日本語,
简体中文, 繁體中文 and 한국어. Smooth follows the display language of Windows, or the one you choose under *Settings → General*. A better word
or another language is [a small change](CONTRIBUTING.md#languages).

| Keys | |
|---|---|
| <kbd>Win</kbd> or <kbd>Ctrl</kbd>+<kbd>Esc</kbd> | Start and search |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | that app on the bar; with <kbd>Shift</kbd> a new window |
| <kbd>Win</kbd>+<kbd>A</kbd> | quick settings |
| <kbd>Win</kbd>+<kbd>N</kbd> | notifications in the home panel |
| <kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>V</kbd> | volume of each app, and where the sound goes |
| <kbd>Win</kbd>+<kbd>B</kbd> | focus the first notification-area icon in quick settings. Use the arrows to choose one and <kbd>Shift</kbd>+<kbd>F10</kbd> or the Menu key to open its menu |
| <kbd>Win</kbd>+<kbd>V</kbd> | what you copied; <kbd>Ctrl</kbd>+<kbd>Enter</kbd> copies it without pasting, <kbd>Ctrl</kbd>+<kbd>P</kbd> keeps it, <kbd>Ctrl</kbd>+<kbd>Tab</kbd> shows only pictures, texts or files |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | windows |
| middle click on an app | new window by default. Turn on *Settings → Bar → Apps → Middle-click to close an app* to close all its windows instead |
| drag a window's preview | move the window there, also to another screen; <kbd>Esc</kbd> puts it back |
| right click | menu; <kbd>Shift</kbd>+right click on a notification-area icon to pin it, unpin it or end its program |

Each of these can be handed back to Windows in the settings.

Turn on *Settings → Bar → Floating panels* to open Start, search, quick settings and other panels above the bar without moving its icons.
If the bar is at the top, panels open below it. Turn the switch off to let the islands expand again.

To show the bar on the main monitor alone, turn off *Settings → Bar → On every screen*. With a bar on every screen, *Open apps* below it chooses
whether each shows all open apps or only those with a window on that screen.

Turn on *Settings → Bar → Islands → Show desktop* for a button in the corner that works like <kbd>Win</kbd>+<kbd>D</kbd>.
Click it to show the desktop and click again to bring your windows back. Drag it along the bar to move it.

To keep a notification-area icon on the bar, open quick settings and choose *Pin icons* beside *In the background*.
You can also use *Settings → Bar → Tray icons*. Pinned icons appear together while their apps are running.
Drag the group to move it. When space runs out, select the count to see the rest in quick settings.

## Your taskbar always comes back

Replacing a part of the system is only acceptable if it can never leave you without one.

- What the taskbar was like is written down **before** it is hidden.
- A second, tiny process waits for the first. When Smooth quits, crashes or is killed, even together with its process tree, that one
  puts the taskbar back. After a crash it also starts Smooth again, unless it had been running for less than a minute.
- No system file is touched, nothing is injected into other programs, no administrator rights are needed.
- If all else fails: `smooth --restore`.

## Getting it

Download `smooth.exe` from the [latest release](https://github.com/networkchannel/smooth-island/releases/latest). It is one file:

```
smooth.exe --try        beside the Windows taskbar, no keys taken
smooth.exe              the real thing
smooth.exe --install    copies it to your programs, with a shortcut
```

The file is not signed, so Windows may warn about it the first time. To build it yourself, get [Rust](https://rustup.rs) and the
Visual Studio C++ build tools, and run `cargo build --release`; the program is then in `target\release`.

### Let an AI install it

Paste this into an assistant that can run commands on your PC, such as Claude Code, Codex or Antigravity:

````text
Install smooth-island on this PC and answer me in my language.
It is a taskbar replacement for Windows 11 x64: https://github.com/networkchannel/smooth-island
It is one ready-made file, smooth.exe. Do not clone the repository, do not install Rust, do not build anything.
Do not use github.com/fursonek/smooth: that is the original, without the Dynamic Island and the liquid glass bar.

1. Check that this is Windows 11 on x64. If not, stop and tell me.
2. Tell me that it takes the place of the Windows taskbar and of the original Smooth, and wait for my yes.
3. Run this in PowerShell, as a normal user, not as administrator:

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$url = 'https://github.com/networkchannel/smooth-island/releases/latest/download'
$dir = Join-Path $env:TEMP 'smooth-island'
New-Item -ItemType Directory -Force $dir | Out-Null
foreach ($f in 'smooth.exe', 'SHA256SUMS.txt') { Invoke-WebRequest "$url/$f" -OutFile "$dir\$f" -UseBasicParsing }
$want = (Get-Content "$dir\SHA256SUMS.txt" -Raw).Trim().Split(' ')[0]
if ((Get-FileHash "$dir\smooth.exe").Hash -ne $want) { throw 'The download is damaged. Do not start it.' }
$p = Start-Process "$dir\smooth.exe" '--install' -PassThru
if (-not $p.WaitForExit(60000)) { throw 'Smooth shows a message on the screen. Read it to me.' }
Start-Sleep 5
$exe = "$env:LOCALAPPDATA\Programs\Smooth\smooth.exe"
Get-Process smooth | Select-Object Id, Path
(Get-FileHash $exe).Hash -eq $want

4. It worked if a process runs from that path and the last line is True. Do not use "Start-Process -Wait": it never comes back,
   as Smooth keeps running.
5. If Windows or an antivirus blocks the file, do not switch any protection off. Tell me what it says and let me decide.
6. If my taskbar is missing afterwards, run: & "$env:LOCALAPPDATA\Programs\Smooth\smooth.exe" --restore
7. At the end tell me: starting Smooth again opens its settings, "Installed apps" in Windows removes it, and to show
   notifications it needs Settings > Privacy & security > Notifications in Windows, which I switch on myself.
````

### Afterwards

`--quit` ends it, and `--uninstall` (or *Installed apps* in Windows) removes it, with everything it added elsewhere. Settings, to-dos and the rest live in
`%LOCALAPPDATA%\Smooth`; `config.toml` can be edited by hand. They are only deleted if you say so.

Needs Windows 11 on x64. So far it has run on one build of Windows, 26300.

`smooth.exe` takes the place of Smooth if you have it: both use the same folders and settings, so only one of them can be installed.

**Updates** come from inside, from the releases of smooth-island and not from those of Smooth. When there is a new version, the island says so and it is installed by
itself at a calm moment: no game, no full screen, no open panel. What arrives is checked against the published checksum first. Smooth is back
within a second or two, with the timer still running, and a notification tells which version it is now; a click shows what is new. If the new
version does not start, the old one takes its place again and that version is not tried again by itself. *Settings → About* has a switch to
install only when you click *Update now*, and one to stop looking. Versions up to 0.6.102 still need that click once.

## What it costs

Measured by the author of Smooth, with the original:

Release build, Ryzen 7 9800X3D, Radeon RX 7900 XTX, Windows 11 build 26300, December 2026:

| | |
|---|---|
| Program file | 4.2 MB, nothing beside it |
| From starting it to seeing the bar | 120–150 ms |
| Private memory, one 1080p screen | 25 MB; 36 MB after Start has shown its apps |
| Private memory, three screens | 37 MB |
| Processor while nothing is touched | 0.4–0.9 % of one core (of sixteen), with the memory, processor and disk islands on |
| The guard process | under 1 MB |

The interface sleeps between events, and the compositor moves things at the refresh rate of each screen without it. Processor
time at rest comes from reading the load for the islands every two seconds, and from the sound wave while music plays.

## Privacy

There is no telemetry and no account. One thing is on from the start, and can be switched off under *Settings → About*: a few times a
day Smooth asks GitHub whether there is a new version. GitHub sees what it sees of every visitor, an address and the name of the program. Everything
else talks to the network only once you switch it on:

| | |
|---|---|
| New versions | nothing about you or your computer, to [GitHub](https://github.com/networkchannel/smooth-island/releases) |
| Weather | what you type to find your town, then its coordinates, to [Open-Meteo](https://open-meteo.com) |
| GitHub activity | your public contributions page, once you enter a user name |
| Calendars | the `.ics` addresses you add |
| AI plan limits | the `https://` addresses you add, if any |

Login codes are found by looking at notifications on your computer, stay there, and are never written to the disk unless you
pin one. The clipboard list, pictures included, is a folder on your computer and nothing else. It can be switched off, and
leaves out what password managers mark as private. AI plan limits come from files T3 Code, the Claude app and Codex keep on
your computer, from the status line of Claude Code if you connect it, and from asking the command lines of Claude Code and Antigravity
(`claude -p /usage`), which use their own sign-in and connection. Each source can be switched off in the settings; Smooth never
signs in anywhere for them. The pictures of people in notifications come from the list of notifications Windows keeps, which
is only read while the home panel, the pill or login codes need it.

## Limits from anywhere

*Settings → AI limits → Something else* takes the path of a JSON file or an `https://` address. Whatever can write this
can put a limit on the bar:

```json
{
  "name": "Budget",
  "windows": [{ "label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200 }]
}
```

`used` is a percentage unless there is an `of`. `resets_at` is a date or Unix seconds, `minutes` is how long the limit runs; both
may be left out. For several accounts, give a list of these, or `{"accounts": [...]}`. The file is read again every few minutes.

## Known limits

- Virtual desktops and Win+Tab stay with Windows.
- Night light toggles directly on Windows builds with a recognised CloudStore format. Search for Night light to adjust its schedule or strength.
- Casting opens the Windows device picker.
- While a program that runs as administrator is in front, Windows keeps its keys from normal programs, so the Windows key and
  Alt+Tab behave as usual there.
- Some parts have only been tested with made-up data, because the computer they were written on does not have the hardware:
  battery, laptop brightness, joining a Wi-Fi network.
- Not tried at all: touch screens, input method editors, games in exclusive full screen, ARM64.

## The code

| | |
|---|---|
| [`crates/motion`](crates/motion) | springs that can be interrupted at any moment |
| [`crates/shapes`](crates/shapes) | colours, palettes from a wallpaper, rectangles |
| [`crates/compose`](crates/compose) | glass, shadows, text and springs on the Windows compositor |
| [`crates/core`](crates/core) | everything decided without asking Windows; fully unit-tested |
| [`crates/platform`](crates/platform) | windows, sound, media, notifications, network, taskbar |
| [`crates/shell`](crates/shell) | the program |

[docs/DESIGN.md](docs/DESIGN.md) explains how it works and why. [CONTRIBUTING.md](CONTRIBUTING.md) says how to change it.
The film and the banner above are code too: see [`film`](film).

## Licence

The program is free software under the [GNU GPL, version 3](LICENSE). `motion`, `shapes` and `compose` can be used in anything, under
MIT or Apache 2.0. Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0.

How to dress the windows of other programs was learnt from [Mica For Everyone](https://github.com/MicaForEveryone/MicaForEveryone), MIT.

Copyright of Smooth: fursonek and the contributors of Smooth. Changes for smooth-island were made in December 2026; the history of this repository shows each of them. Sparkle theme palettes, gradients and topographic contour aesthetics are ported from the [Sparkle](https://github.com/lowserzeditexe-lab/Sparkle) project.

Smooth and smooth-island are independent projects, not affiliated with or endorsed by Microsoft or Apple. Windows is a trademark of Microsoft,
Dynamic Island one of Apple. The logos of Claude and OpenAI, and those of the services that play in a browser, belong to
their owners; most of the latter are drawn from [Simple Icons](https://simpleicons.org) (CC0).
