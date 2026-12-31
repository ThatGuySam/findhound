"""Project, repo, section and status metadata for a row. Reads local files only."""

from functools import lru_cache
from pathlib import Path
import re

HOME = Path.home()
KEYS = ("project", "repo", "section", "status", "label")


def slug(url):
    """owner/name from a Git remote, without credentials or host."""
    m = re.fullmatch(
        r"(?:(?:https?|ssh|git)://[^/\s]+/|[\w.-]+@[\w.-]+:)(\S+?)(?:\.git)?/?",
        str(url or "").strip(),
    )
    return "/".join(m[1].split("/")[-2:]) if m else ""


def origin(config):
    try:
        text = config.read_text(errors="replace")
    except OSError:
        return ""
    m = re.search(r'\[remote "origin"\][^\[]*?^\s*url\s*=\s*(\S+)', text, re.M)
    return slug(m[1]) if m else ""


@lru_cache(maxsize=None)
def checkout(path):
    """(main checkout, repo) for a folder. Follows worktrees and deleted subfolders."""
    if not path or not str(path).startswith("/"):
        return None, ""
    start = Path(path)
    for folder in [start, *start.parents]:
        # A repository in the home folder holds settings, not every project below it.
        if folder == HOME or folder == Path("/"):
            break
        git = folder / ".git"
        try:
            if git.is_dir():
                return folder, origin(git / "config") or folder.name
            if not git.is_file():
                continue
            text = git.read_text(errors="replace")
            m = re.match(r"gitdir:\s*(.+)", text)
            if not m:
                continue
            data = (folder / m[1].strip()).resolve()
            common = data / "commondir"
            if common.is_file():
                data = (data / common.read_text().strip()).resolve()
            root = data.parent if data.name == ".git" else folder
            return root, origin(data / "config") or root.name
        except OSError:
            continue
    return None, ""


def worktree(path):
    """A second checkout, whose files repeat the first. Submodules are not."""
    try:
        return "/worktrees/" in (Path(path) / ".git").read_text(errors="replace")
    except OSError:
        return False


def repo(path):
    return checkout(path)[1]


# Agents run many one-off sessions here. They are not projects.
SCRATCH = ("/tmp/", "/private/tmp/", "/var/folders/", "/private/var/folders/")


def folder(path):
    """Name of the project folder, shared by all worktrees of a repository."""
    if not path or Path(path) in (HOME, Path("/")):
        return ""
    if f"{path}/".startswith(SCRATCH) or {"scratchpad", "scratch-workspaces"} & set(
        Path(path).parts
    ):
        return ""
    return (checkout(path)[0] or Path(path)).name


def make(project="", repo="", section="", status="", label=""):
    """Drop empty and repeated values. One value is a string, several are a list."""
    found = {}
    for key, value in dict(
        project=project, repo=repo, section=section, status=status, label=label
    ).items():
        items = [value] if isinstance(value, str) else (value or [])
        items = [" ".join(str(v).split())[:80] for v in items if v]
        items = list(dict.fromkeys(v for v in items if v))
        if items:
            found[key] = items[0] if len(items) == 1 else items
    return found


def status(archived=False, settled=False, snoozed=False, pinned=False):
    names = [
        name
        for name, on in [
            ("archived", archived),
            ("settled", settled),
            ("snoozed", snoozed),
        ]
        if on
    ] or ["active"]
    return names + ["pinned"] * bool(pinned)
