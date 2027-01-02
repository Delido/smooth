<h1 align="center">Smooth</h1>
<p align="center">The bar, the Start menu and the search of Windows 11 in one small program. Made of glass, and quick.</p>
<p align="center">
<a href="https://github.com/Delido/smooth/releases/latest"><b>Download</b></a> ·
<a href="CHANGELOG.md">What is new</a> ·
<a href="docs/ADDONS.md">Write an add-on</a> ·
<a href="docs/DESIGN.md">How it works</a>
</p>

![Dark theme: quick settings, the home panel and the search above the bar](docs/images/dark.jpg)

Smooth takes the place of the taskbar, the Start menu, Alt+Tab, the quick settings and the clipboard history, and of a launcher
such as Raycast. It is a single file of about 5 MB, written in Rust and drawn by the compositor that Windows itself uses.
No browser engine, no account, no telemetry.

**Contents:** [Getting it](#getting-it) · [What it does](#what-it-does) · [Keys](#keys) · [Your taskbar always comes back](#your-taskbar-always-comes-back) ·
[Privacy](#privacy) · [What it costs](#what-it-costs) · [Known limits](#known-limits) · [The code](#the-code)

## Getting it

Download `smooth.exe` from the [latest release](https://github.com/Delido/smooth/releases/latest). There is nothing to unpack.

```
smooth.exe --try        a look at it: beside the Windows taskbar, no keys taken
smooth.exe              the real thing
smooth.exe --install    copies it to your programs, with a shortcut
```

It needs Windows 11 on x64, and no administrator rights. The file is not signed, so Windows may warn about it the first time.

**Updates** come from inside. A message at the clock tells you about a new version, a click shows what is new, and *Update now* brings it. If the new
version does not start, the old one takes its place again. Nothing is installed without that click.

**Removing it:** `smooth --quit` ends it. `smooth --uninstall`, or *Installed apps* in Windows, removes it with everything it added elsewhere.
Your settings and to-dos are in `%LOCALAPPDATA%\Smooth` and are only deleted if you say so.

## What it does

### The clock

Everything that matters right now appears next to the time: the music, a running timer, the next event, a notification, a login code to copy,
a screenshot you just took, the volume while you change it. Click it for the home panel, with the player, a timer and focus mode, your
to-do list, notifications, and a calendar that understands “dentist at 3 pm tomorrow”.

**Home Assistant** has a place there too. Choose a temperature, the washing machine or the front door, and its state stands beside the clock, or you get a
message when it changes, or both. Type `ha` and a name in the search, and press <kbd>Ctrl</kbd>+<kbd>K</kbd> on what you want to see.

### Start and search

The Windows key opens one list for everything: apps, Steam games, settings, files, sums, and the web. Next to it you see what is in a result: the
picture, the beginning of the text, the files in the folder. <kbd>Ctrl</kbd>+<kbd>K</kbd> shows what else can be done with it, such as running it as
administrator or giving it a shortcut of its own. If you prefer a menu with tiles, there is one.

Some words do something at once:

| Type | and |
|---|---|
| `timer 10` | a timer runs for ten minutes |
| `awake 2h` | the computer stays awake for two hours |
| `left half`, `right third`, `next screen` | the window in front goes there |
| `yt lo-fi`, `gh rust` | YouTube or GitHub is searched |
| `? why is the sky blue` | an AI answers |

### Ask an AI

![A question and its answer in the search, and below it the clock with two values from Home Assistant](docs/images/ask.jpg)

Begin with a question mark, and the answer is written right there. With a shortcut of your choice it also works on text you selected in any
program: improve, correct, translate, shorten, summarise, explain, and paste the result in its place.

Claude answers through [Claude Code](https://code.claude.com/docs/en/setup) with the account you are signed in with there, or
[Ollama](https://ollama.com) does, on your own computer or server, also behind Open WebUI. If you let it, Ollama looks into your calendar, to-dos and add-ons first. It
is off until you switch it on under *Settings → AI*.

### Add-ons

![Machines of a Proxmox server in the search, with the load of the chosen one next to them](docs/images/addon.jpg)

Type the word of an add-on, a space, and what you are looking for. Most have several lists side by side, show what they know about the chosen line next to it, and
with <kbd>Ctrl</kbd>+<kbd>K</kbd> everything that can be done with it. Each is switched on and set up under *Settings → Add-ons*.

| | |
|---|---|
| Home Assistant | lights with brightness and colour, heating, blinds, music, scenes, sensors and batteries, by room |
| SSH, trace | connect to your computers; follow the way to a server |
| GitHub, OneDev | repositories, pull requests, issues, builds; write an issue, merge, run a build again |
| Proxmox | virtual machines and containers, their load, snapshots and backups; storage and servers |
| Paperless-ngx, BookStack | find documents and pages, clear the inbox, upload a file, write a page |
| Jellyfin | films and series with their posters, what to continue, and who is watching what |
| RunAsAdmin | requests for administrator rights from the children's computers |

They are small PowerShell scripts, and [you can write your own](docs/ADDONS.md). For a page with a search, a word and its address are enough.

### What you copied, and screenshots

![The clipboard list, and a screenshot waiting to be dragged somewhere](docs/images/clipboard.jpg)

<kbd>Win</kbd>+<kbd>V</kbd> shows texts, links, colours, files, and pictures you can actually see. Type to search, and <kbd>Enter</kbd> puts one right where you were
typing. A screenshot waits at the clock for a few seconds: drag it straight into a chat or a folder, draw on it, or ignore it and find it in the list later.

### The bar

One island per thing: apps, the clock, processor, memory and disks, network, GitHub activity, screen time, programs to update. Drag islands and apps to reorder them.
Windows show live previews, which can be dragged to where the window should go. The bar is on every screen or on one, at the bottom or at the top, and can hide by itself.

### Programs

See which programs have a new version, update them, and install or remove others, through winget and other package managers.

### And also

- **Window layouts** remember where your windows are and put them back there. <kbd>Alt</kbd> and the mouse can move and resize windows from anywhere in them.
- **Alt+Tab** shows live windows. Type to filter, press a number to jump.
- **Quick settings** with Wi-Fi, Bluetooth, a volume for every app, brightness of external monitors too, and the icons of the notification area.
- **Sharing files** with other computers in your network.
- **AI plan limits** of your accounts as one small mark on the bar, from Claude, Codex, [T3 Code](https://github.com/pingdotgg/t3code), or
  [anywhere else](#limits-from-anywhere).
- **Games** are left alone: notifications wait until you are done.

![Light theme: weather, the home panel and the search](docs/images/light.jpg)

The colours follow your wallpaper, dark or light, or are those of [Aurora](https://github.com/Delido/app-themes). Everything can be reached with the keyboard and has a name for screen
readers, and nothing moves if Windows is told to show no animations.

It speaks English, Čeština, Deutsch, Español, Français, Italiano, Magyar, Polski, Português, Tiếng Việt, Türkçe, Русский, 日本語, 简体中文, 繁體中文
and 한국어. A better word is [a small change](CONTRIBUTING.md#languages).

## Keys

| | |
|---|---|
| <kbd>Win</kbd> or <kbd>Ctrl</kbd>+<kbd>Esc</kbd> | Start and search |
| <kbd>Win</kbd>+<kbd>V</kbd> | what you copied; <kbd>Ctrl</kbd>+<kbd>Enter</kbd> copies without pasting, <kbd>Ctrl</kbd>+<kbd>P</kbd> keeps it |
| <kbd>Win</kbd>+<kbd>1</kbd>…<kbd>9</kbd> | that app on the bar; with <kbd>Shift</kbd> a new window |
| <kbd>Win</kbd>+<kbd>A</kbd> | quick settings |
| <kbd>Win</kbd>+<kbd>N</kbd> | notifications |
| <kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>V</kbd> | volume of each app, and where the sound goes |
| <kbd>Win</kbd>+<kbd>B</kbd> | the icons of the notification area |
| <kbd>Alt</kbd>+<kbd>Tab</kbd> | windows |
| middle click on an app | a new window, or close it: *Settings → Bar → Apps* |
| right click | a menu, nearly everywhere |

Each of these can be handed back to Windows, and anything the search finds can have a shortcut of its own: *Settings → Shortcuts*.

## Your taskbar always comes back

Replacing a part of the system is only acceptable if it can never leave you without one.

- What the taskbar was like is written down **before** it is hidden.
- A second, tiny process waits for the first. When Smooth quits, crashes or is killed, even together with its process tree, that one
  puts the taskbar back. After a crash it also starts Smooth again, unless it had been running for less than a minute.
- No system file is touched and nothing is injected into other programs.
- If all else fails: `smooth --restore`.

## Privacy

One thing is on from the start and can be switched off under *Settings → About*: a few times a day Smooth asks GitHub whether there is a new version.
Everything else talks to the network only once you switch it on:

| | What goes where |
|---|---|
| New versions | nothing about you or your computer, to [GitHub](https://github.com/Delido/smooth/releases) |
| Weather | what you type to find your town, then its coordinates, to [Open-Meteo](https://open-meteo.com) |
| GitHub activity | your user name, to GitHub |
| Calendars, AI plan limits | a request to the addresses you add |
| Questions to an AI | your question, the conversation so far and the text you selected for it, to Anthropic through Claude Code, or to the Ollama server you entered. If you let Ollama look things up, also what it finds in your calendar, to-dos and add-ons |
| Add-ons | what you type after the word of one that you switched on, to the server you entered for it |
| Home Assistant at the clock | every 30 seconds the names of the devices you chose, to your own Home Assistant |
| Programs | whatever winget and the other package managers ask for |

- What you copied, pictures included, is a folder on your computer and nothing else. What password managers mark as private is left out.
- Login codes are found in notifications on your computer, and never written to the disk unless you pin one.
- AI plan limits come from files that Claude, Codex and T3 Code keep on your computer. Smooth never signs in anywhere for them.
- Tokens and keys are encrypted with your Windows account.
- What you open often is counted in a file on your computer. This and the clipboard list can be switched off.

## What it costs

Measured with version 0.6 in December 2026, release build, Ryzen 7 9800X3D, Radeon RX 7900 XTX, Windows 11 build 26300:

| | |
|---|---|
| From starting it to seeing the bar | 120–150 ms |
| Private memory | 25 MB with one 1080p screen, 37 MB with three |
| Processor while nothing is touched | 0.4–0.9 % of one core, with the processor, memory and disk islands on |
| The guard process | under 1 MB |

## Limits from anywhere

*Settings → AI → Something else* takes the path of a JSON file or an `https://` address. Whatever can write this can put a limit on the bar:

```json
{
  "name": "Budget",
  "windows": [{ "label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200 }]
}
```

`used` is a percentage unless there is an `of`. `resets_at` is a date or Unix seconds, `minutes` is how long the limit runs; both
may be left out. For several accounts, give a list of these, or `{"accounts": [...]}`. The file is read again every few minutes.

## Known limits

- Smooth is young. So far it has run on very few computers, all with Windows 11 build 26300.
- Virtual desktops and <kbd>Win</kbd>+<kbd>Tab</kbd> stay with Windows.
- Night light and casting have no public interface, so those tiles open the page Windows has for them.
- While a program that runs as administrator is in front, Windows keeps its keys from normal programs, so the Windows key and
  Alt+Tab behave as usual there.
- Battery, laptop brightness and joining a Wi-Fi network have only been tested with made-up data.
- Not tried at all: touch screens, input method editors, games in exclusive full screen, ARM64.

## The code

With [Rust](https://rustup.rs) and the Visual Studio C++ build tools, `cargo build --release` puts the program in `target\release`.

| | |
|---|---|
| [`crates/motion`](crates/motion) | springs that can be interrupted at any moment |
| [`crates/shapes`](crates/shapes) | colours, palettes from a wallpaper, rectangles |
| [`crates/compose`](crates/compose) | glass, shadows, text and springs on the Windows compositor |
| [`crates/core`](crates/core) | everything decided without asking Windows; unit-tested |
| [`crates/platform`](crates/platform) | windows, sound, media, notifications, network, taskbar |
| [`crates/shell`](crates/shell) | the program |
| [`addons`](addons) | the add-ons that come with it |

[docs/DESIGN.md](docs/DESIGN.md) explains how it works and why, [CONTRIBUTING.md](CONTRIBUTING.md) how to change it.

## Where it comes from

Smooth was made by [fursonek](https://github.com/fursonek/smooth) and many who helped, and the foundation is theirs. This is a fork with its own releases, changed since
December 2026. Among other things it adds the search as a list, add-ons, questions to an AI, programs from package managers, shortcuts of one's own, and everything at the clock.

The program is free software under the [GNU GPL, version 3](LICENSE). `motion`, `shapes` and `compose` can be used in anything, under
MIT or Apache 2.0. Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0.

Smooth is an independent project, not affiliated with or endorsed by Microsoft. Windows is a trademark of Microsoft.
