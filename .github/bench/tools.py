import hashlib
import resource
import subprocess
import sys
import time

old, new, corpus, rounds = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
cases = [
    ("hrg 'fn [a-z_]+\\('", ["hrg", "-c", r"fn [a-z_]+\(", corpus]),
    ("hrg -i error", ["hrg", "-c", "-i", "error", corpus]),
    ("hrg '\\w+@\\w+\\.\\w+'", ["hrg", "-c", r"\w+@\w+\.\w+", corpus]),
    ("hrg '[A-Z][a-z]+ing'", ["hrg", "-c", r"[A-Z][a-z]+ing", corpus]),
    ("hrg -w self", ["hrg", "-c", "-w", "self", corpus]),
    ("hrg -g '*.rs' unsafe", ["hrg", "-c", "-g", "*.rs", "unsafe", corpus]),
    ("hrg <url pattern>", ["hrg", "-c", r"""(?:https?|ftp|file)://[^\s<>"'`\\^{}|]+""", corpus]),
    ("hrg 'foo|bar'", ["hrg", "-c", "foo|bar", corpus]),
    ("hrg 'error|warning|failed'", ["hrg", "-c", "error|warning|failed", corpus]),
    ("hrg 'impl|trait|struct|enum'", ["hrg", "-c", "impl|trait|struct|enum", corpus]),
    ("hrg -F -e unsafe -e extern", ["hrg", "-c", "-F", "-e", "unsafe", "-e", "extern", corpus]),
    ("hrg -n 'unsafe|extern'", ["hrg", "-n", "unsafe|extern", corpus]),
    ("hgrep -E 'foo|bar'", ["hgrep", "-r", "-c", "-E", "foo|bar", corpus]),
    ("hgrep -E 'error|warning|failed'", ["hgrep", "-r", "-c", "-E", "error|warning|failed", corpus]),
    ("hgrep -E 'impl|trait|struct|enum'", ["hgrep", "-r", "-c", "-E", "impl|trait|struct|enum", corpus]),
    ("hgrep 'a.*b'", ["hgrep", "-r", "-c", "a.*b", corpus]),
    ("hgrep -w self", ["hgrep", "-r", "-c", "-w", "self", corpus]),
    ("hgrep -i -E 'warn(ing)?'", ["hgrep", "-r", "-c", "-i", "-E", "warn(ing)?", corpus]),
    ("hfd -e rs", ["hfd", "-e", "rs", ".", corpus]),
    ("hfd test", ["hfd", "test", corpus]),
    ("hfd -g '*.toml'", ["hfd", "-g", "*.toml", corpus]),
    ("hfind -name '*.rs'", ["hfind", corpus, "-name", "*.rs"]),
    ("hfind -regex '.*/src/.*_test\\.rs'", ["hfind", corpus, "-regex", r".*/src/.*_test\.rs"]),
]
print(f"Best of {rounds} runs of each side, run in turn, over {corpus}. Speed above 1 means the head is faster.")
print()
print("| Command | base wall | head wall | Speed | base CPU | head CPU | Speed |")
print("| --- | --- | --- | --- | --- | --- | --- |")
for name, cmd in cases:
    wall = {"old": 1e9, "new": 1e9}
    cpu = {"old": 1e9, "new": 1e9}
    outs = {}
    for turn in range(rounds):
        sides = [("old", old), ("new", new)]
        if turn % 2:
            sides.reverse()
        for label, d in sides:
            r0 = resource.getrusage(resource.RUSAGE_CHILDREN)
            t = time.perf_counter()
            r = subprocess.run([f"{d}/{cmd[0]}"] + cmd[1:], capture_output=True)
            wall[label] = min(wall[label], time.perf_counter() - t)
            r1 = resource.getrusage(resource.RUSAGE_CHILDREN)
            cpu[label] = min(cpu[label], (r1.ru_utime - r0.ru_utime) + (r1.ru_stime - r0.ru_stime))
            outs[label] = hashlib.sha256(b"\n".join(sorted(r.stdout.split(b"\n")))).hexdigest()
    same = "" if outs["old"] == outs["new"] else " (output differs)"
    print(f"| `{name.replace('|', chr(92) + '|')}` | {wall['old']*1000:.0f} ms | {wall['new']*1000:.0f} ms | {wall['old']/wall['new']:.2f}{same} | {cpu['old']*1000:.0f} ms | {cpu['new']*1000:.0f} ms | {cpu['old']/cpu['new']:.2f} |", flush=True)
