# Reference

How Findhound stores, tags, searches and collects your conversations. Start with
the [README](../README.md).

## One store per machine

The CLI, Blood, Rune, GPUI and the browser server read one SQLite file,
`findhound.sqlite`. The location does not depend on which checkout the binary
was built from.

| System | Folder |
| --- | --- |
| macOS, from Homebrew | `~/Library/Application Support/Findhound` |
| macOS, built from a checkout | `~/Library/Application Support/Findhound Dev` |
| Linux | `~/.local/share/findhound`. `XDG_DATA_HOME` moves both |
| Any, for tests | The folder in `FINDHOUND_HOME` |

[store.py](../store.py) does all the writing and [src/store.rs](../src/store.rs) all
the reading. Preferences, search history, embeddings, approved keys and
evaluation pairs live there too. The embedding model and Python environment
stay in the checkout.

- **Open apps stay current.** Each change raises a version number. Open
  windows and the web server check it every second and swap in the new index
  while the old one keeps answering. The next search uses it.
- **Windows open from a saved index.** `search.index` in the same folder holds
  the search index, ready to use, so a window doesn't load every record first.
  Records that changed since it was written are kept in memory on top of it, and
  after 1,000 changes a new file is written. It can always be deleted. A file
  that is missing, cut off or made by another version is not used: the window
  loads everything once and writes a new one. Changed contents are noticed by a
  checksum just after the window opens, because reading the whole file first
  would take longer than the search. Until then, results can be wrong. It takes about as much room as the
  store and holds the same private text, readable only by you. `findhound index`
  writes it now, `findhound same` checks that it gives the same results, and
  `FINDHOUND_SAVED=0` does without it. See [src/saved.rs](../src/saved.rs).
- **A failed scan does not remove anything.** Every source is replaced in one
  transaction, and only after its scan finishes. If a scan stops, comes back
  empty or cannot read a file or folder, the last good records stay. See
  [when another app changes](#when-another-app-changes).
- **Duplicates merge.** The newest copy of a conversation supplies the title,
  date and links. If a preferred copy is older, its text stays searchable.
  Preference runs from named sources to background batches, cloud launches,
  the local refresh and then other machines.
- **Tags have a place.** Each record holds a `tags` object for project, repo,
  section and status. A copy without tags does not erase another copy's tags.

`findhound store` prints the file in use, its version and the record count, last
good scan and any problem for each source. Each machine keeps its own
store. `./peer HOST` copies records from another machine, and `./refresh` then
repeats that copy.


A network can give a computer another name. The store saves the name that this computer had
first and keeps using it, also for computers added with `./peer`. Records that an earlier
version saved twice, under two names, are joined at the next refresh.

## When another app changes

Findhound reads data that other apps move, rename and restructure without notice.
It never changes that data. [locate.py](../locate.py) finds and opens it, and
[store.py](../store.py) decides what a scan may remove.

| What happened | What Findhound does |
| --- | --- |
| A folder or database moved | Checks the app's own settings and every usual place. If all are empty, it looks through settings folders for a database with the same conversation IDs |
| Several databases | Uses the one with the newest conversation, whatever its name |
| A new layout it knows | Reads the new one, then older conversations that were not copied over |
| One odd message, row or file | Skips it, keeps its old copy and reads the rest |
| Messages are gone but titles remain | Reads the session file instead, or keeps the text it had |
| An app went back to older data | Keeps the newer copy |
| Many conversations vanish at once | Keeps its copies, marked "File missing" or "Findhound's copy only" |
| Nothing works | Keeps everything and shows one result named Findhound, marked "Needs you", with what to do |

At least five conversations and over 30% of a source must vanish together to
count as many. Fewer are treated as deleted by you and leave Findhound too. KEEP in
store.py holds this rule. `findhound store forget` removes the kept copies.

If Findhound can't find an app's folder, the "Needs you" result and Settings in the
Mac apps offer Choose folder. It accepts the app's own folder, one inside it or the
one around it, checks that conversations are there and reads that app again right
away. Elsewhere, name the folder. Both save it in overrides.json.

```sh
findhound config locate codex ~/Work/codex-home
```

The apps are codex, claude-code, t3, opencode and antigravity. CODEX_HOME,
CODEX_SQLITE_HOME, CLAUDE_CONFIG_DIR, T3CODE_HOME, OPENCODE_DB and XDG_DATA_HOME
are followed too, when Findhound can see them. Apps opened from Finder don't get
variables from your shell. The background schedule remembers the ones that were
set when you turned it on.

- A database that no app has open is read without creating files beside it.
- If an app writes to such a database during the read, the read is repeated.
- Codex session files without indexed messages take up to 20 seconds per refresh.
  The background schedule reads the rest.
- `findhound store` lists every problem, and exports whose newest chat is over 30
  days old.

[test_chaos.py](../test_chaos.py) breaks made-up copies of all five apps in 29
ways and fails database calls one at a time. When an app breaks Findhound in a new
way, add that case there first.

## Projects, sections, sites and devices

These are results of their own, beside chats and files. They must match every
word you type, and they stay out of the Recent list. `source:sites` lists one
kind, and `device:server` lists what was copied from one computer. `device:this`
leaves out everything copied from others.

| Result | Where it comes from | Opens |
| --- | --- | --- |
| Projects | T3, Codex, Claude Code, ChatGPT and Antigravity, merged by name | Everything in it, its folder, or ChatGPT |
| Sections | Codex sections, Claude desktop groups and T3 groups, merged by name | Everything in it |
| Sites | Routes in Wrangler files, CNAME files, output of deploy commands in local transcripts, Claude artifact links | The address, and the config file |
| Devices | `tailscale status` for your own devices | SSH in your terminal, or copy the IP |

**Show all** puts a filter such as `project:Shop` in the search box.

- A site is listed because it was configured or deployed. Findhound does not check
  that it is still up. An address on workers.dev, pages.dev, vercel.app or
  netlify.app that a chat only mentions counts when its name matches an app in
  your folders.
- Files that Codex or Claude Code created are listed whatever their type or
  folder, with the chat's title as search text. Names that suggest a secret,
  and folders such as .ssh, .claude and .codex, are skipped. PDF, HTML, CSV and
  Office files under the indexed folders are listed by name.
- ChatGPT project links use the address pattern without the name at the end.
  Claude projects are missing, because no local file holds their names.
- These rows come from the whole scan. If any source fails, new projects,
  sections and sites are added and none are removed.

- Second checkouts of a repository (Git worktrees), sample hosts such as
  your-site.com and sessions in temporary folders are skipped. So are offline
  devices from a numbered set of five or more, such as runner-1 to runner-9.

To add another computer's documents, run `./peer NAME --files` once. Code files
are left out, and `folders` in that computer's own overrides.json applies. It needs
Tailscale, Python there and an SSH login that already works without a prompt.
Leave out `--files` to copy its conversations too. `./refresh` then repeats the
same copy while the computer is awake. Those files open in VS Code over SSH.
The rules live in [places.py](../places.py).

## Tags and filters

Each conversation can carry `project`, `repo`, `section`, `status` and `label`
tags. A row shows them after its date, and any client accepts them in the search
box. Combine filters with words, quote values with spaces and put - in front to
exclude. The browser also has an Add tag menu.

```sh
findhound search status:settled repo:planner
findhound search 'project:"Autumn conference" -status:archived calendar'
```

In a terminal, search lists 10 results, or up to 80 with `--all`. A pipe or
`--json` gets JSON with every field. `--limit` sets the number of results, and
`--fields` prints only the fields you name, one result per line. That suits
agents, and needs no other tool. Options go before the words.

```sh
findhound search --limit 8 --fields source,title,uid,links calendar import
```

Filters match part of a value, and status matches from its start. Every filter
must match. Project, repo, section and label also count as ordinary search words.
Status does not, because words like active are common in prose. A repo is
owner/name from the Git remote, shared by all worktrees. Status is `active`,
`settled`, `snoozed` or `archived`, plus `pinned`. It is left out when the source
does not record it. Only files that a chat created have tags.

| Source | Project | Repo | Section | Status |
| --- | --- | --- | --- | --- |
| T3 | Project | Worktree, project folder, linked pull requests | Group | Settled, snoozed, archived, pinned |
| Codex | Project | Git remote or folder | Sidebar section | Archived, pinned |
| Claude Code | Folder | Folder, linked pull requests | Desktop group | Archived or starred, desktop sessions only |
| ChatGPT exports | Project, when its name is known locally | None | None | Archived, starred |
| Antigravity | Project | Workspace folders | None | None |
| OpenCode | Folder | Folder | None | Active |
| Claude exports | Rendered Markdown with a Project line only | None | None | None |

Claude data exports list projects without saying which chats belong to them.

Chats that a schedule or another agent started carry the label `automatic`. They have no
date, so a search finds them but they stay out of the newest chats, which go by the last
thing you wrote. `-label:automatic` leaves them out of a search.

T3's own tags become labels. Rows passed to `sources.py --import` may include a
`tags` object with the same keys. Tags are a snapshot, so refresh after changing
a status. The rules live in [tags.py](../tags.py) and [src/tags.rs](../src/tags.rs).

## Agent steps

`findhound traces --scan` reads Claude Code and Codex sessions, including the helper
agents they started. Later scans read only new and changed files. Results can
include private excerpts.

| Option | What it does |
| --- | --- |
| WORDS | Every word must appear in the step, or in the session with `--sessions`. Quote a "phrase" |
| `--kind` | `prompt` (a person), `brief` (an agent, script or reminder), `reply`, `call` or `result` |
| `--tool`, `--model`, `--folder` | Part of the name |
| `--source` | `claude` or `codex` |
| `--since`, `--until` | A date, such as 2026-12-31 |
| `--follow-ups N` | Sessions where a person wrote N or more messages after the first |
| `--json` | Every field, for scripts and agents |

Fresh tokens are input read for the first time plus output. Cached input is listed
apart as `cached` in the JSON. A session's own numbers leave out its helper agents,
which `--sessions` and `--show` count separately.

- After the first scan, `findhound search`, the browser page and the apps use the steps too,
  and each refresh reads new sessions. Conversations that hold every word themselves come
  first. Then come up to 40 where one step holds every word, marked with where it was, such
  as "In a tool call". Those that hold only some words are last. A conversation is listed
  once. A helper agent leads to the conversation that started it, and the newest of several
  scripted sessions with the same title stands for the others. In JSON, `found` says where
  the step was and `alike` how many others there are. `FINDHOUND_TRACES=0` leaves steps out. Delete `traces.sqlite` to
  stop reading them.
- The index is `traces.sqlite` in Findhound's data folder. It holds search words, times,
  counts, titles and file positions. Excerpts are read from the original file.
- The first 20,000 characters of a message, 4,000 of a tool call and 1,000 of a
  result are searchable. Thinking is left out.
- Passages that look like they hold a password or key are hidden when shown. Their
  words are still in the index, so treat it like the transcripts themselves.
- A session continued from another can repeat its history, and both are counted.
- Compressed Codex sessions need zstd.

The rules live in [steps.py](../steps.py).

## Configure additional sources

The CLI saves a private snapshot per name in the shared store. The browser
source filter lists each trace bucket separately. Source management is CLI-only.

```sh
findhound config add chatgpt personal ~/Downloads/chatgpt.zip
findhound config add claude work ~/Downloads/claude/conversations.json
findhound config add codex archive ~/.codex/archived_sessions
findhound config add claude-code projects ~/.claude/projects
findhound config add files notes ~/Documents/Notes
findhound config add trace dev ~/traces --id traceId --title name --text request.prompt --text response.text --time timestamp
findhound config list
findhound config sync dev
findhound config remove dev
```

Use trusted inputs. Each export can be a ZIP, a JSON array or a folder
containing conversations*.json shards. Configured exports include both sides
of text chats. Findhound stores up to 6,000 body characters per record, so older
messages in long conversations may be missing. Local agent transcripts index
user prompts only. Zstandard files require zstd. For generic JSON, JSONL or
NDJSON traces, defaults are id, title, text and updated (seconds or ISO dates).
Use dotted field paths for nested values. Repeat --text for multiple fields.
Events with the same ID and different selected content or times remain distinct.

For Cloudflare, supply a trusted Wrangler config with a D1 trace_batches table
and an R2 bucket containing OTLP JSON. Authenticate
Wrangler locally. Only span names, IDs, start times and explicitly selected
string attributes are indexed. Avoid selecting fields containing secrets.

```sh
findhound config add r2 team ./wrangler.jsonc --database my-index --bucket my-archive --limit 5 --attribute service.name
findhound config sync team
```

Add replaces that name. A failed read or empty import keeps the previous
snapshot. An R2 sync replaces the window with the newest 1–100 objects.
Unnamed config sync and refresh skip R2. Removing a name removes its snapshot
only. A duplicate may remain in another source. Embeddings require a separate
embed pass, and cloud upload still requires explicitly approved keys.
The store contains private paths, settings and excerpts.

## Incremental indexing on macOS

While a Mac app is open it runs `background.py auto` at low priority, a few
seconds after launch and then every 15 minutes. That adds conversations that
changed since the last full refresh, except from apps turned off in Settings.

A schedule also covers the time when no app is open. Choose the local histories
to include: codex, claude-code, opencode, t3 or antigravity. The schedule is off
until enabled. Omit any unwanted source. Turning an app off in Settings also
takes it out of the schedule.

```sh
findhound config background run codex --batch 12
findhound config background enable codex claude-code opencode --batch 12
findhound config background status
findhound config background stop
findhound config background clear codex claude-code opencode
```

The per-user LaunchAgent runs at load and every 15 minutes with background
priority. It checks newest records first and reads up to the batch size of
changed or unindexed sessions per source. It keeps up to 2,000 per source,
with up to 32,000 characters of user text per session. Codex reads at most
160 prompts, OpenCode reads 64 text parts, T3 reads 20 prompts and Claude Code
files over 32 MB are read once a day. Antigravity keeps only a title and preview. A source
that fails does not stop the others. The schedule uses local data only. It does not call an agent, pull
cloud history or embed. Stop the schedule before clearing.
Existing base snapshots and vectors have separate lifecycles.

## One-off assisted import

```sh
findhound config assist conference ~/Downloads/notes.txt
```

The first call only previews the destination, size, file and a confirmation
digest. Only repeat with the displayed --send-digest if the entire text is
approved for Anthropic. This sends up to 48 KB of plain text or Markdown to
Claude Code using the user's account and quota. One turn with tools disabled
can extract up to 20 excerpts. Findhound checks each returned title and excerpt
against the original text before indexing. Review the result for context.
This does not log into a website or give an agent ongoing access. The
snapshot is named assisted:NAME in the store. No account import runs on a timer.

## Refresh options

`findhound refresh` reads every local source again. Add `--all-codex` to include
guardian reviews and `--rollouts` for JSONL and Zstandard Codex files.
`FINDER_ROOTS` is a colon-separated list of folders to use instead of ~/Code.
File search covers the names and paths of common code files, and the first
2,500 characters of Markdown and text files under 500 KB. It skips hidden
paths, build folders, folders named private or ending in -private, and file
names that suggest a secret or password.

For history that has no reader yet, pass trusted newline-delimited JSON to
`python3 sources.py --import | python3 store.py ingest import`. Each row needs
source, id and title. Optional fields are updated (Unix seconds), text, url
and tags. The [sample data](../demo/sample.jsonl) uses this format, except
that it gives an age in days in place of updated.

`./peer HOST` reads the same sources on another machine in your Tailscale
network over SSH. It uses your existing SSH trust. Only use machines you own.

## Search by meaning

Run `./setup` once for the local MiniLM model (sentence-transformers/all-MiniLM-L6-v2),
then `findhound embed 1000` to embed the newest records. Repeat in batches.
The browser view then offers Meaning as a search mode. Everything runs on
your CPU, and only embedded records are searched.

Cloud vectors are optional and need your own Cloudflare Vectorize index with
384 dimensions and cosine distance. Put approved record keys, one per line, in
the `approved` file in the store folder, then run `findhound sync`. Only vectors
and opaque keys are uploaded, but embeddings can still convey private
information. Removing a key stops later uploads and does not delete what is
already in the cloud.

## Overrides

An optional `overrides.json` in the store folder holds settings that only fit
your setup.

| Key | Meaning |
| --- | --- |
| `aliases` | Words that dictation gets wrong, each with what was meant, such as `{"acmay": "acme"}` |
| `allow_private` | Folder names ending in -private that may be indexed |
| `leave_out` | Other folder names whose files are never indexed, such as `["contracts"]` |
| `folders` | Folders to index, such as `["~/Code/app", "~/Notes"]`. The default is `["~/Code"]`. FINDER_ROOTS wins for one run |
| `site_folders` | Folders to search for deployed sites, when they differ from `folders` |
| `places` | Folders of apps that moved, set by Choose folder or `findhound config locate` |
| `archive` | A folder of ChatGPT and Claude exports to read on each refresh |
| `queue` | A folder of cloud task launch receipts |
| `vector_index` | Name of your Vectorize index. The default is `findhound-v1` |

## Tests

```sh
cargo test --locked
cargo build --locked --release
python3 -m unittest
```

[native/README.md](../native/README.md) covers checks for the Mac apps.

On a Mac the native apps also list open Rex tabs, mark what is already open and
go there first. See [what is open now](../native/README.md#what-is-open-now).
