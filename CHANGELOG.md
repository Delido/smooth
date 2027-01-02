# Changes

What is under a version here becomes the text of its release, and what the program shows before it updates. So it is written for
those who use Smooth: what they will notice, in plain words.

## 0.20.0

### New

- Add-ons show much more. Next to the list is what is known about the chosen line: a picture, its state, numbers with bars, and text. Lines stand under
  headings and have a coloured word at their end that says how they are.
- An add-on can have several lists side by side. Change between them with Ctrl+Tab or the arrow keys. Each can be found in the search by its name, and can have a
  shortcut of its own.
- Before something is switched off or deleted you are asked, and where something has to be filled in there is a form for it. The search stays open afterwards and
  shows how it is now. Ctrl+R asks once more.
- Proxmox: load of every machine, snapshots, backups, what is in the storage, the servers, and what was done lately.
- Home Assistant: brightness, colour, temperature, position, volume and programmes, sorted by room, with lists for lights, climate, blinds, media, scenes, sensors and
  batteries, and one to tell Assist something in your own words.
- GitHub: what waits for you, notifications, builds, and what is in a repository. Write issues and comments, close, merge, and run a build again.
- OneDev: lists for issues, pull requests, builds and projects. Write an issue, change its state, run a build again or stop it.
- Paperless: a picture and the text of each document, the inbox, similar documents, changing title, sender and date, and uploading a file from your computer.
- BookStack: books, shelves, reading a page in the search, and writing a new one.
- Jellyfin: posters and descriptions, episodes, what to continue, who is watching what, and the tasks of the server.
- RunAsAdmin: what children ask for stands on top, and a program can lose its permission again.

## 0.19.1

### Fixed

- Add-ons reach servers that speak nothing older than TLS 1.3. Until now they said that no secure channel could be created.
- If a server shows another certificate than the one whose fingerprint you entered, the add-on says so.

## 0.19.0

### New

- Home Assistant at the clock: choose a temperature, the washing machine or the front door, and its state stands next to the time, or you get a message when it
  changes, or both. Type `ha` and a name in the search, press Ctrl+K and choose *Show at the clock* or *Tell me when it changes*. What you chose is listed under
  Settings → Add-ons → Home Assistant.
- While you are away from the computer such messages wait for you, and then say when it happened.
- The add-on for Home Assistant also finds text fields, choices and timers.

## 0.18.0

### New

- Ask an AI in Start: type `?` and a question, such as `? why is the sky blue`. The answer appears right there while it is written, and you can ask on. Off until you
  switch it on under Settings → AI.
- Do something with text you selected in any program: improve, correct, translate, shorten, summarise or explain it, or type what you want. The result can be
  pasted in its place. Give *Ask the AI about the selected text* a shortcut under Settings → Shortcuts.
- Claude answers through Claude Code, with the account you are signed in with there, so a subscription is enough. Or Ollama does, on your own computer or server, also behind
  Open WebUI. On *Automatic*, Ollama steps in when Claude cannot answer, for instance because a limit is used up.
- If you allow it, Ollama looks into your calendar, your to-dos and the add-ons that are switched on before it answers. It only reads.

### Changed

- The page *AI limits* in the settings is now called *AI*.

## 0.17.0

### Changed

- There is no pill in the middle any more. Music, a timer, the next appointment, agents, screenshots, notifications, login codes and the volume all appear
  next to the clock, in its island, and what they open grows out of there. If you would rather have the pill, switch off *No pill in the middle*
  (Settings → Home panel). If you already have it there all the time, it stays.

### Fixed

- The pencil on a screenshot did nothing on computers without the Snipping Tool. It now opens the editor of ShareX if that is running, or else the Snipping
  Tool, Paint, or another program for pictures such as GIMP, Paint.NET or Krita. If there is none, Smooth says so.

## 0.16.1

### Changed

- New notifications, login codes and the volume appear next to the clock, in its island, and no longer in one of their own in the middle. That one only comes for
  what stays a while: music, a timer, an appointment, a screenshot. If you have the pill there all the time (Settings → Home panel), it keeps saying them.

## 0.16.0

### New

- Shortcuts of your own, for apps, commands, add-ons, window layouts and places for windows. Settings → Shortcuts has them all; in Start, Ctrl+K on a
  result assigns one. The list in Start shows them.
- Start shows what is in a result while you type: pictures, the beginning of texts, what is in a folder, with size and date.
- The search in Start also finds what you copied, texts and pictures alike, and Enter pastes it.

### Changed

- Add-ons have a page each in the settings, with room for addresses and tokens, a link to where a token is made, a button that checks whether everything is
  right, and a shortcut. The list says which ones still miss something.
- What you copied (Win+V) opens out of the clock, where the rest of it is, and no longer as an island of its own in the middle.

## 0.15.0

### New

- Six more add-ons, under Settings → Add-ons: GitHub (`gh`), Home Assistant (`ha`), Proxmox (`pve`), Jellyfin (`jelly`), the way to a computer with loss and
  time of every step (`trace`), and for parents the requests of their children in RunAsAdmin (`raa`).
- The search finds the folders you last had open in Visual Studio Code.
- `>` and a command in the search runs it in PowerShell, in a window that stays open.

## 0.14.0

### Changed

- The panel behind the clock also has what you copied and your to-dos, next to your notifications. Files can be dropped on the clock to keep them.
- The pill in the middle is only there while it has something to say: music, a timer, a notification, a code or the volume. If you want to see it all the
  time, change that under Settings → Home panel.
- Start opens out of the island with its button, not out of the pill in the middle.
- Processor, graphics card, memory and disk are small rings in one island. A click on it shows all the numbers, with the network, and from there it goes on
  to each of them. Settings → Bar has them apart again.

## 0.13.1

### Changed

- A click on the date and time opens a panel of its own: your notifications in full, and the calendar. It opens above the clock, not in the middle of the bar.
  Win+N opens it too. The panel of the pill stays as it is, with the clipboard, to-dos and music.
- The clock shows how many notifications came since you last looked.

## 0.13.0

### New

- The Windows key opens a list that is made for the keyboard: what you pinned, what you use often, recent files, commands and all apps, and below it what
  Enter does. Ctrl+K shows everything else that can be done with a line. The menu with tiles is still there: Settings → Start & search.
- What you open often moves up in the search. This is only counted on your computer, and can be switched off.
- Add-ons: small scripts that answer in the search. SSH, OneDev, Paperless-ngx and BookStack are included; switch them on under Settings → Add-ons. Then
  `ssh web` finds a computer from your `.ssh/config` and connects to it. You can write your own in PowerShell or any other language. Tokens are kept encrypted.
- Pages of your own: give an address with a search a word, and `wiki backup` opens the right page.
- Keep awake: type `keep awake` or `awake 2h` in the search, or use the switch next to the power plans. An eye on the bar shows that the computer does not sleep.
- Put a window into a half, a third or a quarter of the screen, into the middle or onto the next screen by typing it in the search.
- Hold Alt and drag to move or resize a window from anywhere in it. This is off at first; switch it on under Settings → Shortcuts.
- Texts you keep in the clipboard list are found by the search.

## 0.12.0

### New

- On the computer of a child with [RunAsAdmin](https://github.com/Delido/makemeadmin) (1.9 or later), programs from winget install and update without an
  administrator. Updates go through at once. For something new that needs those rights, the parents get a question on their phone, and Smooth shows
  that it waits for them. What can be installed for one user alone needs no question.

## 0.11.0

### New

- The list of programs knows five more sources: the Microsoft Store, Windows PowerShell 5.1, Bun, uv and vcpkg. As before, only what is on your computer is
  asked, and each can be switched off under Settings → Programs.
- PowerShell 7 and the Windows PowerShell that is part of Windows are now two sources, because each has modules of its own. Until now only one of them was asked.
- Tools you installed with uv in a fixed version stay as they are and are not offered as updates.
- vcpkg compares with your own copy of its ports. Run `git pull` in its folder to hear about newer ones.

## 0.10.0

### New

- The graphics card on the bar: how busy it is and how much of its memory is in use. A click shows the last minutes and which programs use it the most.
  It works with cards of any maker. Switch it on under Settings → Bar → Islands.
- Window layouts: save where your windows are under a name, and put them back there later. Right click on the bar, type the name in the search, or look
  under Settings → General. Programs that are closed are not started.
- While a full-screen game runs, notifications wait, and afterwards the pill says how many there were. Login codes still come. If you want it as before, switch
  it off under Settings → General → Games.

## 0.9.3

### New

- Compact readings, under Settings → Bar → Islands: disk, processor, memory and network show only their numbers and take up much less of the bar. The rest
  is there when you point at them.

### Fixed

- TaskBarHero and similar overlays no longer show up among the open apps whenever the pointer is on them.

## 0.9.2

### Fixed

- TaskBarHero and other windows that let clicks through while the pointer is somewhere else are back in their place after a restart of Smooth, too.
  0.9.1 only managed that when the pointer happened to be on them. It is the version you leave that remembers the places, so this update may still move
  such a window one last time.

## 0.9.1

### Better

- Windows that keep to the edge of the desktop, such as TaskBarHero, no longer jump whenever Smooth asks for tray icons, and are where they were after a restart
  of Smooth.
- Steam and others that take their time get their icon on the bar after a restart of Smooth. The way 0.9.0 tried that did not work for all of them.

## 0.9.0

### New

- The list of programs now knows more than winget: PowerShell modules, Chocolatey, Scoop, npm, pip, .NET tools and cargo. Only what is on your computer
  is asked, and each source can be switched off under Settings → Programs.
- It shows what is installed, too, and can uninstall it. Smooth asks before it does.
- A search looks in all sources at once. What is found first is shown first, and a click on a source shows only what comes from there.
- Updates you do not want can be ignored: right click, or the three dots at the end of the row.

### Better

- Icons of programs that were already running, such as Steam, no longer stay away from the bar when Smooth starts.

## 0.8.1

### New

- You choose how the date looks next to the clock: only the day, in numbers, with the name of the month, or not at all. The weekday and the year can be switched
  on and off, too. All of it is under Settings → General.

## 0.8.0

### New

- Send files to other computers at home, straight from the bar. Switch on "Share files" under Settings → Bar → Islands on each computer, drop files on the
  new island and choose who gets them. Cable or Wi-Fi does not matter, as long as all are in the same network.
- Whoever gets something is asked first, and both screens show the same code. "Always accept" ends the questions for that computer. What arrives is in Downloads.
- Windows asks once whether Smooth may use the network. That has to be allowed on the computer that receives.

## 0.7.1

The first version of this fork.

### New

- Programs can be updated and installed with winget. An island on the bar counts the updates there are, and a click opens the list. Switch it off
  under Settings → Bar → Islands. To install something, type its name there or in Start. Updates run one after the other, and the pill says when one is ready or did not work.
- A right click on Visual Studio Code, on the bar or in Start, lists the last eight folders and workspaces. A click opens one.
- The colours of Aurora in five variants: Ice, Mint, Violet, Ember and Rose. Choose one under Settings → Appearance → Colours.

### Different from the original

- New versions come from github.com/Delido/smooth.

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
