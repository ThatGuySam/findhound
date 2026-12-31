# Everywhere Findhound looks

Every place Findhound reads, what it takes from each and where that stops. This
list follows the code: [sources.py](../sources.py), [background.py](../background.py),
[places.py](../places.py), [locate.py](../locate.py) and
[native/live.py](../native/live.py). When a reader changes, change this list too.

Findhound only reads these. It never changes another app's data, and what it finds
stays in [one file on your computer](reference.md#one-store-per-machine), unless
you approve one of the [two commands that send data](../README.md#your-data).

- **Full** means that nothing needs setting up, and your own messages are searched.
- **Partial** means that something is left out, as the row says.
- **Export** means that you download your history first, then add the file.
- **Opt-in** means that it is off until you name what to read.

## Quick reference

| Place | Coverage | What you can search | How far back |
| --- | --- | --- | --- |
| **Codex** | Full | Title, folder and your messages | Every session on this computer, archived ones too |
| **Claude Code** | Full | Your messages, folder and linked pull requests | Every transcript on this computer |
| **Claude desktop app, Code tab** | Full | The same, with sidebar groups, stars and archived state | Sessions that ran on this computer |
| **T3 Code** | Full | Title, your messages, project, group, tags and pull requests | Every thread that wasn't deleted |
| **OpenCode** | Full | Title and your messages | The newest 2,000 sessions, without archived ones |
| **Antigravity** | Partial | Title and a short preview, not the messages | Every conversation in the app's list |
| **ChatGPT** | Export | Title and both sides of each chat | Up to the day of the export |
| **Claude on the web** | Export | Title and both sides of each chat | Up to the day of the export |
| **Codex Cloud and Claude Code on the web** | Partial | Title, and sometimes the task | Only tasks in a list you supply |
| **Your files** | Partial | Name, path and the start of notes | ~/Code, or the folders you choose |
| **Files your chats made** | Partial | Name, path and the chat's title | Wherever Codex or Claude Code saved them |
| **Projects** | Full | Name, repository and folder | T3, Codex, Claude Code, ChatGPT and Antigravity |
| **Sections** | Full | Name | Codex sections, Claude desktop groups and T3 groups |
| **Sites you deployed** | Partial | Address and project name | Your project folders and deploy output in chats |
| **Claude artifacts** | Partial | Link and the chat it came from | Links that appear in local transcripts |
| **Your devices** | Full | Name | Your Tailscale network |
| **Your other computers** | Opt-in | Most of the above, copied from there | Machines you name, over SSH |
| **What is open now** | Mac apps | Rex tabs, and sessions open in the Claude and Codex apps | This moment |
| **Trace files** | Opt-in | The fields you pick | The JSON, JSONL or NDJSON you add |
| **Cloudflare traces** | Opt-in | Span names and the attributes you pick | The newest 1 to 100 objects |
| **Any text file of old chats** | Opt-in | Up to 20 excerpts that Claude finds | One file up to 48 KB, sent to Anthropic after you approve it |
| **Anything else** | Opt-in | Title, text, link and tags | Rows you [import as JSON](reference.md#refresh-options) |

## Exact locations

An app's own settings win where it has them, so a moved folder is still found.
If every usual place is empty, Findhound looks through your settings folders for a
database with the same conversations.
[More on moved data](reference.md#when-another-app-changes).

| Place | Read from |
| --- | --- |
| Codex | `state_*.sqlite` and its message index in `~/.codex`, `~/.codex/sqlite`, `CODEX_HOME`, `CODEX_SQLITE_HOME` or `sqlite_home` in `config.toml`. Session files when a chat has no indexed messages |
| Codex app | `~/.codex/.codex-global-state.json`, for projects and ChatGPT project names |
| Claude Code | `projects/**/*.jsonl` in `~/.claude`, `~/.config/claude` and `CLAUDE_CONFIG_DIR` |
| Claude desktop app | Session records and sidebar groups in `~/Library/Application Support/Claude` |
| T3 Code | `userdata/state*.sqlite` in `~/.t3*` and `T3CODE_HOME` |
| OpenCode | `opencode*.db` in `~/.local/share/opencode`, or under `XDG_DATA_HOME` or `OPENCODE_DB` |
| Antigravity | `conversation_summaries.db` in `~/.gemini/antigravity*`, and projects in `~/.gemini/config/projects` |
| ChatGPT and Claude exports | The ZIP, folder or `conversations*.json` you give to `findhound config add` |
| Rendered exports | Markdown, `conversations*.json` and `codex.json` in the optional [`archive`](reference.md#overrides) folder |
| Cloud tasks | Launch receipts in the optional [`queue`](reference.md#overrides) folder |
| Files | `~/Code`, `FINDER_ROOTS` or the `folders` override |
| Sites | `wrangler*.toml`, `wrangler*.json`, `wrangler*.jsonc`, `CNAME` and `.vercel/project.json` in those folders, and deploy output in local transcripts |
| Devices | `tailscale status` |
| Open now | Rex's own API, `~/.claude/sessions` and `~/.codex/.codex-global-state.sqlite` |

## File types

| Read | Types |
| --- | --- |
| Name, path and first 2,500 characters | `.md` `.txt` |
| Name and path | `.rs` `.py` `.ts` `.tsx` `.js` `.swift` |
| Name and path | `.pdf` `.html` `.csv` `.docx` `.pptx` `.xlsx` `.ipynb` `.key` `.pages` |
| Name, path and the chat that made it | Any type, when Codex or Claude Code created the file |

## Where it stops

- **Replies.** Only exports include what the AI said. From local apps, Findhound
  searches what you wrote.
- **Long messages.** Each message is cut after 800 to 2,500 characters, depending
  on the app. Exports added with `findhound config add` keep whole messages.
- **Long chats.** A refresh keeps up to 6,000 characters of text per
  conversation, newest first. Background indexing keeps up to 32,000.
- **Many messages.** Codex gives its newest 24 messages in a refresh, or 160 in
  the background. T3 gives 20 and OpenCode 64 text parts.
- **Codex's own reviews.** Automatic guardian reviews are left out, unless you
  refresh with `--all-codex`.
- **Big files.** Markdown, text and code files over 500 KB are left out.
- **Web history.** ChatGPT and claude.ai chats made after your export are missing
  until you add a new one.

## What it leaves alone

- Folders named `private`, `secrets`, `local` or `backups`, and any folder ending
  in `-private`.
- Hidden folders, build folders, dependencies and second Git worktrees.
- File names that suggest a secret, password, token, credential or private key.
- Documents, Desktop and other folders, apart from files your chats made there,
  unless you name them.
- Other people's devices on your Tailscale network.
- Any app that isn't on this list. Ask for one in [an issue](../../../issues).
