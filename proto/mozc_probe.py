import pathlib
import sys

HERE = pathlib.Path(__file__).parent
DATA = HERE.parent / "data" / "mozc"


def load_dictionary():
    by_reading = {}
    total = 0
    for path in sorted(DATA.glob("dictionary*.txt")):
        with path.open(encoding="utf-8") as handle:
            for line in handle:
                fields = line.rstrip("\n").split("\t")
                if len(fields) != 5:
                    continue
                reading, lid, rid, cost, word = fields
                if not reading:
                    continue
                by_reading.setdefault(reading, []).append(
                    (int(lid), int(rid), int(cost), word)
                )
                total += 1
    return by_reading, total


def load_matrix():
    with (DATA / "connection.txt").open(encoding="utf-8") as handle:
        size = int(handle.readline())
        values = [int(line) for line in handle if line.strip()]
    return size, values


def convert(by_reading, reading, matrix=None, size=0):
    length = len(reading)
    best = [None] * (length + 1)
    best[0] = (0, None, None)
    for begin in range(length):
        if best[begin] is None:
            continue
        cost_so_far, _, left = best[begin]
        for end in range(begin + 1, min(length, begin + 24) + 1):
            chunk = reading[begin:end]
            entries = by_reading.get(chunk)
            if not entries:
                continue
            for lid, rid, cost, word in entries:
                total = cost_so_far + cost
                if matrix is not None and left is not None:
                    total += matrix[left * size + lid]
                if best[end] is None or total < best[end][0]:
                    best[end] = (total, (begin, lid, rid, cost, word), rid)
    if best[length] is None:
        return None, None, None
    path = []
    cursor = length
    while best[cursor][1] is not None:
        begin, lid, rid, cost, word = best[cursor][1]
        path.append(word)
        cursor = begin
    return "".join(reversed(path)), best[length][0], list(reversed(path))


def main():
    by_reading, total = load_dictionary()
    size, matrix = load_matrix()
    print(f"entries {total}  readings {len(by_reading)}  matrix {size}x{size}")
    print()
    for text in ("へやにはかれがいた", "きょうはとうきょうでかいぎがある", "そういうべんかいはいらない", "そういう"):
        plain, plain_cost, _ = convert(by_reading, text)
        scored, scored_cost, path = convert(by_reading, text, matrix, size)
        print(f"入力  {text}")
        print(f"  素点  {plain}  ({plain_cost})")
        print(f"  連接  {scored}  ({scored_cost})")
        print(f"  語    {' / '.join(path)}")
        print()


if __name__ == "__main__":
    sys.exit(main())
