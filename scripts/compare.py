#!/usr/bin/env python3
"""Head-to-head harness behind scripts/compare.sh (M59-001). Run it through that script.

Every app is driven the same way from the outside, in one private headless sway: a
process tree found by an environment marker, /proc for memory, CPU ticks and context
switches, grim captures for what is on screen, wtype for keys. Nothing is read from an
app's own logs except ksic's start line, kept as a cross-check of the outside number.
A scenario whose effect was not seen on screen is reported as unverified, never as a
number.
"""
import json, os, shutil, signal, socket, statistics, struct, subprocess, sys, threading, time

TICK_MS = 1000 // os.sysconf("SC_CLK_TCK")
E = os.environ
OUT = E.get("COMPARE_OUT", "")          # raw JSON and screenshots end up here
WORK = E.get("COMPARE_WORK", "")        # per-app state and vault copies
FIXTURE = E.get("COMPARE_FIXTURE", "")  # the generated vault, never written by an app
KSIC_BIN = E.get("KSIC_BIN", "")
SIGNIFICANT = 0.05              # fraction of screen rows that must change to count as a change
PAINTED_COLOURS = 48            # distinct sampled colours that say "something is drawn"
TYPED = ("the quick brown fox jumps over the lazy dog " * 23)[:1000]
NEEDLE = "zq7xneedle"


def now():
    return time.time_ns()


def ms(a, b):
    return (b - a) / 1e6


def sleep_until(t_ns):
    d = (t_ns - now()) / 1e9
    if d > 0:
        time.sleep(d)


# ---- fixture ---------------------------------------------------------------------------

WORDS = ("note vault garden calendar reading lecture proof matrix graph energy "
         "paper essay review chapter summary draft outline thesis lab report idea").split()


def paragraph(rng, n):
    return " ".join(rng.choice(WORDS) for _ in range(n)) + "."


def make_fixture(root):
    """5,000 notes in 50 folders (~20 MB, M8-008's shape) plus a 1 MB and a 200 KB note."""
    import random
    rng = random.Random(59001)
    for i in range(5000):
        d = os.path.join(root, f"folder{i % 50}")
        os.makedirs(d, exist_ok=True)
        body = [f"---\ntitle: Note {i}\ntags: [bench, t{i % 50}]\n---\n# Heading one\n",
                f"Prose with a [link](../folder{i % 50}/note{i}.md) and a [[wikilink]].\n"]
        for _ in range(14):
            body.append(paragraph(rng, 40) + "\n")
        body.append(f"- [ ] Task {i}-a\n- [ ] Task {i}-b\n")
        if i in (17, 2500, 4999):
            body.append(f"The word {NEEDLE} appears here.\n")
        with open(os.path.join(d, f"note{i}.md"), "w") as f:
            f.write("\n".join(body))
    for name, size in (("zz-big-1mb.md", 1_000_000), ("zz-note-200kb.md", 200_000)):
        out, n = ["# " + name + "\n"], 0
        while n < size:
            line = paragraph(rng, 18) + "\n"
            if len(out) % 20 == 0:
                line = f"\n## Section {len(out)}\n\n- {line}"
            out.append(line)
            n += len(line)
        with open(os.path.join(root, name), "w") as f:
            f.write("\n".join(out))


# ---- the machine ----------------------------------------------------------------------

def busy_percent(seconds=3):
    def cpu():
        v = [int(x) for x in open("/proc/stat").readline().split()[1:]]
        return sum(v), v[3] + v[4]          # total, idle + iowait
    t1, i1 = cpu()
    time.sleep(seconds)
    t2, i2 = cpu()
    return 100.0 * (1 - (i2 - i1) / max(1, t2 - t1))


def wait_quiet():
    """Wait (up to 90 s) until the host is quiet; return the last busy percentage."""
    limit = float(E.get("COMPARE_MAX_BUSY", "4"))
    for _ in range(30):
        busy = busy_percent()
        if busy <= limit:
            return busy
    return busy


class Sway:
    """Records when a window is first mapped, from sway's IPC event stream."""

    def __init__(self):
        self.s = socket.socket(socket.AF_UNIX)
        self.s.connect(E["SWAYSOCK"])
        body = b'["window"]'
        self.s.sendall(b"i3-ipc" + struct.pack("=II", len(body), 2) + body)
        self.new = []
        threading.Thread(target=self.loop, daemon=True).start()

    def read(self, n):
        buf = b""
        while len(buf) < n:
            chunk = self.s.recv(n - len(buf))
            if not chunk:
                raise EOFError
            buf += chunk
        return buf

    def loop(self):
        try:
            while True:
                n, kind = struct.unpack("=II", self.read(14)[6:])
                payload = self.read(n)
                if kind == 0x80000003 and json.loads(payload).get("change") == "new":
                    self.new.append(now())
        except (EOFError, OSError):
            pass


# ---- the screen ------------------------------------------------------------------------

def grab():
    out = subprocess.run(["grim", "-t", "ppm", "-"], capture_output=True).stdout
    t = now()
    parts = out.split(b"\n", 3)       # P6 / width height / 255 / pixels
    w, h = (int(x) for x in parts[1].split())
    return t, w, h, parts[3]


def rows_changed(a, b, w, h):
    rb = w * 3
    return sum(a[i * rb:(i + 1) * rb] != b[i * rb:(i + 1) * rb] for i in range(h)) / h


def colours(data):
    return len({data[i:i + 3] for i in range(0, len(data) - 2, 3 * 23)})


def shot(name):
    subprocess.run(["grim", os.path.join(OUT, name + ".png")], check=False)


def watch(seconds, baseline=None):
    """Capture as fast as grim allows; return [(time, fraction of rows changed vs previous)]."""
    end, frames = now() + int(seconds * 1e9), []
    prev = baseline or grab()
    while now() < end:
        t, w, h, data = grab()
        frames.append((t, rows_changed(prev[3], data, w, h)))
        prev = (t, w, h, data)
    return frames


def settled(frames, since):
    """ms from `since` to the last capture that changed the screen, or None if none did or
    the screen was still changing when the watch ended (then there is no settle time)."""
    hits = [t for t, d in frames if d >= SIGNIFICANT]
    if not hits or ms(hits[-1], frames[-1][0]) < 150:
        return None
    return ms(since, hits[-1])


# ---- keys ------------------------------------------------------------------------------

def keys(*args):
    # Every wtype process uploads a new keymap; keys sent before the client has read it are
    # lost (seen: the first letter and a Return), so wait 300 ms first. Returns the time of the
    # last key, which is when wtype exits.
    subprocess.run(["wtype", "-s", "300", *args], check=True)
    return now()


def chord(mod_a, key, mod_b=None):
    mods = ["-M", mod_a] + (["-M", mod_b] if mod_b else [])
    return keys(*mods, "-k", key, "-m", mod_a, *(["-m", mod_b] if mod_b else []))


def type_text(text):
    return keys("-d", "2", text)


# ---- /proc -----------------------------------------------------------------------------

class Tree:
    """Every process that inherited our marker, however it was reparented, plus any that
    names this app's state directory on its command line (Electron rebuilds some environments)."""

    def __init__(self, marker, state_dir):
        self.marker = marker.encode() + b"\0"
        self.needle = state_dir.encode()
        self.cpu, self.sw = {}, {}      # per pid, kept at the highest value seen so exits never subtract

    def pids(self):
        found = []
        for name in os.listdir("/proc"):
            if name.isdigit():
                try:
                    with open(f"/proc/{name}/environ", "rb") as f:
                        hit = self.marker in f.read()
                    with open(f"/proc/{name}/cmdline", "rb") as f:
                        hit = hit or self.needle in f.read()
                    if hit:
                        found.append(int(name))
                except OSError:
                    pass
        return found

    def counters(self):
        for pid in self.pids():
            try:
                f = open(f"/proc/{pid}/stat").read().rsplit(")", 1)[1].split()
                self.cpu[pid] = max(self.cpu.get(pid, 0), (int(f[11]) + int(f[12])) * TICK_MS)
                sw = 0
                for tid in os.listdir(f"/proc/{pid}/task"):
                    for line in open(f"/proc/{pid}/task/{tid}/status"):
                        if "ctxt_switches" in line:
                            sw += int(line.split()[1])
                self.sw[pid] = max(self.sw.get(pid, 0), sw)
            except (OSError, IndexError):
                pass
        return sum(self.cpu.values()), sum(self.sw.values())

    def memory(self):
        tot = dict(anon=0, file=0, shmem=0, pss=0, threads=0, procs=0)
        for pid in self.pids():
            try:
                st = {}
                for line in open(f"/proc/{pid}/status"):
                    k, _, v = line.partition(":")
                    st[k] = v.split()[0] if v.split() else "0"
                tot["anon"] += int(st["RssAnon"])
                tot["file"] += int(st["RssFile"])
                tot["shmem"] += int(st["RssShmem"])
                tot["threads"] += int(st["Threads"])
                tot["procs"] += 1
                for line in open(f"/proc/{pid}/smaps_rollup"):
                    if line.startswith("Pss:"):
                        tot["pss"] += int(line.split()[1])
            except (OSError, KeyError):
                pass
        return tot

    def stop(self):
        for sig in (signal.SIGTERM, signal.SIGKILL):
            for pid in self.pids():
                try:
                    os.kill(pid, sig)
                except OSError:
                    pass
            for _ in range(50):
                if not self.pids():
                    return
                time.sleep(0.1)


# ---- apps ------------------------------------------------------------------------------
# Competitors run in their best realistic shape: defaults, no extensions, telemetry and
# updates off, no restored session. State is warmed by one discarded launch and then
# restored from that snapshot before every measured run.

def vscode_setup(d):
    os.makedirs(f"{d}/code/User", exist_ok=True)
    json.dump({"workbench.startupEditor": "none", "telemetry.telemetryLevel": "off",
               "update.mode": "none", "extensions.autoCheckUpdate": False,
               "security.workspace.trust.enabled": False, "workbench.tips.enabled": False,
               "window.restoreWindows": "none",
               # 1.148 opens with the Copilot chat panel focused: keys land in the chat and it
               # starts a GitHub sign-in. Documented switch: code.visualstudio.com/docs/supporting/faq
               "chat.disableAIFeatures": True}, open(f"{d}/code/User/settings.json", "w"))


def zed_setup(d):
    os.makedirs(f"{d}/config/zed", exist_ok=True)
    json.dump({"telemetry": {"diagnostics": False, "metrics": False}, "auto_update": False,
               "restore_on_startup": "none", "session": {"trust_all_worktrees": True}},
              open(f"{d}/config/zed/settings.json", "w"))


def ksic_setup(d):
    os.makedirs(f"{d}/state", exist_ok=True)
    open(f"{d}/state/welcome-seen", "w").write("seen\n")


APPS = {
    "ksic": dict(
        exe=KSIC_BIN, setup=ksic_setup, keep_ld=True, search_submit=False,
        argv=lambda d, v: [KSIC_BIN, v],
        env=lambda d: dict(MALLOC_ARENA_MAX="1", KSIC_STATE_DIR=f"{d}/state",
                           KSIC_CONFIG_DIR=f"{d}/config", KSIC_DATA_DIR=f"{d}/data")),
    "vscode": dict(
        exe="code", setup=vscode_setup, search_submit=False,
        argv=lambda d, v: ["code", "--user-data-dir", f"{d}/code", "--extensions-dir", f"{d}/ext",
                           "--disable-workspace-trust", "--new-window", v],
        env=lambda d: dict(NIXOS_OZONE_WL="1")),
    "zed": dict(
        exe="zeditor", setup=zed_setup, search_submit=True,
        argv=lambda d, v: ["zeditor", "--user-data-dir", f"{d}/zed", v],
        env=lambda d: {}),
}


def version(name):
    if name == "ksic":
        sha = subprocess.run(["git", "rev-parse", "--short", "HEAD"], capture_output=True, text=True,
                             cwd=os.path.dirname(KSIC_BIN)).stdout.strip()
        return f"ksic {sha} (release build)"
    cmd = ["code", "--version"] if name == "vscode" else ["zeditor", "--version"]
    out = subprocess.run(cmd, capture_output=True, text=True).stdout.split("\n")
    return ("VS Code " if name == "vscode" else "") + " ".join(out[0:2] if name == "vscode" else out[0:1]).strip()


def launch_env(app, d, marker):
    env = {k: v for k, v in E.items() if k not in ("VK_ICD_FILENAMES", "DISPLAY")}
    if not app.get("keep_ld"):
        env.pop("LD_LIBRARY_PATH", None)   # the dev shell's libraries would replace the app's own
    env.update(XDG_CONFIG_HOME=f"{d}/config", XDG_DATA_HOME=f"{d}/data", XDG_STATE_HOME=f"{d}/state",
               XDG_CACHE_HOME=f"{d}/cache", KSIC_COMPARE_ID=marker)
    env.update(app["env"](d))
    return env


def copy_state(src, dst):
    import stat
    skip = lambda dirpath, names: [n for n in names if stat.S_ISSOCK(os.lstat(os.path.join(dirpath, n)).st_mode)]
    shutil.copytree(src, dst, symlinks=True, ignore=skip)    # a live app leaves sockets behind


def restore(snapshot, d):
    for _ in range(5):          # a dying helper can still be writing into the directory
        shutil.rmtree(d, ignore_errors=True)
        if not os.path.exists(d):
            break
        time.sleep(1)
    copy_state(snapshot, d)


# ---- one run ---------------------------------------------------------------------------

def run_once(name, app, d, vault, sway, index, record_shots):
    marker = f"{name}-{index}-{now()}"
    tree = Tree("KSIC_COMPARE_ID=" + marker, d)
    busy = wait_quiet()
    log = open(f"{d}/out.log", "w")
    maps = len(sway.new)
    t0 = now()
    proc = subprocess.Popen(app["argv"](d, vault), env=launch_env(app, d, marker), stdout=log,
                            stderr=log, start_new_session=True)
    r = dict(busy=round(busy, 1))
    try:
        painted = None
        while painted is None and now() - t0 < 30e9:
            t, w, h, data = grab()
            if colours(data) >= PAINTED_COLOURS:
                painted = t
        r["start_paint_ms"] = ms(t0, painted) if painted else None
        r["start_map_ms"] = ms(t0, sway.new[maps]) if len(sway.new) > maps else None
        sleep_until(t0 + int(6e9))
        r["cpu6_ms"] = tree.counters()[0]
        sleep_until(t0 + int(9e9))
        m = tree.memory()
        r.update(anon_mb=m["anon"] / 1000, file_mb=m["file"] / 1000, pss_mb=m["pss"] / 1000,
                 procs=m["procs"], threads=m["threads"])
        if record_shots:
            shot(f"{name}-idle")
        cpu_a, sw_a = tree.counters()
        time.sleep(20)
        cpu_b, sw_b = tree.counters()
        r["idle_cpu_ms"] = cpu_b - cpu_a
        r["idle_wake"] = (sw_b - sw_a) / 20

        # Open the 1 MB note from the quick switcher, the same keys in every app.
        def open_note(query):
            chord("ctrl", "p")
            time.sleep(0.6)
            type_text(query)
            time.sleep(0.6)
            before = grab()
            t_enter = keys("-k", "Return")
            return t_enter, watch(3, before)

        t_enter, frames = open_note("zz-big")
        r["open1mb_ms"] = settled(frames, t_enter)
        time.sleep(5)
        m = tree.memory()
        r.update(open1mb_anon_mb=m["anon"] / 1000, open1mb_pss_mb=m["pss"] / 1000)
        if record_shots:
            shot(f"{name}-open1mb")

        # 200 KB note: type 1,000 characters, then move the caret down 300 lines.
        open_note("zz-note-200")
        time.sleep(3)
        before = grab()
        cpu_a, sw_a = tree.counters()
        type_text(TYPED)
        time.sleep(2)
        cpu_b, sw_b = tree.counters()
        after = grab()
        typed_ok = rows_changed(before[3], after[3], before[1], before[2]) >= SIGNIFICANT
        r["type_cpu_ms"] = cpu_b - cpu_a if typed_ok else None
        r["type_wake"] = (sw_b - sw_a) if typed_ok else None
        if record_shots:
            shot(f"{name}-typed")
        before = after
        cpu_a, sw_a = tree.counters()
        # Down, not Page Down: ksic's editor has no Page Down yet (found by this harness).
        keys("-d", "10", *["-k", "Down"] * 300)
        time.sleep(2)
        cpu_b, sw_b = tree.counters()
        after = grab()
        scrolled_ok = rows_changed(before[3], after[3], before[1], before[2]) >= SIGNIFICANT
        r["scroll_cpu_ms"] = cpu_b - cpu_a if scrolled_ok else None
        r["scroll_wake"] = (sw_b - sw_a) if scrolled_ok else None
        if record_shots:
            shot(f"{name}-scrolled")

        # Search the 5,000 notes for a word that is in three of them.
        keys("-k", "Escape")
        time.sleep(0.5)
        chord("ctrl", "f", "shift")
        time.sleep(1.5)
        before = grab()
        cpu_a, sw_a = tree.counters()
        type_text(NEEDLE)
        t_typed = now()
        if app["search_submit"]:
            t_typed = keys("-k", "Return")
        frames = watch(4, before)
        r["search_ms"] = settled(frames, t_typed)
        cpu_b, sw_b = tree.counters()
        r["search_cpu_ms"] = cpu_b - cpu_a if r["search_ms"] is not None else None
        if record_shots:
            shot(f"{name}-search")
        if name == "ksic":
            r["ksic_log_start_ms"] = ksic_log_start(d, t0)
    finally:
        tree.stop()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            pass
    return r


def ksic_log_start(d, t0):
    import datetime, glob, re
    stamp = None        # the warm-up launch's line is in the snapshot too; the last one is ours
    for path in sorted(glob.glob(f"{d}/state/logs/ksic.log.*")):
        for line in open(path, errors="replace"):
            if "first shell render" in line:
                stamp = re.sub(r"\x1b\[[0-9;]*m", "", line.split()[0])
    return ms(t0, int(datetime.datetime.fromisoformat(stamp).timestamp() * 1e9)) if stamp else None


# ---- report ----------------------------------------------------------------------------

METRICS = [  # key, label, unit, lower is better
    ("start_map_ms", "Launch to window mapped", "ms"),
    ("start_paint_ms", "Launch to first painted frame", "ms"),
    ("anon_mb", "Idle private memory (RssAnon, whole process tree)", "MB"),
    ("pss_mb", "Idle total memory (PSS, whole process tree)", "MB"),
    ("procs", "Idle processes", ""),
    ("threads", "Idle threads", ""),
    ("cpu6_ms", "CPU time, first 6 s after launch", "ms"),
    ("idle_cpu_ms", "Idle CPU time per 20 s", "ms"),
    ("idle_wake", "Idle wake-ups (context switches)", "/s"),
    ("open1mb_ms", "Open a 1 MB note (Enter to last visible change)", "ms"),
    ("open1mb_anon_mb", "Private memory after opening a 1 MB note", "MB"),
    ("open1mb_pss_mb", "Total memory (PSS) after opening a 1 MB note", "MB"),
    ("type_cpu_ms", "CPU time to type 1,000 characters in a 200 KB note", "ms"),
    ("type_wake", "Context switches while typing 1,000 characters", ""),
    ("scroll_cpu_ms", "CPU time to move the caret down 300 lines in a 200 KB note", "ms"),
    ("search_ms", "Full-text search of 5,000 notes (last key to settled results)", "ms"),
    ("search_cpu_ms", "CPU time for that search", "ms"),
]


def med(values):
    v = [x for x in values if x is not None]
    return statistics.median(v) if len(v) == len(values) and v else None


def fmt(x):
    return "unverified" if x is None else f"{x:.1f}" if x < 100 else f"{x:.0f}"


def report(results, versions, runs):
    names = list(results)
    out = ["| Metric | " + " | ".join(names) + " | ksic vs best |", "|---|" + "---:|" * (len(names) + 1)]
    follow = []
    for key, label, unit in METRICS:
        cells, meds = [], {}
        for n in names:
            vals = [r.get(key) for r in results[n]]
            m = med(vals)
            meds[n] = m
            rng = [x for x in vals if x is not None]
            cells.append("unverified" if m is None else
                         f"{fmt(m)} ({fmt(min(rng))}-{fmt(max(rng))})")
        rivals = [m for n, m in meds.items() if n != "ksic" and m is not None]
        verdict = "n/a"
        if "ksic" in meds and meds["ksic"] is None:
            verdict = "ksic unverified"
            follow.append((key, label, "ksic result unverified"))
        elif rivals and meds.get("ksic") is not None:
            best, mine = min(rivals), meds["ksic"]
            if mine <= best / 1.2:
                verdict = f"LEAD ({best / max(mine, 1e-9):.1f}x)"
            elif mine <= best:
                verdict = f"NARROW lead (best rival {100 * (best / max(mine, 1e-9) - 1):.0f}% behind)"
                follow.append((key, label, verdict))
            else:
                verdict = f"BEHIND ({mine / max(best, 1e-9):.1f}x the best)"
                follow.append((key, label, verdict))
        out.append(f"| {label}{' (' + unit + ')' if unit else ''} | " + " | ".join(cells) + f" | {verdict} |")
    out += ["", "Versions: " + "; ".join(versions.values()), f"Runs per app: {runs}; cells are median (min-max).",
            "", "Follow-up needed:"] + [f"- {k}: {label} - {v}" for k, label, v in follow]
    return "\n".join(out)


def main():
    runs = int(sys.argv[1])
    wanted = E.get("COMPARE_APPS", "ksic").split(",")
    sway = Sway()
    results, versions, skipped = {}, {}, {}
    host = dict(kernel=os.uname().release, load=open("/proc/loadavg").read().strip())
    for name in wanted:
        app = APPS[name]
        if not (os.access(app["exe"], os.X_OK) or shutil.which(app["exe"])):
            skipped[name] = "not installed"
            continue
        versions[name] = version(name)
        d, snap, vault = f"{WORK}/{name}", f"{WORK}/{name}.snapshot", f"{WORK}/{name}/vault"
        shutil.rmtree(d, ignore_errors=True)
        os.makedirs(d)
        shutil.copytree(FIXTURE, vault)
        app["setup"](d)
        print(f"[{name}] warm-up launch (discarded)", file=sys.stderr)
        marker = f"{name}-warm-{now()}"
        tree = Tree("KSIC_COMPARE_ID=" + marker, d)
        wait_quiet()
        log = open(f"{d}/warm.log", "w")
        p = subprocess.Popen(app["argv"](d, vault), env=launch_env(app, d, marker), stdout=log,
                             stderr=log, start_new_session=True)
        time.sleep(float(E.get("COMPARE_WARM_S", "25")))
        tree.stop()
        shutil.rmtree(snap, ignore_errors=True)
        copy_state(d, snap)
        results[name] = []
        for i in range(1, runs + 1):
            restore(snap, d)
            print(f"[{name}] run {i}/{runs}", file=sys.stderr)
            r = run_once(name, app, d, vault, sway, i, record_shots=(i == 1))
            print("   ", json.dumps({k: (round(v, 1) if isinstance(v, float) else v) for k, v in r.items()}),
                  file=sys.stderr)
            results[name].append(r)
    json.dump(dict(host=host, versions=versions, skipped=skipped, results=results),
              open(os.path.join(OUT, "raw.json"), "w"), indent=1)
    print(report(results, versions, runs))
    for n, why in skipped.items():
        print(f"\nSkipped {n}: {why}.")


if __name__ == "__main__":
    if sys.argv[1] == "fixture":
        make_fixture(sys.argv[2])
    else:
        main()
