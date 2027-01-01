"""Reopen a conversation in this terminal, in the folder where it started."""

import os
import re
import sys

import store
from native import actions


def find(value):
    """Return the app that holds this conversation, from the shared store."""
    names = list(actions.RESUME)
    marks = ",".join("?" * len(names))
    with store.opened() as db:
        rows = db.execute(
            f"SELECT DISTINCT source FROM records WHERE uid=? AND source IN ({marks})",
            (value, *names),
        ).fetchall()
    return rows[0][0] if rows else None


def main():
    value = sys.argv[1] if len(sys.argv) == 2 else ""
    if not re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9_-]{5,119}", value):
        sys.exit("Usage: findhound resume ID. findhound search shows the ID.")
    source = find(value)
    if not source:
        sys.exit("No conversation with this ID can be resumed in a terminal.")
    try:
        value, folder = actions.session(source, value)
    except (ValueError, OSError) as err:
        sys.exit(str(err))
    command = [*actions.RESUME[source], value]
    os.chdir(folder)
    # The app that opens may run another version of this command, with data of its own.
    for key in ("FINDHOUND_HOME", "RECALL_HOME"):
        os.environ.pop(key, None)
    try:
        os.execvp(command[0], command)
    except FileNotFoundError:
        sys.exit(f"{source} is not installed here. It needs the command {command[0]}.")


if __name__ == "__main__":
    main()
