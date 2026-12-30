<p align="center"><img src="docs/images/icon.png" width="128" alt="Oyen, an orange cat"></p>
<h1 align="center">Oyen Bar</h1>
<p align="center">A taskbar for Windows 11 and 10 with two cats living on it, and your Claude and Codex limits always in sight.</p>
<p align="center"><a href="https://github.com/AmiinRosyid1998/Oyen-Bar/releases/latest">Download</a> · <a href="CHANGELOG.md">What is new</a> · <a href="#bahasa-indonesia">Bahasa Indonesia</a></p>

![Oyen and Mochi](docs/images/cats.png)

Oyen Bar takes the place of the taskbar, the Start menu, Alt+Tab and the quick settings. It is one native program written in
Rust. No browser engine, no background service, no account.

**It is a modified version of [Smooth](https://github.com/fursonek/smooth) 0.6.0 by fursonek and its contributors**, changed in
December 2026 and published under the same licence. What was added: the cats, the usage of Claude and Codex with the time left, a
notification that grows from the top of the screen, and a light shadow. It is not connected with the Smooth project; please
report problems with Oyen Bar here, not there.

> **State: early.** It is careful with your taskbar, but expect rough edges. `oyen-bar --try` starts it next to the
> normal taskbar and changes nothing.

## Bahasa Indonesia

Oyen Bar menggantikan taskbar Windows 11 dan 10. Ada dua kucing, Oyen dan Mochi, yang jalan-jalan, main, dan tidur di atasnya, dan
pemakaian Claude serta Codex kamu selalu kelihatan.

1. Unduh `Oyen-Bar-Setup.exe` dari [rilis terbaru](https://github.com/AmiinRosyid1998/Oyen-Bar/releases/latest), buka, lalu pilih *Yes*.
2. Windows mungkin memperingatkan karena berkasnya belum ditandatangani: pilih *More info*, lalu *Run anyway*.
3. Buka *Settings → AI limits* untuk menyambungkan Claude Code dan Codex.
4. Klik kanan pada kucing untuk memberi makan, melempar bola, atau menyalakan laser. Jam istirahat dan jam pulang diatur di *Settings → Oyen & Mochi*. Bahasanya dipilih di *Settings → General*.

Untuk menghapusnya, buka *Installed apps* di Windows. Taskbar asli langsung kembali.

## The cats

Oyen is orange, Mochi is a calico with a pink bow. They walk, jump between the islands, wash, nap and play together. Right-click
one to give them food, throw the ball or switch on a laser pointer, click to greet, stroke to pet, or pick one up and put it elsewhere. They greet you by
the name of your Windows account, which stays on your computer, tell you when an AI limit is nearly used up or back, and wave at you when it
is time for a break or to go home, at the times you choose, as large as almost half of the screen. They speak the language of Oyen Bar. All of it can be changed or switched off under *Settings → Oyen & Mochi*.

## What it does

**The bar** has one island per thing: apps, date and weather, memory, processor, disks, network, AI plan limits, GitHub
activity, screen time, wallpaper. Drag islands and apps to reorder them. Icons grow under the pointer, windows show live
previews that can be dragged to where the window should go, a program that wants you turns amber. It appears on every
screen, at the bottom or at the top, and always in the middle, whatever is on it. It can hide by itself, always or only
while a window reaches it: touch the edge of the screen and it comes out from under the pointer, spreading to both
sides.

Hover over a player on the bar to play, pause or skip tracks from its window preview. Oyen Bar shows the controls the
player offers to Windows when it can match the app to a single media session. Turn off *Settings → Home panel → Music*
to hide these controls.

**It answers to the touch.** Icons give way when pressed and hop when they open something, until its window is there. Buttons
light up from the point of the click, islands rise to meet the pointer. There is a calm style without the bounces, and
three speeds.

**The pill** in the middle shows what matters now: the music with a live sound wave, a running timer, the next event, a
notification, a volume change, a microphone or camera in use, a login code to copy. Click it and it becomes the home panel:

- player with seeking, timer and focus mode;
- stash: the last things you copied, and files you dropped on the pill, ready to be dragged out again into any program;
- to-do list, notifications, calendar. “Dentist at 3 pm tomorrow” is enough to add an event.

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

**Languages:** English, Čeština, Deutsch, Español, Français, Bahasa Indonesia, Italiano, Magyar, Polski, Português, Tiếng Việt, Türkçe, Русский, 日本語,
简体中文, 繁體中文 and 한국어. Oyen Bar follows the display language of Windows, or the one you choose under *Settings → General*. A better word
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
- A second, tiny process waits for the first. When Oyen Bar quits, crashes or is killed, even together with its process tree, that one
  puts the taskbar back. After a crash it also starts Oyen Bar again, unless it had been running for less than a minute.
- No system file is touched, nothing is injected into other programs, no administrator rights are needed.
- If all else fails: `oyen-bar --restore`.

## Getting it

Download `Oyen-Bar-Setup.exe` from the [latest release](https://github.com/AmiinRosyid1998/Oyen-Bar/releases/latest) and open it. It asks once, copies itself to your
programs, and starts with Windows from then on. Without installing, `oyen-bar.exe` runs from any folder:

```
oyen-bar.exe --try        beside the Windows taskbar, no keys taken
oyen-bar.exe              the real thing
oyen-bar.exe --install    copies it to your programs, with a shortcut
```

The file is not signed, so Windows may warn about it the first time. To build it yourself, get [Rust](https://rustup.rs) and the
Visual Studio C++ build tools, and run `cargo build --release`; the program is then in `target\release`.

`--quit` ends it, and `--uninstall` (or *Installed apps* in Windows) removes it, with everything it added elsewhere. Settings, to-dos and the rest live in
`%LOCALAPPDATA%\Oyen Bar`; `config.toml` can be edited by hand. They are only deleted if you say so.

Needs Windows 11, or Windows 10 version 2004 or newer, on x64. It is used on Windows 11
build 26300. For Windows 10 it is tested automatically on Windows Server 2022, which has a similar taskbar; it has not been tried on
Windows 10 itself yet.

**Updates** come from inside. When there is a new version, the pill says so; a click shows what is new, and *Update now* brings
it. Oyen Bar is back within a second or two, with the timer still running. If the new version does not start, the old one takes its place
again. Nothing is installed without that click, and *Settings → About* has a switch to stop looking.

## Privacy

There is no telemetry and no account. One thing is on from the start, and can be switched off under *Settings → About*: a few times a
day Oyen Bar asks GitHub whether there is a new version. GitHub sees what it sees of every visitor, an address and the name of the program. Everything
else talks to the network only once you switch it on:

| | |
|---|---|
| New versions | nothing about you or your computer, to [GitHub](https://github.com/AmiinRosyid1998/Oyen-Bar/releases) |
| Weather | what you type to find your town, then its coordinates, to [Open-Meteo](https://open-meteo.com) |
| GitHub activity | your public contributions page, once you enter a user name |
| Calendars | the `.ics` addresses you add |
| AI plan limits | the `https://` addresses you add, if any; with *Always up to date*, Claude Code and Codex ask their own services |

Login codes are found by looking at notifications on your computer, stay there, and are never written to the disk unless you
pin one. The clipboard list, pictures included, is a folder on your computer and nothing else. It can be switched off, and
leaves out what password managers mark as private. AI plan limits come from files T3 Code, the Claude app and Codex keep on
your computer and from the status line of Claude Code, which you can connect and disconnect in the settings; Oyen Bar never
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
- Night light and casting have no public interface, so those tiles open the page Windows has for them.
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
| [`crates/pet`](crates/pet) | the cats: their model, moods, toys and sounds |
| [`crates/platform`](crates/platform) | windows, sound, media, notifications, network, taskbar |
| [`crates/shell`](crates/shell) | the program |

[docs/DESIGN.md](docs/DESIGN.md) explains how it works and why. [CONTRIBUTING.md](CONTRIBUTING.md) says how to change it.


## Licence

The program is free software under the [GNU GPL, version 3](LICENSE). `motion`, `shapes` and `compose` can be used in anything, under
MIT or Apache 2.0. Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0.

Oyen Bar is a modified version of [Smooth](https://github.com/fursonek/smooth), © the Smooth contributors, GPL-3.0. The changes are
© the Oyen Bar contributors, under the same licence. The model of Oyen and the cat sounds were made for this project.

Oyen Bar is an independent project, not affiliated with or endorsed by Microsoft, Anthropic or OpenAI. Windows is a trademark of Microsoft.
