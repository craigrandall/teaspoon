"""_repo_files.py - which files belong to the repository, for the documentation tools in this folder.

Inside a git work tree the list comes from git (`git ls-files --cached --others --exclude-standard`): the files
git tracks plus the files it would add. `.gitignore`, `.git/info/exclude`, and the global excludes apply, so local
scratch such as `_NOTES/` is never examined, and a file that exists only in an ignored folder does not count as
"in the repo". Outside a work tree (an unpacked `git archive`, for example) the tools walk the folder and skip
SKIP_DIRS and the simple names listed in `.gitignore` (an approximation: no wildcards).

Paths are POSIX-style and relative to the root. Lookups are case-sensitive, as they are on GitHub.
"""
import os
import posixpath
import subprocess
from pathlib import Path

SKIP_DIRS = {".git", "target", "node_modules"}


def _git_files(root: Path):
    try:
        top = subprocess.run(["git", "-C", str(root), "rev-parse", "--show-toplevel"],
                             capture_output=True, check=True).stdout
        if not os.path.samefile(os.fsdecode(top).strip(), root):
            return None          # root is inside some other repository: do not trust its list
        out = subprocess.run(["git", "-C", str(root), "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
                             capture_output=True, check=True).stdout
    except (OSError, subprocess.CalledProcessError, ValueError):
        return None
    names = {os.fsdecode(n) for n in out.split(b"\0") if n}
    return sorted(n for n in names if (root / n).is_file())     # a tracked file deleted on disk is not there


def _ignored_names(root: Path):
    names = set()
    gitignore = root / ".gitignore"
    if gitignore.is_file():
        for line in gitignore.read_text(encoding="utf-8", errors="replace").splitlines():
            s = line.strip()
            if s and not s.startswith(("#", "!")) and not any(c in s for c in "*?["):
                names.add(s.strip("/"))
    return names


def _walk_files(root: Path):
    skip = SKIP_DIRS | _ignored_names(root)
    found = []
    for current, dirs, names in os.walk(root):
        dirs[:] = sorted(d for d in dirs if d not in skip)
        found += [Path(current, n).relative_to(root).as_posix() for n in names if n not in skip]
    return sorted(found)


def _ancestors(rel: str):
    parts = rel.split("/")[:-1]
    return ["/".join(parts[: i + 1]) for i in range(len(parts))]


class Repo:
    """The files of one repository root, and case-sensitive lookups into them."""

    def __init__(self, root):
        self.root = Path(root)
        files = _git_files(self.root)
        self.source = "git: tracked and untracked files, .gitignore applied"
        if files is None:
            files = _walk_files(self.root)
            self.source = "directory walk (not a git work tree; .gitignore applied approximately)"
        self.files = files
        self._files = set(files)
        self._dirs = {d for f in files for d in _ancestors(f)}
        self.names = {posixpath.basename(f) for f in files}

    def has(self, rel: str) -> bool:
        """Is `rel` (repo-relative, POSIX) a file or a folder of the repository?"""
        rel = posixpath.normpath(rel)
        return rel in self._files or rel in self._dirs

    def has_link(self, from_file: str, link: str) -> bool:
        """Does a relative link written in `from_file` (repo-relative) point at a file or folder of the repository?"""
        path = posixpath.normpath(posixpath.join(posixpath.dirname(from_file), link))
        if path == ".." or path.startswith("../"):
            return False
        return path == "." or self.has(path)
