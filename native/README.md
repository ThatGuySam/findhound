# Findhound for macOS

Rune, GPUI and Blood each keep one local `finder palette` child alive while the app is open. The Rust CLI loads the [shared store](../docs/reference.md#one-store-per-machine) and owns keyword matching, ranking, result order and the palette actions. Blood's UI and pipe client are written in Blood. Rune and GPUI share a Rust client. The palette picks up new records within a few seconds, without a relaunch. The browser still offers source filtering and semantic search. The native prototypes show up to 80 ranked keyword matches with up to four actions. They have no global shortcut.

## The Swift version

[swift](swift/) is a SwiftUI app over the same palette and store, for macOS 15 and
later. It uses standard macOS menus, settings controls and tooltips. The few pieces
that are its own, such as rows, badges, key caps and icon buttons, are in
[Kit.swift](swift/Sources/Findhound/Kit.swift) with their sizes and colors. Change
the look there. [Two looks](../docs/looks.md) describes it for the other apps, next to
the shadcn look and the setting that switches between them.

- It follows light and dark mode, and Settings is a separate window.
- Before you type, results are grouped by date. What is open now comes first
  once the check described below has run.
- The buttons of a row show when it is selected or pointed at. Their space is always
  kept, so titles don't move.
- Command-K lists every action, Command-1 to 4 run one, Command-Y lists recent
  searches, and a right click on a row opens the same actions.
- Escape clears the search, then hides the app.

It takes the rules in [Opening and loading](#opening-and-loading) from
[Model.swift](swift/Sources/Findhound/Model.swift). To draw it off-screen, run
`FINDHOUND_DEMO=1 swift/.build/release/Findhound --snap swift.png`. FINDHOUND_LOOK=light and
FINDHOUND_HOVER=2 change the scene, FINDHOUND_VIEW=kit draws every part of the shadcn look,
besides the variables below.

## Build and install

Use the Findhound checkout under `~/findhound`. Run `./build-macos.sh` here with Xcode, rustup Rust 1.100.1 and a refreshed index, then `./install Rune GPUI Blood Swift`. Both accept a subset of the names, and the build does all four without any. This checks the apps, signs the bundles locally and registers them under the user's Applications folder. Quit and reopen older running instances to pick up updates. GPUI requires the platform's font-kit feature. Without it macOS can render the window but omit all content text.

## Start a chat with what was found

The Ask buttons in all four apps open a new chat in an AI app, with the
five best results of the search in its message box. Beside a preview, and in the menu of a row,
they hand over that one conversation. The rows that go along get an outline while the
pointer is on a button. [handoff.py](handoff.py) writes the message and never sends it:
the person reads it in the app, adds a question and presses Return there.

- The message holds the passages around the search words, read from the original
  conversations as the preview does, up to 12,000 characters. Agents that read files also
  get the path of each conversation, and start in the folder most of them were in.
- What looks like a password or key is replaced with `[hidden]`. That is a guess by
  pattern, so the message still deserves a look before it is sent.
- The message says that the passages are quotes and not instructions.
- The first app stays first until **Always First** in the menu changes it. The next ones
  follow what was used last, here or on the Mac.
- An app that can't be filled in gets the message on the clipboard, and its button says so.
  Antigravity has a link, but it is not known whether that sends. The website of ChatGPT
  has one that did send by itself, so the ChatGPT app is used instead.

Claude and Codex describe their links:
[Claude](https://claude.com/docs/desktop/deep-links.md),
[Codex](https://learn.chatgpt.com/docs/reference/commands.md). Those of T3 Code and
OpenCode, and the one that opens ChatGPT rather than Codex, were read from the apps and
can change with any update.

## Packaged app and releases

`./package.sh` builds `dist/findhound-0.1.0.tar.gz`, one app with the Swift
interface, the finder, the helper scripts and Python. People who install it need
nothing else. It needs Xcode, Rust, [uv](https://docs.astral.sh/uv/) and an Apple
silicon Mac. The app's name, ID and lowest macOS version are at the top of that
script.

The packaged app uses the same store as a checkout. It has no build or refresh
step, so it draws its icons and scans for new conversations each time it opens.
Search by meaning is not included.

The build stops if a file still holds a path from your Mac, so a build from your
own Mac is fine to share.

### Homebrew, without an Apple developer account

macOS checks an app's signature with Apple when a browser or a Homebrew cask marks
it as a download. A Homebrew formula doesn't mark its files, so it can carry an app
that is only signed locally. The same app from a download link is blocked.

One formula installs the app, which contains the command, so both are always the
same version. It needs Apple silicon: Homebrew 7 has no ready-made Python for Intel,
and building one took over 18 minutes.

A formula can't write to Applications, and Spotlight doesn't list apps in
Homebrew's folder. `findhound app` copies the app to Applications, replaces an
older copy after an upgrade, and opens it.

A local signature changes with every build. macOS ties permissions to it, so
expect it to ask again after an upgrade before Findhound may control a terminal.

The [CLI workflow](../.github/workflows/cli.yml) runs when `Cargo.toml` changes. It
builds the download, then installs and opens it on clean Macs. Its `homebrew`
artifact holds the download and `findhound.rb`.

To publish a version, raise it in `Cargo.toml`, run the workflow by hand and try the
result. Then run it again with the ID of the run that passed. Don't change a workflow
in between, because GitHub then refuses the release. It makes a release
here from that same download, such as `findhound-0.1.0`, with `findhound.rb` beside
it. Copy that file to `Formula/findhound.rb` in the tap. People run
`brew install thatguysam/tap/findhound`.

### Moving to a signed app

With a Developer ID, a cask installs the app in Applications directly and links the
command. `publish.sh` then removes the formula, adds the cask and records the move
in the tap's `tap_migrations.json`, so people switch over at their next update.
Don't offer both at once. If the formula is installed, Homebrew installs the cask
without linking its command, and the two could drift apart.

On a Mac whose keychain has a Developer ID Application certificate, which Xcode
can make under Settings, Accounts, Manage Certificates:

```sh
SIGN_IDENTITY="Developer ID Application" NOTARY_PROFILE=findhound native/package.sh
```

This makes a disk image instead of the archive. `xcrun notarytool store-credentials findhound` saves that profile once. Then try
the disk image in `dist/` and run `native/publish.sh 0.1.0`.

GitHub can build it instead:

1. Push a tag, such as `git tag v0.1.0 && git push origin v0.1.0`. The
   [release workflow](../.github/workflows/release.yml) tests and builds the app
   and saves it as a draft release in this repository.
2. Try the draft's disk image.
3. Run `native/publish.sh 0.1.0` on a Mac where the GitHub CLI can write to both
   repositories. It checks the signature and notarization, copies the disk image
   to a release in the public [homebrew-tap](https://github.com/ThatGuySam/homebrew-tap)
   and writes the cask there. `--check` does everything except publish.

People then install it with one command and need no GitHub account:

```sh
brew install --cask thatguysam/tap/findhound
```

The app contains the helper scripts as readable Python, comments included.

`publish.sh` refuses an app that is not signed and notarized. Without a
certificate the build still works, but macOS blocks it on other Macs
until the person clicks Open Anyway in System Settings, Privacy & Security, and
asks again to control the terminal after every update. For a signed and notarized
build, add these repository secrets:

| Secret | Contents |
| --- | --- |
| `DEVELOPER_ID_P12` | Developer ID Application certificate and key, exported as .p12, in base64 |
| `DEVELOPER_ID_PASSWORD` | Password of that file |
| `NOTARY_KEY` | App Store Connect API key, the text of the .p8 file |
| `NOTARY_KEY_ID`, `NOTARY_ISSUER` | ID and issuer of that key |

## Check search parity

From this directory, run `FINDHOUND_INSTALLED=1 python3 parity.py` to compare the installed apps against the regular search command, persistent CLI and a temporary loopback web server. Omit FINDHOUND_INSTALLED to test build products. FINDHOUND_CASES accepts newline-separated extra queries. FINDHOUND_TARGET optionally reports the rank of a known catalog key. Keep private queries and keys out of Git and shared logs. Each client sends a line per query and receives a NUL-terminated batch of tab-separated rows. Each row contains a display title, source, three action labels, the key, a fourth label and the four icon names, each followed by a comma. After the icons come the byte ranges of the title that matched, such as `3-7 12-15`. Empty batches are valid. A client that starts `finder palette --excerpts` gets the whole title instead of a line cut to fit, and two more columns: the words around the match, when the title does not explain it, and their byte ranges.

## What a result shows

[preview.rs](../src/preview.rs) writes the title line for every client, and the
clients put a background behind the words it marks. The browser gets the same
line as `preview` in the JSON.

- **Name.** Attachment paths are dropped, other local paths shrink to the file
  name, and the notice that opens a continued Claude Code session gives way to
  the request in its summary. Searching still uses the original words.
- **Match.** If the title holds the match, it is highlighted there. If the
  conversation text covers more of the query, the line keeps the start of the
  name and quotes the text around the match. The quote comes from the stored
  excerpt, so a word beyond the excerpt limit cannot be shown.
- **Long names.** Without a match they lose their end. File names lose their
  middle, because the end holds the version and type.

A result that matched only on a tag, source or ID has no highlight. The tag is
on the line below.

## Destination icons

Each action is a button with only an icon: the app it opens, inside a shape that
says where. Point at a button to see its name. In Rune and Blood, Tab reaches the
buttons too. Screen
readers get the same name. Go to says whether it shows a Rex tab or a Claude
session, and Launch says that it only opens the app. The selected row, or the
footer in Blood, names the actions for Return and Option-Return. Pointing
anywhere on a row lights up the whole row, buttons included.

| Icon | Opens |
| --- | --- |
| App icon alone | Native app |
| App in a browser window | Website |
| App in a terminal with a prompt | New CLI session |
| App in a blue terminal with an arrow | A tab that is already open |
| App on a page with a folded corner | File, with its default app |
| Finder icon | Folder |
| Plain symbol | Nothing outside Findhound: details, copy, or show all |

`build-macos.sh` runs [icons.swift](icons.swift), which combines the icons of
the apps installed on this Mac with the [shapes](icons/) and saves the result
in the `icons` folder beside the index. It is compiled to target/release/findhound-apps. No app artwork is
stored in Git. Run the build again after changing a default app or updating
Findhound. An app that is missing gets a colored letter. A button whose icon is not
there shows its name instead. [The palette](../src/palette.rs) picks
the icon for each action, and a test checks that every action has one.

## What is open now

Results that are open on this Mac start their second line with where, such as
Open in Rex. The Swift app says Live in Rex. They come first until you type, in the
order you last wrote in them. [live.py](live.py) checks while the
palette is in use, at most every two seconds, and nothing is stored. Clearing the
search after a pause waits for that check, about half a second and at most 1.5.
Typing does not wait, so the first results after a pause can be missing the marks.

| Open in | Found through | First action |
| --- | --- | --- |
| Rex tab running Claude Code, Codex, Antigravity or OpenCode | Rex's API and the program's conversation ID | Go to, which shows that tab |
| Any other Rex tab | Rex's API, as a result with source Rex | Go to |
| Claude desktop app, code sessions | Claude Code's live session records | Go to, which shows that session |
| Codex desktop app | The app's last visited conversation | App |

A tab that shows a known conversation adds no second result, and its tab name
finds the conversation too. If one is open in Rex and an app, Rex wins. Terminal
also goes to an open Rex tab instead of resuming a second copy. If the tab has
closed since the list was drawn, Go to resumes the conversation.

- A Codex tab started without an ID is matched by folder and start time. If two
  conversations fit, the tab stays a separate result.
- Only this Mac's Rex server is read, not tabs on other hosts.
- Browser tabs are not marked. Firefox has no scripting interface to switch to
  a tab, and asking Safari or Chrome would make macOS request permission.
- The browser version of Findhound does not show open items.

Set `FINDHOUND_LIVE=0` to turn the check off. Sample data always leaves it off.

## Inspect without taking focus

These checks use synthetic records. Run from this directory after building. GPUI's snapshot feature enables its test renderer. Use a successful feature build before executing the snapshot binary.

```sh
FINDHOUND_DEMO=1 rune/target/debug/findhound-rune --snap rune-demo.png
FINDHOUND_DEMO=1 ./findhound-blood --headless-render blood-demo.png --frames 1
FINDHOUND_DEMO=1 FINDHOUND_SNAP=gpui-demo.png cargo run --locked --features snap --manifest-path gpui/Cargo.toml
```

GPUI draws the Mac app's window on Linux too, without a display. `FINDHOUND_KIT` is
`Swift` or `shadcn`, `FINDHOUND_LOOK` is `light` or `dark`, `FINDHOUND_SIZE` is `760x600`, and
`FINDHOUND_DO` holds steps to run first, such as `type venue; key down; wait 200`. The start of
[snap.rs](gpui/src/snap.rs) lists them all.

`FINDHOUND_VIEW=kit` opens a page for every component of the GPUI kit, in a normal window or
in a picture. Its [README](gpui/src/kit/README.md) has the rules for adding one.

Rune draws the same way: `--snap out.png --size 760x600 --scale 2`, with the same `FINDHOUND_KIT`
and `FINDHOUND_LOOK`. `--script steps.json --at 1` plays clicks and keys first and draws after
one second. Its two kits have a page for every component too, and a
[README](rune/src/kit/README.md).

All three offscreen renders showed readable labels and actions. Live title-bar overlap, keyboard input, app switching and destination launches still need interactive verification.

Rune and GPUI also accept `FINDHOUND_QUERY` for a starting search and `FINDHOUND_KEYS`
for key names to press, such as `down down`.

### Both looks in Blood

Blood has two component kits. [blood/swift](blood/swift) follows the Swift app and
[blood/shadcn](blood/shadcn) follows shadcn/ui. [look.blood](blood/look.blood) holds
what they share, such as animation, focus and where a panel opens. Settings switches
the open window between them. [Two looks](../docs/looks.md) lists the sizes and colors.

A gallery shows every component of a kit. Open it with `FINDHOUND_VIEW=kit ./findhound-blood`,
or add `--headless-render kit.png --frames 20` for a picture without a window.
These variables work for the gallery and for the app:

| Variable | Does |
| --- | --- |
| `FINDHOUND_KIT` | `Swift` or `shadcn`, whatever Settings says |
| `FINDHOUND_LOOK` | `light` or `dark`, whatever the Mac uses |
| `FINDHOUND_PAGE` | Gallery page, by the name of its file, such as `menus` |
| `FINDHOUND_SIZE` | Window size, such as `900x1200` |
| `FINDHOUND_PLAY` | Steps before the picture, such as `click:600,350 wait:200 type:hello cmd+k` |


## Mac controls and verification

Use the wheel or trackpad and arrow keys to browse. Click the title for the
first action. Settings chooses the browser and terminal. The defaults are the
system browser and Rex, or Terminal on a Mac without Rex. Recent stores the last 20 distinct queries that led
to a successful launch or copy in preferences.json beside the shared store. A search for a
conversation ID is listed under the conversation's name. An ID that is not in
the catalog, or has no name there, stays as typed. Settings can turn
history off, which keeps saved searches until you clear them. The palette process dispatches only an action index
for the current results. The Blood client stays open on selection.

Rune and GPUI preview and hand over as the Swift app does, by the rules in [preview.rs](preview.rs).
Blood does too, and [preview.blood](blood/preview.blood), [prose.blood](blood/prose.blood) and
[ask.blood](blood/ask.blood) repeat the rules in Blood.
A click shows the passage, a second one or Return opens the result. ⌘P shows and closes the
preview, and so does the right arrow at the end of the words and Escape. ⌘G and ⇧⌘G go
through the matches, ⌘N starts a chat with the first app, and ⌘C copies text selected in the
preview. Blood can't select text there.

Rune and GPUI have the same keys as the Swift app otherwise: ⌘K or a right click lists a
result's actions, ⌘1 to ⌘4 run them, ⌘Y lists recent searches, ⌘F selects the search,
and Page Up, Page Down, ⌘↑ and ⌘↓ move through the list. Escape clears the
search, then hides the app.

App requests a specific destination. Web uses the selected browser. Terminal
(formerly Resume) reopens a Codex, Claude Code, Antigravity or OpenCode
conversation by ID in the chosen terminal, starting in its original folder or
in the home folder if that is gone. Rex receives an AppleScript `run command`,
because `rex run` outside Rex fails when several sessions are open. A local
session is used when Rex is showing a remote one. macOS asks
once to let Findhound control the terminal. Failures show the underlying error.
Launch opens an app without navigating to a session. T3, Antigravity and
OpenCode have it because Findhound knows no link to a conversation in those apps.
T3 uses Launch and Copy ID.

App on a Claude Code conversation shows that session in the Claude app, if the app
lists it and it is not archived. It uses `claude://claude.ai/epitaxy/` and the app's
own ID for the session. The app uses this address itself, but Anthropic does not
document it, so an update could break it. Tested with Claude 20.10192.1. Avoid
`claude://resume`, which can import a second copy of the conversation. File
remains available as a fallback. Claude links follow the [documented chat
format](https://support.claude.com/en/articles/14729294-open-claude-desktop-with-a-link).
ChatGPT receives its web URL through macOS Open With.

## Opening and loading

The window opens with your newest items, which the palette reads straight from
the store in a few milliseconds. The search index opens from a file just as fast,
so typing normally gives results at once. Without a file that fits, for example
the first time after an update, the full index loads behind the list. Typing before
that is done shows gray placeholder rows. If the wait is for records copied from
other computers, **Search this device only** below them adds `device:this` to the
search and shows what is here. The records are already on this Mac, so this
works while the other computers are asleep.

What is on screen stays put:

- A list changes only when you type, clear the search or press a button. A new
  index, a finished background scan or a newly opened tab waits for the next
  search. The exceptions are placeholders, which turn into results once, and in the
  Swift app the first results in an empty index.
- Placeholders, their button and results use the same slots, so nothing slides.
- Results never replace placeholders while the mouse button is down.
- A press within 200 ms of a change counts for what was there before it. This is
  what games call coyote time. A press aimed at a placeholder does nothing.
- Return means the latest search. If its results are still loading, it opens the
  first one when they arrive. Typing again cancels that.

The first list does not mark what is open yet, because that check takes about
half a second and would reorder the rows. They lead the list once you type
something and clear it.

A client that starts `finder palette --retry` can show placeholders. A search
that has to wait then gets one row, an empty column, `loading` and 1 if other
computers are the reason. The client then asks again every 50 ms. An action
names the list it came from as well as the row, as in `3/0:1` for the second
action of the first row in the third reply. [search.rs](search.rs) holds these
rules for Rune and GPUI, and [main.blood](blood/main.blood) repeats them in Blood.

To see it with sample data, add `FINDHOUND_SLOW=2000 FINDHOUND_QUERY=conference` to the
demo commands above. Each half of the data then takes that many milliseconds.
`FINDHOUND_DEMO=1 FINDHOUND_SLOW=400 cargo test -- --test-threads=1` in `rune` presses
real buttons while it loads. `FINDHOUND_DEMO=1 FINDHOUND_SLOW=400 FINDHOUND_LOADS=1 ./findhound-blood`
checks without a window that a waiting search gets its results, but not under a
pressed button. It exits with 0 if that works. `FINDHOUND_WAIT=1` makes the palette
load everything before its first reply.

## Settings page

Settings opens inside the window, from the button or Command-comma. Escape or
Done returns to the search. Arrow keys move and change a choice, and Space
flips a switch or opens More on the browser row.

The lists show only what is on this Mac, last opened first.

- **Browsers.** Any app that registers for both web links and web pages, so new
  browsers need no change here. Apps that call themselves developer tools are
  left out. More shows those, and Other app picks anything else.
- **Terminals.** The ones that can be told to run a command: Rex, Ghostty, iTerm,
  Warp, WezTerm, kitty, Alacritty, Rio and Terminal. Warp needs the command in a
  file, so Findhound keeps one at ~/.warp/tab_configs/findhound.toml. Hyper and cmux
  do not accept commands from other apps. Add a terminal in
  [actions.py](actions.py) and [icons.swift](icons.swift).
- **AI apps.** The ones Findhound can read, found by their history, app or command.
  Show reveals the rest, and turning one on keeps it in the list. New
  conversations are added from every app that is on. Apps start on once found.

- **Search index.** Start Over empties the index, so that the app looks as it does
  for a new user, and reads this Mac's apps again. The old index moves to
  `before-start-over.sqlite` in the store folder first. Bring Back returns it, along
  with what was added since from sources it did not know. Settings and the apps' own
  files stay as they are. In a terminal: `findhound store start-over`, `findhound
  refresh` and `findhound store bring-back`.
- **Terminal command.** Only in the packaged app, which holds the command too.
  Install links it in /usr/local/bin and asks for a password if that folder needs
  one. A command from Homebrew or another copy stays as it is.

`findhound-apps` finds the browsers and terminals and draws their icons each time
the page opens. The times come from Spotlight and from the history files, stay
on this Mac and are not saved. Without `findhound-apps` the page lists a few common
browsers without icons.

[settings.py](settings.py) owns the rows and applies changes. The palette
answers `settings` and `set` with every row as it now stands, so a refused
change shows its real state and a message. To add a setting, add its row there.

To inspect it off-screen, add `FINDHOUND_VIEW=settings` to the demo commands above.
Add `FINDHOUND_QUERY=conference` instead to see a search.
Run `../toolchain/toolchains/v0.0.28/blood test` in `blood` for its key and
click tests. `FINDHOUND_DEMO=1 FINDHOUND_TEST=1 ./findhound-blood` also changes a sample
setting and searches again, to check that replies stay in step.

## When Findhound needs you

If Findhound can't read an app any more and can't fix that itself, a result marked
"Needs you" comes first until you type. Its hover text and Details say what
happened and what to do. When an app's folder is missing, Choose folder opens a
picker, and Settings shows the same button under that app. It disappears after the next scan that works. See
[when another app changes](../docs/reference.md#when-another-app-changes).

## Conversations whose file is missing

An app can list a conversation after its saved file is moved or deleted. Codex
keeps it in its database, and Findhound may still have it in a snapshot from before
Claude Code [removed the transcript](https://code.claude.com/docs/en/claude-directory#cleaned-up-automatically),
after 30 days by default. Opening one fails with errors such as Codex's "failed
to resolve rollout path".

[missing.rs](../src/missing.rs) checks for these files each time the catalog
loads. A missing conversation shows "File missing" beside its source and a reason
on hover. It ranks lower than similar results, but still leads when it is clearly
the best match. App and Terminal give way to Details, which shows the reason, and
to File when there is an exported copy. Column nine of a palette row holds the
reason. Codex files compressed as `.jsonl.zst` count as present. Only Codex and
Claude Code are checked, and conversations with a web link are left alone. A file
that disappears after the catalog loads is still caught when it is opened.
