import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
DATA = ROOT / "data"
SOURCE = ROOT / "local" / "maruya2k.tsv"


def kana(character):
    return "\u3041" <= character <= "\u3096"


def load_chars():
    kyu = {}
    for line in (DATA / "chars.tsv").read_text(encoding="utf-8").splitlines():
        if not line or line.startswith("#"):
            continue
        fields = line.split("\t")
        if fields[1] != "-":
            kyu[fields[0]] = fields[1]
    return kyu


def explains(left, right, kyu):
    if len(left) != len(right):
        return False
    for old, new in zip(left, right):
        if old == new:
            continue
        if kana(old) and kana(new):
            continue
        if kyu.get(old) == new:
            continue
        return False
    return True


def main():
    if not SOURCE.is_file():
        print("local/maruya2k.tsv が無い")
        return 1
    kyu = load_chars()
    rows = {}
    skipped = 0
    for line in SOURCE.read_text(encoding="utf-8").splitlines():
        if not line or line.startswith("#"):
            continue
        fields = line.split("\t")
        if len(fields) < 2:
            continue
        left, right = fields[0], fields[1]
        if not left or left == right or len(left) == 1:
            skipped += 1
            continue
        if left in rows or not explains(left, right, kyu):
            skipped += 1
            continue
        maruya = right if all(kana(character) for character in left) else "-"
        rows[left] = (right, maruya)

    lines = ["# reading\tmodern\tpos\tkyu\tmaruya"]
    for left, (right, maruya) in sorted(rows.items()):
        lines.append(f"*\t{left}\t\t{right}\t{maruya}")
    (ROOT / "local" / "vocab.tsv").write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"kept {len(rows)}  skipped {skipped}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
