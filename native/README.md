# Recall for macOS

Rune, GPUI and Blood each keep one local `finder palette` child alive while the app is open. The Rust CLI loads the [shared store](../docs/reference.md#one-store-per-machine) and owns keyword matching, ranking, result order and the palette actions. Blood's UI and pipe client are written in Blood. Rune and GPUI share a Rust client. The palette picks up new records within a few seconds, without a relaunch. The browser still offers source filtering and semantic search. The native prototypes show up to 80 ranked keyword matches with up to four actions. They have no global shortcut.

## Build and install

Use the Recall checkout under `~/Library/Application Support/Recall`. Run `./build-macos.sh` here with Xcode, rustup Rust 1.100.1 and a refreshed index, then `./install Rune GPUI Blood`. Both accept a subset of the names, and the build does all three without any. This checks the apps, signs the bundles locally and registers them under the user's Applications folder. Quit and reopen older running instances to pick up updates. GPUI requires the platform's font-kit feature. Without it macOS can render the window but omit all content text.

## Packaged app and releases

`./package.sh 0.1.0` builds `dist/Recall-0.1.0-arm64.dmg`, one app with the Rune
interface, the finder, the helper scripts and Python. People who install it need
nothing else. It needs Xcode, Rust, [uv](https://docs.astral.sh/uv/) and an Apple
silicon Mac. The app's name, ID and lowest macOS version are at the top of that
script.

The packaged app uses the same store as a checkout. It has no build or refresh
step, so it draws its icons and scans for new conversations each time it opens.
Search by meaning is not included.

Share only disk images built by the workflow below. One built on your own Mac
contains your home folder's path.

To publish a version:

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
brew install --cask thatguysam/tap/recall
```

This repository stays private, but the app is public to anyone who finds the tap.
It contains the helper scripts as readable Python, comments included.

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

From this directory, run `RECALL_INSTALLED=1 python3 parity.py` to compare the installed apps against the regular search command, persistent CLI and a temporary loopback web server. Omit RECALL_INSTALLED to test build products. RECALL_CASES accepts newline-separated extra queries. RECALL_TARGET optionally reports the rank of a known catalog key. Keep private queries and keys out of Git and shared logs. Each client sends a line per query and receives a NUL-terminated batch of tab-separated rows. Each row contains a display title, source, three action labels, the key, a fourth label and the four icon names, each followed by a comma. After the icons come the byte ranges of the title that matched, such as `3-7 12-15`. Empty batches are valid.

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

Each action shows the app it opens. The shape around the app icon says where.

| Shape | Opens |
| --- | --- |
| App icon alone | Native app |
| Browser window | Website |
| Terminal with a prompt | CLI session |
| Page with a folded corner | File, with its default app |

`build-macos.sh` runs [icons.swift](icons.swift), which combines the icons of
the apps installed on this Mac with the [shapes](icons/) and saves the result
in local/icons. It is compiled to target/release/recall-apps. No app artwork is stored in Git. Run the build again after
changing a default app. An app that is missing gets a colored letter. Without
local/icons the buttons show text only. [The palette](../src/palette.rs) picks
the icon for each action. Copy ID opens nothing and has no icon.

## What is open now

Results that are open on this Mac start their second line with where, such as
Open in Rex. They come first until you type. [live.py](live.py) checks while the
palette is in use, at most every two seconds, and nothing is stored. The first
search after a pause waits for that check, about half a second and at most 1.5.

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
- The browser version of Recall does not show open items.

Set `RECALL_LIVE=0` to turn the check off. Sample data always leaves it off.

## Inspect without taking focus

These checks use synthetic records. Run from this directory after building. GPUI's snapshot feature enables its test renderer. Use a successful feature build before executing the snapshot binary.

```sh
RECALL_DEMO=1 rune/target/debug/recall-rune --snap rune-demo.png
RECALL_DEMO=1 ./recall-blood --headless-render blood-demo.png --frames 1
RECALL_DEMO=1 RECALL_SNAP=gpui-demo.png cargo run --locked --features snap --manifest-path gpui/Cargo.toml
```

All three offscreen renders showed readable labels and actions. Live title-bar overlap, keyboard input, app switching and destination launches still need interactive verification.

Rune and GPUI also accept `RECALL_QUERY` for a starting search and `RECALL_KEYS`
for key names to press, such as `down down`.


## Mac controls and verification

Use the wheel or trackpad and arrow keys to browse. Click the title for the
first action. Settings chooses the browser and terminal. The defaults are the
system browser and Rex, or Terminal on a Mac without Rex. Recent stores the last 20 distinct queries that led
to a successful launch or copy in preferences.json beside the shared store. A search for a
conversation ID is listed under the conversation's name. An ID that is not in
the catalog, or has no name there, stays as typed. Settings can turn
history off, which keeps saved searches until you clear them. The palette process dispatches only an action index
for the current results. The Blood client stays open on selection. GPUI handles
Command-Q explicitly.

App requests a specific destination. Web uses the selected browser. Terminal
(formerly Resume) reopens a Codex, Claude Code, Antigravity or OpenCode
conversation by ID in the chosen terminal, starting in its original folder or
in the home folder if that is gone. Rex receives an AppleScript `run command`,
because `rex run` outside Rex fails when several sessions are open. A local
session is used when Rex is showing a remote one. macOS asks
once to let Recall control the terminal. Failures show the underlying error.
Launch opens an app without navigating to a session. T3, Antigravity and
OpenCode have it because Recall knows no link to a conversation in those apps.
T3 uses Launch and Copy ID.

App on a Claude Code conversation shows that session in the Claude app, if the app
lists it and it is not archived. It uses `claude://claude.ai/epitaxy/` and the app's
own ID for the session. The app uses this address itself, but Anthropic does not
document it, so an update could break it. Tested with Claude 20.10192.1. Avoid
`claude://resume`, which can import a second copy of the conversation. File
remains available as a fallback. Claude links follow the [documented chat
format](https://support.claude.com/en/articles/14729294-open-claude-desktop-with-a-link).
ChatGPT receives its web URL through macOS Open With.

## Settings page

Settings opens inside the window, from the button or Command-comma. Escape or
Done returns to the search. Arrow keys move and change a choice, and Space
flips a switch or opens More on the browser row.

The lists show only what is on this Mac, last opened first.

- **Browsers.** Any app that registers for both web links and web pages, so new
  browsers need no change here. Apps that call themselves developer tools are
  left out. More picks one that was missed.
- **Terminals.** The ones Recall can control: Rex, Ghostty and Terminal.
- **AI apps.** The ones Recall can read, found by their history, app or command.
  Show reveals the rest, and turning one on keeps it in the list. Each switch
  is background indexing for that app. It starts only when one is turned on.

`recall-apps` finds the browsers and terminals and draws their icons each time
the page opens. The times come from Spotlight and from the history files, stay
on this Mac and are not saved. Without `recall-apps` the page lists a few common
browsers without icons.

[settings.py](settings.py) owns the rows and applies changes. The palette
answers `settings` and `set` with every row as it now stands, so a refused
change shows its real state and a message. To add a setting, add its row there.

To inspect it off-screen, add `RECALL_VIEW=settings` to the demo commands above.
Add `RECALL_QUERY=conference` instead to see a search.
Run `../toolchain/toolchains/v0.0.28/blood test` in `blood` for its key and
click tests. `RECALL_DEMO=1 RECALL_TEST=1 ./recall-blood` also changes a sample
setting and searches again, to check that replies stay in step.

## When Recall needs you

If Recall can't read an app any more and can't fix that itself, a result marked
"Needs you" comes first until you type. Its hover text and Details say what
happened and what to do. It disappears after the next scan that works. See
[when another app changes](../docs/reference.md#when-another-app-changes).

## Conversations whose file is missing

An app can list a conversation after its saved file is moved or deleted. Codex
keeps it in its database, and Recall may still have it in a snapshot from before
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
