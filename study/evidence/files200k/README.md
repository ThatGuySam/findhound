# Discovery through SQLite publication

Jobs q33071 and q33072. Run python3 -B study/file_scan.py N LABEL
with the sizes and directories below. One observation per pass in
seconds, in sequence on a busy machine. All corpora used real synthetic
files. Initial data generation is excluded. No explicit cache eviction.

| Records | Full | Unchanged | Three edits | Unchanged again |
|---|---:|---:|---:|---:|
| [1,000](../files1k) | 0.307 | 0.223 | 0.247 | 0.211 |
| [10,000](../files10k) | 2.026 | 1.081 | 1.126 | 1.085 |
| [100,000](../files100k) | 18.313 | 10.239 | 9.857 | 9.809 |
| 200,000 | 35.701 | 23.948 | 24.747 | 23.246 |

The 200k three-edit pass used 21.34 CPU seconds, read 60,194,816
physical bytes and wrote 126,976 bytes. SQLite and sidecars occupied
477,381,248 bytes. Parent peak RSS reached 523,596 KiB by the last
pass. The scanner visited the whole tree even when only three records
changed. Every pass verified expected files, metadata, links, timestamps,
bodies and changed counts. Forbidden directories, worktrees, symlinks,
sensitive filenames and oversized text inputs stayed out.
