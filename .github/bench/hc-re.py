import subprocess
import sys

base, head, rounds = sys.argv[1], sys.argv[2], int(sys.argv[3])


def number(token):
    return float(token.removesuffix("ns").removesuffix("us"))


def parse(text):
    rows = {}
    section = None
    for line in text.splitlines():
        tokens = line.split()
        if not tokens:
            continue
        if tokens[0] == "pattern":
            section = "find"
        elif tokens[:2] == ["set", "matched"]:
            section = "set"
        elif tokens[:2] == ["in", "turn"]:
            section = "turn"
        elif section == "find":
            name = " ".join(tokens[:-6]).replace("|", "\\|")
            rows[f"`{name}` find_iter MiB/s"] = (number(tokens[-5]), True)
            rows[f"`{name}` Regex::new us"] = (number(tokens[-2]), False)
        elif section == "set":
            name = " ".join(tokens[:-9])
            rows[f"{name} is_match ns"] = (number(tokens[-8]), False)
            rows[f"{name} matches ns"] = (number(tokens[-5]), False)
            rows[f"{name} build us"] = (number(tokens[-2]), False)
        elif section == "turn":
            rows[f"in turn {tokens[0]} x{tokens[1]} ns"] = (number(tokens[-3]), False)
    return rows


best = {"base": {}, "head": {}}
higher = {}
for turn in range(rounds):
    sides = [("base", base), ("head", head)]
    if turn % 2:
        sides.reverse()
    for side, path in sides:
        out = subprocess.run([path], check=True, capture_output=True, text=True).stdout
        for key, (value, up) in parse(out).items():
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
    cells = ["-" if v is None else f"{v:.1f}" for v in (old, new)]
    print(f"| {key} | {cells[0]} | {cells[1]} | {speed} |")
