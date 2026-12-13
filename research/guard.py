"""Safety limits shared by every research job.

- Free disk must stay >= MIN_FREE_GB (default 5 GB) on the research volume.
- macOS memory pressure must not be "critical"
  (sysctl kern.memorystatus_vm_pressure_level: 1 normal, 2 warning, 4 critical).
- Only one heavy job at a time: every job takes an exclusive lock file
  (research/.heavy.lock); a second job refuses to start instead of waiting.

Jobs call guard.preflight() before starting, run engines through guard.run()
(which polls the limits every second and stops the child cleanly if one is
breached), and call guard.check() inside long loops such as downloads.
On a breach the job exits with code 75 and a plain message saying why.
"""
import fcntl
import os
import shutil
import signal
import subprocess
import sys
import threading
import time
from pathlib import Path

HERE = Path(__file__).parent
MIN_FREE_GB = float(os.environ.get("HABIBI_MIN_FREE_GB", "5"))
# Per-job memory cap: an engine whose process group grows past this is stopped
# and recorded as "not measured yet, needs a machine with more free memory".
MAX_JOB_MB = float(os.environ.get("HABIBI_MAX_JOB_MB", "1536"))
LOCK = HERE / ".heavy.lock"
EXIT_LIMIT = 75
_lock_fh = None


class MemoryCapExceeded(RuntimeError):
    """The engine needed more than MAX_JOB_MB; it was stopped (not a safety stop of the job)."""


def group_rss_mb(pgid: int) -> float:
    out = subprocess.run(["ps", "-axo", "pgid=,rss="], capture_output=True, text=True).stdout
    tot = 0
    for line in out.splitlines():
        g, _, r = line.strip().partition(" ")
        if g == str(pgid):
            tot += int(r.strip() or 0)
    return tot / 1024


def free_gb() -> float:
    return shutil.disk_usage(HERE).free / 2**30


def pressure_level() -> int:
    try:
        out = subprocess.run(["sysctl", "-n", "kern.memorystatus_vm_pressure_level"],
                             capture_output=True, text=True).stdout.strip()
        return int(out)
    except Exception:
        return 1


def problem():
    """Return a human-readable reason if a limit is breached, else None."""
    f = free_gb()
    if f < MIN_FREE_GB:
        return f"free disk is {f:.1f} GB, below the {MIN_FREE_GB:g} GB limit"
    if pressure_level() >= 4:
        return "macOS memory pressure is critical"
    return None


def stop(reason: str):
    sys.stderr.write(f"\n[guard] STOPPED: {reason}. Nothing else will start; "
                     f"free space or memory, then re-run.\n")
    sys.stderr.flush()
    raise SystemExit(EXIT_LIMIT)


def check():
    r = problem()
    if r:
        stop(r)


def preflight(job: str):
    """Take the single-heavy-job lock and check limits. Call once at job start."""
    global _lock_fh
    _lock_fh = open(LOCK, "a+")
    try:
        fcntl.flock(_lock_fh, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        _lock_fh.seek(0)
        holder = _lock_fh.read().strip() or "another job"
        sys.stderr.write(f"[guard] refusing to start {job}: {holder} is already running "
                         f"(one heavy job at a time)\n")
        raise SystemExit(EXIT_LIMIT)
    _lock_fh.seek(0)
    _lock_fh.truncate()
    _lock_fh.write(f"{job} (pid {os.getpid()})")
    _lock_fh.flush()
    check()


def run(cmd, **kw):
    """subprocess.run replacement that stops the child if a limit is breached."""
    check()
    p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, errors="replace",
                         start_new_session=True, **kw)
    reason, capped, peak = [], [], [0.0]

    def watch():
        while p.poll() is None:
            mb = group_rss_mb(p.pid)
            peak[0] = max(peak[0], mb)
            if mb > MAX_JOB_MB:
                capped.append(mb)
                try:
                    os.killpg(p.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
                return
            r = problem()
            if r:
                reason.append(r)
                try:
                    os.killpg(p.pid, signal.SIGTERM)   # clean stop of the whole child group
                    time.sleep(5)
                    if p.poll() is None:
                        os.killpg(p.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
                return
            time.sleep(0.5)

    threading.Thread(target=watch, daemon=True).start()
    out, err = p.communicate()
    if reason:
        stop(reason[0])
    if capped:
        raise MemoryCapExceeded(f"needs more than {MAX_JOB_MB:.0f} MB (stopped at {capped[0]:.0f} MB)")
    cp = subprocess.CompletedProcess(cmd, p.returncode, out, err)
    cp.group_peak_mb = peak[0]
    return cp


if __name__ == "__main__":
    print(f"free disk {free_gb():.1f} GB (limit {MIN_FREE_GB:g}), "
          f"memory pressure level {pressure_level()} (4 = critical), problem: {problem()}")
