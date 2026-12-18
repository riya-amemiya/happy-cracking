import os
import resource
import statistics
import subprocess
import sys
import time

rounds = int(sys.argv[1])
sides = []
for arg in sys.argv[2:]:
    name, rest = arg.split("=", 1)
    path, _, plan = rest.partition("@")
    plan, _, stream = plan.partition("/")
    sides.append((name, path, {**os.environ, "HC_AES_PLAN": plan or "default", "HC_AES_STREAM": stream or "default"}))
key = "000102030405060708090a0b0c0d0e0f"
iv = "0f0e0d0c0b0a09080706050403020100"
cases = [("hex encode flag", ["hex", "encode", "flag"])]
for size in map(int, os.environ.get("HEX_BYTES", "").split(",") if os.environ.get("HEX_BYTES") else []):
    text = "".join(chr(97 + byte % 26) for byte in os.urandom(size))
    cases.append((f"hex encode {size} bytes", ["hex", "encode", text]))
    cases.append((f"hex decode {size} bytes", ["hex", "decode", text.encode().hex()]))
for blocks in map(int, os.environ.get("AES_BLOCKS", "1,16,256,4095").split(",")):
    data = os.urandom(16 * blocks).hex()
    for mode in ("ecb-encrypt", "ecb-decrypt", "cbc-encrypt", "cbc-decrypt"):
        extra = ["--iv", iv] if mode.startswith("cbc") else []
        cases.append((f"aes {mode} {blocks} blocks", ["aes", mode, data, "-k", key] + extra))

names = [name for name, _, _ in sides]
print(f"{rounds} runs of each side, run in turn. Speed above 1 means the side is faster than {names[0]}. p10 is the tenth percentile. Faults are the fewest minor page faults of a run.")
print()
print("| Command | " + " | ".join(f"{n} best | {n} p10 | {n} median | {n} faults | {n} cpu" for n in names) + "".join(f" | {n} paired" for n in names[1:]) + " |")
print("| --- |" + " --- | --- | --- | --- | --- |" * len(names) + " --- |" * (len(names) - 1))
for case, args in cases:
    wall = {name: [] for name in names}
    faults = {name: [] for name in names}
    cpu = {name: [] for name in names}
    outs = {}
    for turn in range(rounds):
        order = sides[turn % len(sides):] + sides[:turn % len(sides)]
        if turn % 2:
            order.reverse()
        for name, path, env in order:
            before = resource.getrusage(resource.RUSAGE_CHILDREN)
            start = time.perf_counter()
            result = subprocess.run([path] + args, capture_output=True, check=True, env=env)
            wall[name].append(time.perf_counter() - start)
            after = resource.getrusage(resource.RUSAGE_CHILDREN)
            faults[name].append(after.ru_minflt - before.ru_minflt)
            cpu[name].append(after.ru_utime + after.ru_stime - before.ru_utime - before.ru_stime)
            outs[name] = result.stdout
    first = names[0]
    cells = []
    for name in names:
        best = min(wall[name])
        p10 = statistics.quantiles(wall[name], n=10)[0]
        median = statistics.median(wall[name])
        same = "" if outs[name] == outs[first] else " (output differs)"
        if name == first:
            cells.append(f"{best * 1e6:.0f} us | {p10 * 1e6:.0f} us | {median * 1e6:.0f} us | {min(faults[name])} | {statistics.median(cpu[name]) * 1e6:.0f} us")
        else:
            cells.append(f"{best * 1e6:.0f} us ({min(wall[first]) / best:.3f}){same} | {p10 * 1e6:.0f} us ({statistics.quantiles(wall[first], n=10)[0] / p10:.3f}) | {median * 1e6:.0f} us ({statistics.median(wall[first]) / median:.3f}) | {min(faults[name])} | {statistics.median(cpu[name]) * 1e6:.0f} us")
    for name in names[1:]:
        cells.append(f"{statistics.median(b - a for a, b in zip(wall[first], wall[name])) * 1e6:+.1f} us")
    print(f"| `{case}` | " + " | ".join(cells) + " |", flush=True)
