"""Bring a branch that started before the «نون» -> «نهج» rename onto the renamed master, with few or no conflicts.

    cd <the branch's worktree>          # clean tree, the branch checked out
    python scripts/rebase_on_rename.py  # or: python <master checkout>/scripts/rebase_on_rename.py

Steps (each is a normal merge/commit, so `git merge --abort` / `git reset --hard ORIG_HEAD` undo them):
1. merge the last master commit BEFORE the rename (PRE) into the branch, if it is not in it yet;
2. run scripts/apply_nahj_rename.py (master's copy) on the branch and commit: the same renames master got, done
   to the branch's own files too (a new `foo.noon` of the branch becomes `foo.nahj`, its texts say «نهج»);
3. merge master. Both sides renamed the same paths the same way, so only lines the branch itself changed can conflict.

If step 1 or 3 stops on a conflict: fix it, `git commit`, and run the script again: it goes on from where it stopped.
"""
import os
import subprocess
import sys
import tempfile
from pathlib import Path

MASTER = os.environ.get("NAHJ_RENAME_MASTER", "master")  # for a trial before the rename lands
SUBJECT = "rename: نون -> نهج everywhere"
sys.stdout.reconfigure(encoding="utf-8", errors="replace")  # Arabic paths and messages on a cp1252 console


def git(*a, check=True):
    r = subprocess.run(["git", *a], capture_output=True, text=True, encoding="utf-8")
    if check and r.returncode:
        sys.exit("git %s failed:\n%s%s" % (" ".join(a), r.stdout, r.stderr))
    return r


def is_ancestor(a, b):
    return git("merge-base", "--is-ancestor", a, b, check=False).returncode == 0


def main():
    if git("status", "--porcelain", "--untracked-files=no").stdout.strip():
        sys.exit("rebase_on_rename: commit or stash your changes first")
    branch = git("rev-parse", "--abbrev-ref", "HEAD").stdout.strip()
    found = git("log", MASTER, "--format=%H", "--fixed-strings", "--grep", SUBJECT).stdout.split()
    if not found:
        sys.exit("rebase_on_rename: %s has no commit «%s» yet" % (MASTER, SUBJECT))
    rename = found[-1]
    pre = git("rev-parse", rename + "^1").stdout.strip()
    if is_ancestor(rename, "HEAD"):
        print("rebase_on_rename: %s already has the rename; merging %s" % (branch, MASTER))
    else:
        if not is_ancestor(pre, "HEAD"):
            print("1/3 merging the last master before the rename (%s)" % pre[:9])
            r = git("merge", "--no-edit", pre, check=False)
            if r.returncode:
                sys.exit(r.stdout + r.stderr + "\nrebase_on_rename: fix the conflicts, `git commit`, then run me again")
        if Path("نون-بنون").exists():
            print("2/3 applying the rename to this branch")
            tool = git("show", MASTER + ":scripts/apply_nahj_rename.py").stdout
            with tempfile.TemporaryDirectory() as d:
                f = Path(d) / "apply_nahj_rename.py"
                f.write_text(tool, encoding="utf-8")
                r = subprocess.run([sys.executable, str(f)], env={**os.environ, "PYTHONUTF8": "1"})
                if r.returncode:
                    sys.exit("rebase_on_rename: the rename step failed (nothing committed; `git reset --hard` undoes it)")
            # Two parents: the branch, and master's rename commit. The tree is the rename applied to the branch, so from
            # here on git sees master's rename as already merged and step 3 only brings what master did after it.
            tree = git("write-tree").stdout.strip()
            msg = "rename: apply نون -> نهج to %s (scripts/rebase_on_rename.py)" % branch
            commit = git("commit-tree", tree, "-p", "HEAD", "-p", rename, "-m", msg).stdout.strip()
            git("reset", "-q", commit)
    print("3/3 merging %s" % MASTER)
    r = git("-c", "merge.directoryRenames=true", "-c", "merge.renameLimit=20000", "merge", "--no-edit", MASTER, check=False)
    print(r.stdout[-2000:], r.stderr[-2000:])
    if r.returncode:
        sys.exit("rebase_on_rename: conflicts above are the branch's own lines: fix, `git commit`, done")
    print("rebase_on_rename: done; %s is on the renamed %s" % (branch, MASTER))


if __name__ == "__main__":
    main()
