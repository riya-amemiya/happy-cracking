import subprocess
import sys

base, head, rounds = sys.argv[1], sys.argv[2], int(sys.argv[3])

best = {"base": {}, "head": {}}
higher = {}
for turn in range(rounds):
    sides = [("base", base), ("head", head)]
    if turn % 2:
        sides.reverse()
    for side, path in sides:
        out = subprocess.run([path], check=True, capture_output=True, text=True).stdout
        for line in out.splitlines():
            key, value, direction = line.split("\t")
            up = direction == "higher"
            value = float(value)
            higher[key] = up
            old = best[side].get(key)
            if old is None or (value > old if up else value < old):
                best[side][key] = value

print(f"Best of {rounds} runs of each side, run in turn. Speed above 1 means the head is faster.")
print()
print("| Row | base | head | Speed |")
print("| --- | --- | --- | --- |")
for key, up in higher.items():
    old = best["base"].get(key)
    new = best["head"].get(key)
    if old is None or new is None:
        speed = "-"
    else:
        speed = f"{(new / old if up else old / new):.2f}"
    cells = ["-" if v is None else f"{v:.2f}" for v in (old, new)]
    print(f"| {key} | {cells[0]} | {cells[1]} | {speed} |")
