# Recall for macOS

Rune, GPUI and Blood each keep one local `finder palette` child alive while the app is open. The Rust CLI loads the [shared store](../docs/reference.md#one-store-per-machine) and owns keyword matching, ranking, result order and the palette actions. Blood's UI and pipe client are written in Blood. Rune and GPUI share a Rust client. The palette picks up new records within a few seconds, without a relaunch. The browser still offers source filtering and semantic search. The native prototypes show up to 80 ranked keyword matches with up to four actions. They have no global shortcut.

## Build and install

Use the Recall checkout under `~/Library/Application Support/Recall`. Run `./build-macos.sh` here with Xcode, rustup Rust 1.100.1 and a refreshed index, then `./install Rune GPUI Blood`. Both accept a subset of the names, and the build does all three without any. This checks the apps, signs the bundles locally and registers them under the user's Applications folder. Quit and reopen older running instances to pick up updates. GPUI requires the platform's font-kit feature. Without it macOS can render the window but omit all content text.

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
in local/icons. No app artwork is stored in Git. Run the build again after
changing a default app. An app that is missing gets a colored letter. Without
local/icons the buttons show text only. [The palette](../src/palette.rs) picks
the icon for each action. Copy ID opens nothing and has no icon.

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
T3 uses Launch and Copy ID. File
remains available as a fallback. Claude links follow the [documented chat
format](https://support.claude.com/en/articles/14729294-open-claude-desktop-with-a-link).
ChatGPT receives its web URL through macOS Open With.

## Settings page

Settings opens inside the window, from the button or Command-comma. Escape or
Done returns to the search. Arrow keys move and change a choice, and Space
flips a switch. Browser and terminal lists show the default, the current choice
and apps found on this Mac. Background indexing has one switch per local prompt
source and starts only when one is turned on.

[settings.py](settings.py) owns the rows and applies changes. The palette
answers `settings` and `set` with every row as it now stands, so a refused
change shows its real state and a message. To add a setting, add its row there.

To inspect it off-screen, add `RECALL_VIEW=settings` to the demo commands above.
Add `RECALL_QUERY=conference` instead to see a search.
Run `../toolchain/toolchains/v0.0.28/blood test` in `blood` for its key and
click tests. `RECALL_DEMO=1 RECALL_TEST=1 ./recall-blood` also changes a sample
setting and searches again, to check that replies stay in step.

## Known problem: Codex threads without a session file

Codex keeps a thread in `~/.codex/state_*.sqlite` after its file under
`~/.codex/sessions` is removed, for example by a disk cleanup. Recall still finds
the thread, but Codex cannot open it and reports "failed to resolve rollout
path". App and Terminal now check for the file,
plain or compressed as `.jsonl.zst`, and say where to restore it. Search results
do not mark these threads yet. Keep session files, or a backup of them, when
cleaning up disk space.
