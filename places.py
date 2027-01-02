"""Projects, sections, deployed sites and devices, as results of their own.

Projects, sections and sites are gathered while sources.py reads conversations and
folders, then written once at the end, so one result covers every app that uses it.
Reads local files and the local Tailscale status only. No address is contacted.
"""

from collections import Counter
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tomllib
from urllib.parse import urlsplit

import tags as t

KINDS = ("Projects", "Sections", "Sites", "Devices")
UUID = r"[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}"
ARTIFACT = re.compile(
    rf"https://claude\.ai/(?:code/artifact|public/artifacts|artifacts?)/{UUID}"
)
# What the deploy tools print once a site is up. A URL that is only talked about
# is not a deployment, so nothing else counts.
DEPLOYED = re.compile(
    r"Deployed \S+ triggers|Deployment complete!|Deployment alias URL:"
    r"|(?:Production|Aliased):\s|Website URL:|Production URL:"
)
URL = re.compile(r"https://[a-zA-Z0-9.-]+\.[a-z]{2,}(?:/[\w./-]*)?")
CONSOLES = ("dash.cloudflare.com", "vercel.com", "app.netlify.com", "claude.ai")
# Checked on every line of large logs, so few and cheap.
HINTS = (b"s.dev", b".vercel.app", b".netlify.app", b" triggers", b"claude.ai/")
# Hosts that documentation and templates use.
SAMPLE = re.compile(r"(?:^|[.-])(?:example|your|my-?domain|changeme)(?:[.-]|$)")
SKIP = {
    "node_modules",
    "target",
    "build",
    "dist",
    "vendor",
    "private",
}
# Hosts that give every deployed app an address under the app's own name.
HOSTED = re.compile(
    r"https://([a-z0-9-]+)\.(?:[a-z0-9-]+\.workers\.dev|pages\.dev|vercel\.app|netlify\.app)"
)
found = {}
# Names of apps deployed from local folders, and addresses that chats mention.
# A mention becomes a site only when its name is one of those apps.
names = {}
mentions = {}


def reset():
    for store in (found, names, mentions):
        store.clear()


def add(kind, uid, title, updated=0, text=(), links=None, tags=None):
    """Merge what several apps know about one place. The latest activity wins."""
    if not uid or not title:
        return
    row = found.setdefault(
        (kind, uid), dict(title=title, updated=0, text=[], links={}, tags={})
    )
    row["updated"] = max(row["updated"], updated)
    row["text"] += [x for x in text if x and x not in row["text"]]
    for label, value in (links or {}).items():
        row["links"].setdefault(label, value)
    for key, value in (tags or {}).items():
        have = row["tags"].setdefault(key, [])
        have += [
            v for v in ([value] if isinstance(value, str) else value) if v not in have
        ]


def query(key, value):
    """A search that lists what belongs to a place, in the syntax of src/tags.rs."""
    value = value.replace('"', "")
    return f'{key}:"{value}"' if re.search(r"\s", value) else f"{key}:{value}"


def group(kind, name, source, updated=0, repo=(), project=(), links=None):
    name = " ".join(str(name or "").split())[:80]
    key = {"Projects": "project", "Sections": "section"}[kind]
    add(
        kind,
        name.casefold(),
        name,
        updated,
        [source],
        {"Show": query(key, name), **(links or {})},
        t.make(**{"repo": repo, "project": project, key: name}),
    )


def project(name, source, folder="", url="", updated=0):
    links = {}
    if folder and Path(folder).is_dir():
        links["Folder"] = Path(folder).absolute().as_uri()
    if url:
        links["Original"] = url
    group("Projects", name, source, updated, repo=t.repo(folder), links=links)


def conversation(source, updated, tags):
    """Every tagged conversation counts as activity in its project and section."""
    tags = tags or {}
    values = lambda key: (
        [tags[key]] if isinstance(tags.get(key), str) else tags.get(key, [])
    )
    for name in values("project"):
        # A chat can link pull requests elsewhere. Only the first repo is its home.
        group("Projects", name, source, updated, repo=values("repo")[:1])
    for name in values("section"):
        group("Sections", name, source, updated, project=values("project"))


def site(url, updated=0, title="", text=(), config=None, tags=None):
    parts = urlsplit(url)
    host = (parts.hostname or "").lower()
    if parts.scheme != "https" or "." not in host or SAMPLE.search(host):
        return
    # Cloudflare Pages gives each upload an address of its own. Keep the lasting one.
    host = re.sub(r"^[0-9a-f]{8}\.(?=[^.]+\.pages\.dev$)", "", host)
    path = parts.path.rstrip("/")
    name = host + path
    links = {"Original": f"https://{name}" + ("" if path else "/")}
    if config:
        links["File"] = Path(config).absolute().as_uri()
    add("Sites", name, title or name, updated, [name, title, *text], links, tags)
    row = found["Sites", name]
    if title and row["title"] == name:
        row["title"] = title


def scan(line, updated=0):
    """Find deployments and Claude artifacts in one raw line of a transcript."""
    if isinstance(line, bytes):
        # HOSTED, ARTIFACT and URL all require this literal prefix.
        if b"https://" not in line or not any(hint in line for hint in HINTS):
            return []
        line = line.decode(errors="replace")
    # Newlines are escaped inside JSON strings, sometimes twice.
    if "\\" in line:
        line = re.sub(r"\\+[nrt]", "\n", line)
    for m in HOSTED.finditer(line):
        mentions[m[0]] = max(updated, mentions.get(m[0], 0))
    urls = [m[0] for m in ARTIFACT.finditer(line)]
    for m in DEPLOYED.finditer(line):
        for u in URL.finditer(line, m.end(), m.end() + 600):
            if urlsplit(u[0]).hostname not in CONSOLES:
                urls.append(u[0].rstrip("."))
    return urls


def jsonc(text):
    """JSON with comments and trailing commas. Strings are left alone."""
    text = re.sub(
        r'("(?:\\.|[^"\\])*")|//[^\n]*|/\*.*?\*/',
        lambda m: m[1] or " ",
        text,
        flags=re.S,
    )
    text = re.sub(r'("(?:\\.|[^"\\])*")|,(?=\s*[}\]])', lambda m: m[1] or "", text)
    return json.loads(text)


def patterns(config):
    """Every hostname a Wrangler file serves, including named environments."""
    for part in [config, *(config.get("env") or {}).values()]:
        if not isinstance(part, dict):
            continue
        for route in [part.get("route"), *(part.get("routes") or [])]:
            if isinstance(route, dict):
                route = route.get("pattern")
            if isinstance(route, str):
                yield re.sub(r"^https?://", "", route).removesuffix("*").rstrip("/")


def folders(roots, private):
    """Read what the project folders say they deploy to."""
    for root in roots:
        for base, dirs, files in os.walk(root):
            dirs[:] = [
                d
                for d in dirs
                if not d.startswith(".")
                and d not in SKIP
                and not private(Path(base) / d)
                and not t.worktree(Path(base) / d)
            ]
            if (Path(base) / ".vercel/project.json").is_file():
                names_in = Path(base) / ".vercel/project.json"
                try:
                    app(json.loads(names_in.read_bytes()).get("projectName"), base)
                except (OSError, ValueError, AttributeError):
                    pass
            for name in files:
                if re.fullmatch(r"wrangler[\w.-]*\.(toml|jsonc?)|CNAME", name):
                    try:
                        deployed(Path(base) / name)
                    except (OSError, ValueError, AttributeError, TypeError):
                        continue  # One odd config must not hide the others.


def app(name, folder, config=None):
    if name:
        names.setdefault(name.lower(), (str(folder), config))


def match():
    """Turn mentions of known apps into sites. Run after folders()."""
    for url, updated in mentions.items():
        name = HOSTED.match(url)[1]
        if name in names:
            folder, config = names[name]
            site(
                url,
                updated,
                text=[name, Path(folder).name],
                config=config,
                tags=t.make(project=t.folder(folder), repo=t.repo(folder)),
            )


def deployed(path):
    if path.is_symlink():
        return
    text = path.read_text(errors="replace")
    label = path.parent.name
    if path.name == "CNAME":
        urls = (
            [text.strip()] if re.fullmatch(r"[\w.-]+\.[a-z]{2,}", text.strip()) else []
        )
    else:
        config = tomllib.loads(text) if path.suffix == ".toml" else jsonc(text)
        label = config.get("name") or label
        app(label, path.parent, path)
        urls = list(patterns(config))
    for url in dict.fromkeys(urls):
        if "*" not in url and url.removeprefix("www.") not in set(urls) - {url}:
            site(
                "https://" + url,
                int(path.stat().st_mtime),
                text=[label, path.parent.name],
                config=path,
                tags=t.make(
                    project=t.folder(str(path.parent)), repo=t.repo(str(path.parent))
                ),
            )


def tailscale():
    app = "/Applications/Tailscale.app/Contents/MacOS/Tailscale"
    path = shutil.which("tailscale") or (app if Path(app).exists() else None)
    if not path:
        return None
    # The Mac app's binary opens its window unless told to act as a command.
    run = subprocess.run(
        [path, "status", "--json"],
        capture_output=True,
        timeout=20,
        env={**os.environ, "TAILSCALE_BE_CLI": "1"},
    )
    return json.loads(run.stdout) if run.returncode == 0 else None


def device(row):
    return (row.get("DNSName") or row.get("HostName") or "").split(".")[0].lower()


def devices(status, stamp, now):
    """Your own devices. Other people's shared machines are left out."""
    mine = (status.get("Self") or {}).get("UserID")
    # Cloud tools leave behind dozens of machines called something-1, something-2.
    peers = list((status.get("Peer") or {}).values())
    sizes = Counter(re.sub(r"-\d+$", "-", device(p)) for p in peers)
    gone = [
        p
        for p in peers
        if not p.get("Online") and sizes[re.sub(r"-\d+$", "-", device(p))] >= 5
    ]
    for own, row in [
        (True, status.get("Self") or {}),
        *((False, p) for p in peers if p not in gone),
    ]:
        name = device(row)
        if not own and row.get("UserID") != mine and not row.get("Tags"):
            continue
        links = {}
        if ips := row.get("TailscaleIPs"):
            links["IP"] = ips[0]
        if not own and row.get("OS") in ("linux", "macOS", "windows"):
            links["SSH"] = name
        # Tailscale reports the year 1 for a device that is connected now.
        seen = row.get("LastSeen") or ""
        add(
            "Devices",
            name,
            name,
            now if own or row.get("Online") or seen.startswith("0001") else stamp(seen),
            [
                "tailscale",
                row.get("OS"),
                row.get("HostName"),
                row.get("DNSName", "").rstrip("."),
                *(ips or []),
                "this computer" if own else "",
            ],
            links,
        )


def write(emit, kinds):
    for (kind, uid), row in sorted(found.items()):
        if kind in kinds:
            emit(
                kind,
                uid,
                row["title"],
                row["updated"],
                " ".join(map(str, row["text"])),
                links=row["links"],
                tags=t.make(**row["tags"]),
            )
