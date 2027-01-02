# Add-ons

An add-on is a folder with a script. In the search you type its word, a space, and what you are looking for; the script gets that and
answers with lines. Smooth shows them, and does what a line says when it is chosen.

- An add-on may have several lists. They are next to each other below the search; <kbd>Ctrl</kbd>+<kbd>Tab</kbd> or <kbd>←</kbd> <kbd>→</kbd> changes between them. Each can
  be found in the search by its name, and can have a shortcut of its own under *Settings → Shortcuts*.
- Next to the list stands what else is known about the chosen line.
- <kbd>Ctrl</kbd>+<kbd>K</kbd> shows everything that can be done with it. What cannot be taken back is asked about first.
- <kbd>Esc</kbd> leads back out of a list that was opened from a line, and <kbd>Ctrl</kbd>+<kbd>R</kbd> asks once more.

These come with Smooth and are switched off until you want them (*Settings → Add-ons*):

| Word | |
|---|---|
| `ssh` | the computers from `.ssh/config`, `Include` too, opened in a terminal. Comments above a host add to it: `# group: Databases`, `# tags: prod`, `# description: …`, `# web: https://…` |
| `gh` | what waits for you on [GitHub](https://github.com): pull requests, issues, notifications, and what is in your repositories. Write an issue or a comment, close, merge, run a build again. Needs no token if you are signed in with `gh`, the program of GitHub |
| `onedev` | projects, issues, pull requests and builds in [OneDev](https://onedev.io). Write an issue, change its state, run a build again or stop it |
| `ha` | everything in [Home Assistant](https://www.home-assistant.io), by room: brightness and colour, temperature, blinds, music, scenes, sensors, empty batteries, and a sentence for Assist. The token is made in your profile there, under *Security → Long-lived access tokens* |
| `pve` | machines and containers in [Proxmox VE](https://www.proxmox.com) with their load: console, start, shut down, snapshots, backups; the storage and what is in it, the servers, and what was done. The token is `user@pam!name=secret`. If Proxmox made its certificate itself, its SHA-256 fingerprint goes into the settings; it is under *Node → Certificates* |
| `trace` | the way to a computer, with the loss and time of every step. Without a name: the router and the internet |
| `paper` | documents in [Paperless-ngx](https://docs.paperless-ngx.com) with a picture and their text, the inbox, and files from your computer to upload |
| `book` | pages, books and shelves in [BookStack](https://www.bookstackapp.com). Read a page right there, or write a new one |
| `jelly` | films and series in [Jellyfin](https://jellyfin.org), what to continue, what somebody is watching right now, and the tasks of the server. The key is made under *Dashboard → API keys* |
| `raa` | for parents: answers what children ask [RunAsAdmin](https://github.com/Delido/makemeadmin) for, and shows their computers. Takes the `parent_token` of the server |

They are in [`addons`](../addons) and good to copy from.

> An add-on is a program that runs with your rights. Read what you did not write yourself before you switch it on.

If all you want is a page with a search, you need no add-on: *Settings → Start & search → Pages of your own* takes a word and an address,
such as `wiki https://wiki.example.com/search?q={query}`.

## Your own

1. *Settings → Add-ons → Folder for them → Open folder.* Make a folder in it, such as `dice`.
2. Put an `addon.toml` into it:

   ```toml
   name = "Dice"
   word = "dice"
   about = "Throws dice"
   glyph = "bolt"
   ```

3. And a `main.ps1`:

   ```powershell
   $sides = if ($query -match '^\d+$') { [int]$query } else { 6 }
   foreach ($n in 1..5) {
       $r = Get-Random -Minimum 1 -Maximum ($sides + 1)
       Item "$r" "Throw $n" 'bolt' @((Copy-It "$r"))
   }
   ```

4. Open the settings again, switch it on, press <kbd>Win</kbd> and type `dice 20`.

A folder with the name of one that comes with Smooth takes its place.

### addon.toml

| | |
|---|---|
| `name` | what it is called |
| `word` | what is typed first; one word |
| `about` | a sentence for the settings |
| `glyph` | `terminal`, `server`, `code`, `file`, `folder`, `globe`, `link`, `person`, `picture`, `todo`, `book`, `ok`, `bad`, `wait`, `key`, `bolt`, or the number of a glyph in Segoe Fluent Icons, such as `E774` |
| `whole` | `true` if the script always answers with everything it has. Then it is asked once each time the search opens, and Smooth searches in the answer |
| `[[tabs]]` | a list next to others, as often as needed: `name`, `key`, which the script finds in `$page`, `glyph`, and `whole`, if it is another than that of the add-on. The first one is what opens, and needs no key |
| `run` | the program to start instead of `main.ps1`, with its arguments: `["python", "main.py"]` |
| `[[settings]]` | a field in the settings, as often as needed: `key`, `name`, `hint`, `secret = true` for passwords and tokens, `optional = true` if it works without, and `link`, the page where one gets it. `{server}` in the link is what was typed into the setting with the key `server` |

Secrets are encrypted by Windows for your account on this computer, and are not shown again.

### main.ps1

It runs in Windows PowerShell 5.1, which every Windows has, and finds these things ready:

| | |
|---|---|
| `$query` | what was typed after the word; empty if nothing was |
| `$settings.key` | what is in the settings |
| `$page` | the `key` of the list that is open, or the words a `Go-It` was given |
| `Item title sub glyph do` | a line. `do` is a list of what can be done with it; the first is what <kbd>Enter</kbd> does, the others are behind <kbd>Ctrl</kbd>+<kbd>K</kbd> |
| `… -Section -Tag -Tone` | the heading it stands under, a word at its end, and whether that is `good`, `bad`, `wait` or `accent` |
| `… -Picture -Facts -Text` | what stands next to the list while the line is chosen: a file or an address, a list made with `Fact`, and a longer text |
| `Fact name value part`, `Gap` | something that is known about it; with `part`, from 0 to 1, there is a bar below. A line between two facts |
| `Open-It what name` | opens an address, a file or a folder |
| `Copy-It text name` | copies |
| `Run-It program arguments name` | starts a program |
| `Go-It page name` | opens another list: the script is run with these words in `$page` |
| `Again words name` | runs the script once more, with these words in `$act`; `Say 'Done'` then tells how it went, and the list is asked for again |
| `… -Sure question` | asks that before |
| `… -Fields list` | lets the user fill something in before. What was filled in is in `$form.key` |
| `Field key name value options` | a field for that. `options` are what one can choose from, each a value or a pair of a value and its name. `-Optional` if it may stay empty |
| `Pictures address headers` | pictures whose address begins with this one are asked for with these headers, such as a token |
| `Fetch url headers method body fingerprint` | asks a web service and returns what its JSON says. With a SHA-256 fingerprint only the certificate with that one is taken, which may then be self-made |
| `Send-File url headers file name values` | sends a file as a web form does |
| `Address text`, `Encode text`, `Pairs values` | an address with `https://` and without a slash at the end; text for an address; values as a web form sends them |
| `Day time`, `Moment time`, `Long seconds`, `Size bytes`, `Plain html` | a time as a day, or with the hour; `1d 2h`; `1.5 GB`; the text of a page without its tags |

`throw 'why'` shows the reason in the search.

So a list with a closer look, and a question before something is done:

```powershell
if ($act) { Stop-Process -Id $act; Say 'Done'; return }
foreach ($p in Get-Process | Sort-Object WorkingSet64 -Descending | Select-Object -First 30) {
    $facts = (Fact 'Number' $p.Id), (Fact 'Memory' (Size $p.WorkingSet64)), (Fact 'Window' $p.MainWindowTitle)
    Item $p.Name '' 'bolt' @((Copy-It $p.Path 'Copy the path'), (Again $p.Id 'End' 'End it? What is not saved is lost.')) -Tag (Size $p.WorkingSet64) -Facts $facts
}
```

### Any other language

With `run` the program gets one JSON object on its standard input:

```json
{ "query": "web", "page": "", "act": "", "form": null, "language": "en", "settings": { "server": "https://…", "token": "…" } }
```

and prints one, in UTF-8:

```json
{
  "items": [
    {
      "title": "web01",
      "sub": "Web server",
      "glyph": "server",
      "section": "Running",
      "tag": "OK",
      "tone": "good",
      "picture": "https://web01.example.com/preview.png",
      "facts": [{ "name": "Memory", "value": "2 / 4 GB", "part": 0.5 }, { "name": "Since", "value": "3d 4h" }],
      "text": "Updated on Sunday.",
      "do": [
        { "name": "Connect", "run": "wt.exe", "args": ["ssh", "web01"] },
        { "name": "Open", "open": "https://web01.example.com" },
        { "name": "Copy the address", "copy": "10.0.0.4" },
        { "name": "Backups", "page": "backups web01" },
        { "name": "Restart", "again": "restart web01", "sure": "Restart it?" },
        { "name": "Note", "again": "note web01", "fields": [{ "key": "text", "name": "Text" }, { "key": "kind", "name": "Kind", "options": ["a", ["b", "Called B"]] }] }
      ]
    }
  ],
  "pictures": { "base": "https://web01.example.com/", "headers": { "Authorization": "Bearer …" } },
  "say": ""
}
```

or `{ "error": "why" }`. Everything except `title` may be left out.

A script is only started while its word is in the search, a moment after you stop typing. It has twenty seconds; a new question ends the one before.
