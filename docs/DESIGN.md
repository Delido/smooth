# How Smooth works

This is the map: what the parts are, which rules hold them together, and the reasons that cannot be read from the code.

## Rules

1. **The taskbar can always be brought back.** Everything that touches it is written so that the program may die on the next line.
2. **Nothing runs when nothing happens.** The program sleeps in `GetMessageW`. There are no frames, no polling for things that can
   announce themselves, and what must be polled (processor load, for example) is polled only while it is on screen.
3. **What moves is moved by the compositor.** The program says where things should end up; Windows' own compositor gets them
   there, on its own thread and at the refresh rate of each screen. A busy program does not make a movement stutter.
4. **What can be decided without Windows is decided in `core`** and has tests.
5. **No guest code in other programs.** No injection, no hooks inside other processes, no changed system files.

## Crates

```
motion   springs; no dependencies            ┐
shapes   colours, palettes, rectangles       ├ MIT or Apache-2.0, usable on their own
compose  glass, text, small moving parts     ┘
core     settings, dates, search, parsers, which button belongs to which window
platform windows, keys, sound, media, network, notifications, taskbar, tray
shell    state, views, input, and the loop that ties them together
```

`compose` knows nothing about the shell, `platform` draws nothing, and `core` has no Windows in it.

## One screen

Each monitor has a pair of windows covering all of it:

- the **showing** window has no redirection bitmap, holds the tree of visuals and lets every click through;
- the **input** window is invisible and has a region cut to the islands and panels, so clicks elsewhere reach whatever is below.

One pair per screen, however many islands there are, is what makes a pill able to grow into a panel without any window being
resized. With *Floating panels* enabled, the same pair draws the panel separately and leaves the islands in place.
Neither window ever takes part in Alt+Tab, Win+Tab or “show desktop”.

Above the painted content come live window pictures from the window manager (`compose/thumbs.rs`).

## Glass

A `Glass` is a backdrop, a tint, a rim, a shadow and content. All of them are tied by expressions to **five numbers in one property
set**: x, y, width, height, corner radius. The springs run on those numbers. The parts cannot drift apart while the shape
changes, because none of them has a size of its own.

Three backdrops: *live* (blurred windows behind, from the host backdrop brush), *wallpaper* (a blurred picture painted once, the
cheapest that still looks like glass) and *solid* (also used when Windows is told to show no transparency).

The live backdrop shows what is behind the *window*, never the glass below in the same window. So a menu, which opens over panels, has a second
blur between backdrop and tint that takes care of those (`Glass::over`).

## Movement

`motion` describes springs by angular frequency and damping, and keeps an exact model of each one that runs. When a movement is
interrupted, the model supplies the position and the velocity at that moment and the next spring starts from there. This avoids asking
the compositor, whose answer would be a frame old.

Measured, because the documentation says otherwise: what the Windows spring animation calls `Period` is `1/ω`, not the time of one
oscillation.

Three things move on layers of their own, so that they never have to know about each other:

- An island sits in a *carrier* (`compose/play.rs`) that takes it over the edge of the screen and back. All islands set out from the pointer: the delay grows
  with the distance to it, and what is close starts smaller and is damped less, so it swings further. That is why the bar looks fullest where the
  pointer is. A carrier that is called back halfway turns around where it is.
- An app icon is two visuals. The outer one glides along the bar and grows under the pointer, by an expression; the inner one is squashed by a click
  and hops.
- The highlight of a button is squeezed, and a round light clipped to the button spreads from the click. It is thrown away afterwards.

To put a moving value somewhere *at once*, start an animation of a millisecond (`glass::put`). Stopping the old one and setting the value looks right
and is wrong now and then: the compositor skips a value it believes to be there already, and does not know where an animation has left it.
For the same reason a spring from a value to the same value is not started at all.

If Windows is set to show no animations, values jump and only short fades remain.

## Painting

A view is a function `fn(&mut Ui)`. It draws itself and, in the same pass, records what it is made of: clickable spots with their action and
accessible name, and things that must move (progress, wave, caret, running text). The record is then used for hit
testing, keyboard focus, hover frames and screen readers. There is no tree of widgets that could disagree with the picture.

Everything that changes has a topic (a bit). A message sets bits, and a surface repaints if it cares about one of them. Long lists are
painted in strips, only near what is visible.

Direct2D draws into composition surfaces. The device is WARP, Windows' software rasteriser: the pictures are small and
rarely change, and on the computer this was written on the driver of a hardware device alone took the program from 31 to 110 MB. The blur, the springs and the blending are done by
the compositor on the graphics card either way. The device can be lost at any time, so everything on it can be rebuilt.

Icons are taken straight from the files they are in. The usual way, `IShellItemImageFactory`, leaves every icon it has touched in a list of the shell's, at
256×256 and for as long as the process lives, which made 48 MB for some 230 apps.
A program with no icon in its file is asked for the one its window shows.

## The loop

```
wait → window procedures write events into a queue → events and messages from
threads change the state and set topics → repaint what cares → publish names
for screen readers → wait
```

A window procedure only writes down what happened. Nothing re-enters the program halfway through a change, which is what makes one
mutable `App` possible without locks.

Four things learned the hard way:

- wait in `GetMessageW` with a timer, not in `MsgWaitForMultipleObjects`: the compositor sends out changes from inside `GetMessageW`;
- `GetMessageW` handles *sent* messages without returning, so an event written down there is followed by a posted one;
- the dispatcher queue controller must live as long as its thread;
- do not touch the compositor in a tick that changes nothing, because every touch makes it draw a frame.

Slow work (files, network, icons, sound, media) lives on other threads and answers with messages.

## Keys

The low-level keyboard hook has a thread to itself and only runs a small state machine (`platform/keys.rs`, tested key by key). If the hook did
not return within the time Windows allows, it would be removed without notice, so nothing else may happen there. The machine also compares
its idea of the held keys with the real one, since key releases disappear behind the lock screen and administrator prompts. And a release always
goes where its press went: if Windows saw Ctrl go down and not come up, it would stay down for every program.

Windows opens its own Start when Win is released and no other key came in between, so a key without a meaning is slipped in. While some games
run, even minimised, Windows takes no keys from other programs. That is tried out at every press of Win. If it fails, Windows never hears
that Win is down, and what it would have done with Win+E and the like is done by the shell (`Key::Native`). In a game only Win on its own and Alt+Tab
are taken, everything else stays with Windows.

Not everything that changes the volume is a key. A gesture on the touchpad goes straight to Explorer, which shows its bubble. When that window
appears and the volume changes at the same moment, the window is hidden and the pill speaks instead (`core/bubble.rs`). One without the other is
somebody else's business: a program that sets the volume by itself, or the brightness, which has the same window.

## Handing on the keyboard

Start needs the keyboard, so its window is the one in front when something is launched from it. Windows lets a program we start take over from there,
but takes that right back at the next key, and the release of Enter is one. A browser that is running already never had it. The new window would then
lie on top without the keyboard. So whoever starts something says so (`App::expect`), and the first window that is new, or that flashes because it may
not come forward, is brought to the front by us. If the keyboard has moved on in the meantime, nothing happens. If no window comes, the keyboard
goes back to where it was before Start.

## What was copied

`core/stash.rs` keeps the list, `shell/clips.rs` does everything with it. Pictures are saved the way they were copied, each in a folder
of its own, so that the file can have a name that says something wherever it is dragged to. The folder is named after the
picture, so the same one is never there twice. There is room for 60 pictures and 150 other things; what is kept for good does not count.

Pasting is a short wait rather than an action. The thing goes on the clipboard, the window from before gets the keyboard back, and Ctrl+V is only
pressed once that window has had it for a moment and *every key is up*. An Enter still held down would repeat in the other window, and in a chat that
sends the message. If the window does not come, or runs as administrator, it stays with copying, and the pill says so.

A picture counts as a screenshot if it comes from a program that takes them, or right after the keys for one. It then flies from
the pointer to its place in the island that speaks (`State::speaker`: the clock, or the pill for those who want one). While the editor of the Snipping Tool is in front, each stroke copies the picture again;
only the last version is worth keeping, so it replaces the one before.

Windows runs a drag in a loop of its own until the button is let go. That loop has a thread for itself (`shell/take.rs`), which borrows the state of the
mouse from ours, or the bar would stand still for as long. Only copying is offered, so no program can take the file out of the list.
The picture on the pointer is ours: Windows draws one only over programs that ask for it, and none on the way there. It leans back from the way it
goes, and a screenshot that nobody took flies back into its island.

## Taskbar

1. `hide` writes the current state of the taskbar to `taskbar.txt`, then sets it to hide itself and hides its windows. While the file
   exists there is something to put back.
2. The guard process waits for the main one to end, for whatever reason, and puts it back. It is started by an intermediate process that ends at once,
   so it does not belong to the process tree of the main one and “End process tree” does not reach it.
   If Explorer is down at that moment, the guard keeps trying for ten minutes.
3. If both die, the next start (or `smooth --restore`) finds the file.
4. If Explorer restarts, it broadcasts `TaskbarCreated`. The new taskbar is hidden again. We broadcast the same for the tray icons, so it only counts when
   the taskbar is another one: to give up our strips for nothing makes the desktop change its height, and some programs move their windows with it.
5. Between two copies of Smooth that change cannot be avoided. So the first one writes down where the windows are, and the next one puts back those
   that have only slid up or down.

Whoever asks Explorer for something waits for its answer. That is what the thread `taskbar` is for: the interface only ever leaves a
request there and goes on, even if Explorer never answers. On the way out it waits two seconds, and leaves the rest to the guard.

The bar reserves its strip as an ordinary app bar, so maximised windows end above it. A bar that hides by itself reserves nothing.
When our tray host forwards an app bar message to Explorer, it re-allocates the shared `APPBARDATA` block for Explorer's process and
copies Explorer's updated rectangle back, so in-process, elevated, and third-party app bars work without spawning helper processes.

## Hiding

What a screen shows of the bar is one of four things (`Side` in `shell/overlay.rs`): all of it, only the island that speaks, only a panel in the middle
of the screen, or nothing. A pure function decides, from whether the bar is unwanted there (a full-screen window, the setting, a window that
reaches it), whether the pointer called it back, whether something of it is open, and whether there is something to say.

- The islands are one row in the middle of the screen. A pill that comes out alone takes the middle itself, and slides to its place in the row
  if the rest of the bar follows.
- With nothing to show, the window is hidden too, so the system can hand the screen to a video or a game directly.
- The input window keeps a thread of two pixels along the edge. Touching it lights up the place at once, and 30 ms later the bar comes out
  from there. It leaves once the pointer is 80 units away.
- What is full screen has the edge to itself, without the thread. A video has buttons down there, and in many games the pointer wanders about
  unseen while the mouse turns the view.
- The space between an island and the edge belongs to the island. The pointer that called the bar is right there, so it already points at something,
  and the edge is easy to hit.
- To notice windows that come close, Smooth listens to the end of every move, and to changes of place only from the thread of the window in
  front: listened to globally, they are reported for everything that moves, the pointer included. A look every two seconds catches the rest.

## Moving windows

A preview dragged out of the bar becomes a card of its own (`Overlay::haul`). It follows the pointer without a spring, on every
screen it touches, so between two screens each shows its part. The outline is where the window will go; no outline means that
letting go changes nothing: over the bar, over the place the preview came from, or on the same screen for a maximised window.

`wins::landing` works that out from the window as it is now, and `wins::move_to` does it. An ordinary window keeps its size,
corrected for the scale of the other screen, and its invisible edges do not count. A maximised one has to be restored first:
Windows keeps it on its screen otherwise. Everything is posted, never sent, so a program that hangs cannot take the bar with it.

The live picture is moved, not registered again, or it would blink with every step of the mouse.

## Notification-area icons

Programs send their icons to the window of class `Shell_TrayWnd`. Smooth has one of the same name in front of Explorer's, reads each request, and
passes it on unchanged, so Explorer stays up to date and takes over without a gap when Smooth ends. The layout of those requests is
not documented by Microsoft; the notes of the [ManagedShell](https://github.com/cairoshell/ManagedShell) project (Apache-2.0) were the source.
The parser accepts any bytes without panicking.

Nobody can read the icons that are already there. Programs send them again when they hear of a new taskbar, some only seconds later, and if Explorer's window
is in front at that moment, they are lost to us. So everybody is asked a second time once ours has stayed in front for a moment, and again when Explorer was in
front later on, but at most every ten minutes.

## Limits and faces

Plan limits are read, never asked for. `core/usage.rs` turns each source into the same accounts: the files T3 Code refreshes in
`~/.t3/caches` (only the limits; the rest of those files is left alone), the sessions Codex writes down, what Claude Code hands to its status
line, the history the Claude app keeps of its percentages (without when they start over; that is taken from another reading if one knows), and files or addresses in a format of our own. The same account from two sources is one account, with the newer numbers. An
account T3 Code has not refreshed for a day longer than the others is a leftover and is not shown. Numbers, bars and rings say what is left, unless the settings ask for what is used.

The agents of T3 Code come from its database, `userdata/statev2.sqlite`. It is opened read-only and only for the length of one query (3 ms on a
database of 1.2 GB), because T3 Code replaces the file when it tidies up, and only after its write-ahead log has changed. The query asks for
titles and states, never for messages. `core/agents.rs` decides what they mean, by the rules T3 Code applies itself. A database this does not
understand is the same as none.

Windows gives other programs the words of a notification but not its picture. That is in the original text, which Windows keeps in
`wpndatabase.db`; it is opened read-only, with the SQLite that comes with Windows, and only when there is a new notification. That there is one shows in the size and
the time of that file and its write-ahead log: asking Windows for the list takes several calls into another process for every notification in it, which with
50 of them was all the work an idle Smooth did (`core/looks.rs`). If reading ever stops working, the icon of the app
is shown instead.

The same text can say where a click leads. An address that anybody can open is opened; what only the sender understands is not guessed at, and the app
comes forward instead. A message never puts a window away, as a click on the icon does.

## Uninstalling

Windows has a list of apps and a list of uninstallers, and nothing that ties one to the other. `core/removal.rs` does, by the name without its
version, the program the entry shows as its icon, and the folder. A folder that holds several entries proves nothing, and two entries that fit equally
well are none. Then, and for everything without an entry, the menu leads to *Installed apps* in the settings of Windows.

Packages are removed by Windows directly, games by Steam, and the rest by their own uninstaller. Quite a few of those ask nothing, so Smooth does, and
names what the entry says: “Git”, not the “Git Bash” that was clicked. As uninstallers copy themselves elsewhere and end at once, the end of the
process means nothing. An app counts as gone when its entry is, and only then do its pins go.

## Programs from package managers

`core/packages.rs` knows for every source what to ask, what the answer means and what installs, updates or removes something. `shell/jobs.rs` runs it, and
`shell/programs.rs` decides when: when the list opens, and every three hours while its island is on the bar, but not during a game. What was said counts for
half an hour. All sources are asked at the same time and each answers when it is ready, so a slow one holds up nobody. Answers go to the end of the list,
or to where that source was before: nothing may move away from under the pointer.

winget prints tables for people, in the language of Windows, and has no other output for `upgrade`, `search` and `list`. `core/winget.rs` reads them by
where the columns are, never by words; the tables of .NET are like that too. Only its source `winget` is used.
For the Store there is its own program, `store.exe`, which answers in JSON and knows many more of its apps than winget does. What both know is only shown for
winget. It cannot remove anything, so Windows removes packages itself and winget the rest. An app is known by the family of its package, as that is all that
is said about installed ones, but it is installed by the id of the product.
What has no known version is not offered. .NET and cargo do not say what is out of date, so the newest version of each tool is looked up. pip only lists what
nothing else depends on: updating the rest by itself breaks what needs it.
Bun, pip and uv have no search and are asked for the exact name. uv does so by pretending to install it, and only from finished packages: anything else could run
code of a stranger while somebody is still typing. Tools of uv that were installed with an upper limit are not offered, as an update would do nothing.
vcpkg compares with the ports in its folder. That is a repository of the user, so Smooth does not update it.

Ids become part of a command, so `Source::sound` lets only plain ones through. PowerShell gets them in a variable of the environment and never in its script.
Things are installed one after the other in each source, without questions (licences count as accepted). Windows itself still asks for administrator rights;
Chocolatey needs them for its folder in `ProgramData`, and only it is started with them.

## Files for other computers

`platform/share.rs` does it, `core/share.rs` says what is sent and which names may be written, `shell/share.rs` decides when. Smooth only listens (port 41531,
UDP to be found and TCP for files) while the island is on the bar, and it is not there by default. Two threads then sleep until something arrives. Others are looked
for only while the panel is open. Only addresses of private networks are answered.

Connections use the Noise protocol (`XX`, from the crate `snow`), so both sides know the key of the other and nobody in between can read along. Whether a key belongs
to the right person is for people to say: both see the same six digits. The side that connects commits itself to a random number before it hears the other's,
so nobody can calculate until the digits match. A key that was accepted for good is kept in `share.json`.

Nothing is written before somebody has agreed. Names lose everything that could lead out of Downloads or is a device, nothing is overwritten, a file is called
`.part` until it is whole, and it is marked as coming from elsewhere, as browsers do, so that Windows is careful with programs.

## The folders of an editor

Visual Studio Code keeps its last folders in a database, since 2026 in `~/.vscode-shared` and before that with its settings. It is opened read-only when
the menu opens, on another thread, and the menu waits 150 ms at most. A folder is opened by its address, so those on other computers work too.

## Updating

`shell/update.rs` does it, `core/release.rs` reads what GitHub says. Smooth looks for a new version 40 seconds after it starts and every six hours, and tells about each
version once. It never installs anything by itself.

A release counts if it is neither a draft nor a preview, its number is higher, and it has a file `smooth.exe` in this repository with a
SHA-256 sum. The sum is the one GitHub works out for every uploaded file, and nothing is run before it matches. It guards against a broken download, not
against somebody who can publish releases here; that would take a signature.

A running program cannot be overwritten, but it can be renamed. So:

1. The download goes next to the program as `smooth.new.exe`, and has to answer `--version` with `Smooth x.y.z`, the version it was announced as.
   A file for another processor, or one that a virus scanner took away, fails here, while nothing has changed yet.
2. The program is renamed to `smooth.old.exe`, the new one to `smooth.exe`.
3. `smooth.old.exe --handover` waits for the running copy to end, starts the new one and watches it for 20 seconds. If it ends badly or has no
   windows by then, the names are changed back, the old version starts, and says what happened.
4. The new copy deletes `smooth.old.exe` once that is over.

So two things have to stay as they are, because older versions rely on them: the name of the file in a release, and the answer to `--version`.

GitHub answers “not found” for a repository that is not public. In that case Smooth asks `gh`, GitHub's own command line tool, if it is installed;
it signs in by itself, and Smooth never sees a token.

## Files

In `%LOCALAPPDATA%\Smooth` (or the folder in `SMOOTH_HOME`):

| | |
|---|---|
| `config.toml` | settings; a wrong value falls back alone, an unreadable file is kept as `config.broken.toml` |
| `todos.json`, `events.json`, `stash.json`, `screen.json` | your data |
| `stash` | the pictures that were copied |
| `habits.json` | how often something was opened from the search, fading over the weeks |
| `addons` | the add-ons of the user |
| `addons-shipped` | those that come with Smooth, written there at the start |
| `share.json` | the key of this computer, and the computers it has exchanged files with |
| `taskbar.txt` | there only while the taskbar is hidden |
| `timer.json` | there only during an update: the timer that was running |
| `update.json` | which version ran last, and which one you have been told about |
| `claude.json` | the last plan limits Claude Code reported |
| `crash.txt` | the last panic, if there was one; it is not sent anywhere |

Every file is written next to the old one and then swapped in, so a power cut leaves either the old or the new version.

## Trying things

- `smooth --try` starts beside the taskbar and takes no keys.
- `smooth --render <view> out.png [light] [pl|ru] [scale=1.5] [wall=picture.jpg]` paints one view with made-up data and no window: `bar`, `home`,
  `month`, `notes`, `day`, `start`, `start-tiles`, `start-addon`, `answer`, `answer-sheet`, `start-text`, `start-picture`, `search`, `clips`, `clips-pictures`, `shot`, `quick`, `wifi`, `sound`, `weather`, `switcher`, `settings-look`, `widget-ai`, `pill-timer`, `update`, `updating`…
- `smooth --render layers <folder> <view>…` takes views apart: the content without the glass, icons on their own, and `layers.json` with where it all goes.
  Views can have a value there, such as `pill-volume:0.4` or `search:timer 10`. Pictures and the film are put together from these.
- `answer` and `answer-sheet` show what an add-on said: `SMOOTH_ANSWER` is a file with `{"addon": "proxmox", "tab": 0, "selected": 1, "answer": {…}}`.
- `SMOOTH_HOME` is the data folder. Two copies with different folders can run at once.
- `SMOOTH_SCREEN=1` uses that monitor only, counted from 0; `1,2` uses both. `SMOOTH_TEST=1` is for automatic checks: the program takes neither the focus nor the clipboard.
- `cargo run -p smooth-platform --example probe -- <part>` prints what the platform layer sees.

## Add-ons

[ADDONS.md](ADDONS.md) says how to write one. An add-on is a program that gets a question as JSON on its standard input and prints an answer; no code
of others runs in Smooth itself. It is started only when its word is in the search, 20 seconds at most, and a new question ends the old one. Settings go through
the standard input because a command line can be read by every other program. Secrets are kept with DPAPI in `config.toml`, never in plain text.
What an answer may do is a short list: open, copy, run, show another list, ask again. It happens only when the user chooses it, and a script can have a question or
some fields put before it. Where the user is within an add-on is kept in `shell/pages.rs`: the tab, the way through the lists, the sheet with the fields. The last
answer of each list is kept in memory, so it is there at once and is replaced when the new one comes. Pictures are loaded with the headers of the add-on, but only
from addresses that begin with its own, so a token goes nowhere else. Words of the scripts are translated; what the user named is not (`Item -Own` tells them apart).

## Questions to an AI

`core/talk.rs` decides what is said and understands what comes back; `shell/talk.rs` starts a program for each question and ends it. Nothing runs in between,
and the conversation is only in memory.

- **Claude** is asked through the unchanged Claude Code (`claude -p`), which has the account; Smooth has no sign-in of its own and may not have one. It is started without
  tools, settings, add-ons and a memory. Even so it puts the contents of a file in the place of an `@name`, whoever wrote that, so an invisible sign
  is put behind every `@`. `ANTHROPIC_API_KEY` is taken away from it, or it would be used in place of the subscription.
- **Ollama** is asked through the `curl.exe` of Windows, because `web.rs` refuses unencrypted addresses. Address, key and question go to its standard input, not on the command line, where any
  program could read them. `/api` is tried first, then `/ollama/api`, which is where Open WebUI passes it on. A changed address forgets the key.
- Its tools are the calendar with the to-dos, and a search in each add-on. Of what an add-on answers it gets the lines and never the deeds, so nothing can be switched or opened by a model, whatever a
  document it found tells it to do.
- Selected text is fetched with Ctrl+Insert: Ctrl+C would end what runs in a terminal when nothing is selected.

## Home Assistant at the clock

What was chosen with Ctrl+K in `ha …` is asked for every 30 seconds (`shell/things.rs`), and only that: one `curl` for all of them over one connection, with the address and token of the add-on. Without a
choice nothing is asked. `core/things.rs` turns states into words and decides what is news: numbers are not, and neither is a thing that was out of reach and came back as it was. Nobody is told
anything while they are away from the computer; the message waits until somebody touches it again, and then says when it was.

## Alt and the mouse

A hook for the mouse sees every movement, up to a thousand a second, so it is there only while the left Alt key is held; the hook for the keyboard says
when. It has a thread of its own and only takes notes; the window is moved from messages, one step at a time. A click without a movement is handed on
to whoever it was meant for. Windows of programs with more rights, and those in full screen, are left alone.

## Left out on purpose

- An assistant that does things: the AI in the search answers, and may look things up if allowed, but it has no way to change or start anything.
- A sign-in of its own at Anthropic or anyone else: questions go through programs that have one.
- Updates that install themselves: a shell should not restart in the middle of something.
- Replacing Win+Tab and virtual desktops: Windows has no public interface for them.

## Games and window layouts

A game counts as over five seconds after it has left the front, so a look at another window does not end the quiet.

A layout (`layouts.json`) knows a window by its program and a hash of its title; the title itself is not written down. Windows with the same title go first,
then the others of that program in the order they are in. A place on a screen that is not there is left out.

The load of the graphics card is that of its busiest engine, as in Task Manager, from the performance counters of Windows. They are open only while something shows it.
