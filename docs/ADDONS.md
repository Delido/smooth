# Add-ons

An add-on is a folder with a script. In the search you type its word, a space, and what you are looking for; the script gets that and
answers with lines. Smooth shows them, and does what a line says when it is chosen.

These come with Smooth and are switched off until you want them (*Settings → Add-ons*):

| Word | |
|---|---|
| `ssh` | the computers from `.ssh/config`, `Include` too, opened in a terminal |
| `gh` | your repositories, pull requests and issues on [GitHub](https://github.com). Needs no token if you are signed in with `gh`, the program of GitHub |
| `onedev` | projects, issues, pull requests and builds in [OneDev](https://onedev.io) |
| `ha` | lights, switches, blinds, scenes, scripts and sensors in [Home Assistant](https://www.home-assistant.io). The token is made in your profile there, under *Security → Long-lived access tokens* |
| `pve` | machines and containers in [Proxmox VE](https://www.proxmox.com): console, start, shut down. The token is `user@pam!name=secret`. If Proxmox made its certificate itself, its SHA-256 fingerprint goes into the settings; it is under *Node → Certificates* |
| `trace` | the way to a computer, with the loss and time of every step. Without a name: the router and the internet |
| `paper` | documents in [Paperless-ngx](https://docs.paperless-ngx.com) |
| `book` | pages, chapters and books in [BookStack](https://www.bookstackapp.com) |
| `jelly` | films and series in [Jellyfin](https://jellyfin.org). The key is made under *Dashboard → API keys* |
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
| `run` | the program to start instead of `main.ps1`, with its arguments: `["python", "main.py"]` |
| `[[settings]]` | a field in the settings, as often as needed: `key`, `name`, `hint`, `secret = true` for passwords and tokens, `optional = true` if it works without, and `link`, the page where one gets it. `{server}` in the link is what was typed into the setting with the key `server` |

Secrets are encrypted by Windows for your account on this computer, and are not shown again.

### main.ps1

It runs in Windows PowerShell 5.1, which every Windows has, and finds these things ready:

| | |
|---|---|
| `$query` | what was typed after the word; empty if nothing was |
| `$settings.key` | what is in the settings |
| `Item title sub glyph do` | a line. `do` is a list of what can be done with it; the first is what <kbd>Enter</kbd> does, the others are behind <kbd>Ctrl</kbd>+<kbd>K</kbd> |
| `Open-It what name` | opens an address, a file or a folder |
| `Copy-It text name` | copies |
| `Run-It program arguments name` | starts a program |
| `Again words name` | runs the script once more, with these words in `$act`; `Say 'Done'` then tells how it went |
| `Fetch url headers method body fingerprint` | asks a web service and returns what its JSON says. With a SHA-256 fingerprint only the certificate with that one is taken, which may then be self-made |
| `Address text`, `Encode text`, `Day time` | an address with `https://` and without a slash at the end; text for an address; a time as a day |

`throw 'why'` shows the reason in the search.

### Any other language

With `run` the program gets one JSON object on its standard input:

```json
{ "query": "web", "act": "", "language": "en", "settings": { "server": "https://…", "token": "…" } }
```

and prints one, in UTF-8:

```json
{
  "items": [
    {
      "title": "web01",
      "sub": "Web server",
      "glyph": "server",
      "do": [
        { "name": "Connect", "run": "wt.exe", "args": ["ssh", "web01"] },
        { "name": "Open", "open": "https://web01.example.com" },
        { "name": "Copy the address", "copy": "10.0.0.4" },
        { "name": "Restart", "again": "restart web01" }
      ]
    }
  ],
  "say": ""
}
```

or `{ "error": "why" }`.

A script is only started while its word is in the search, a moment after you stop typing. It has twenty seconds; a new question ends the one before.
