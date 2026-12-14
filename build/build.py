import pathlib
import struct
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
DATA = ROOT / "data"
MOZC = DATA / "mozc"

VOWEL = {"わ": "は", "い": "ひ", "う": "ふ", "え": "へ"}
BIG = str.maketrans({"っ": "つ", "ゃ": "や", "ゅ": "ゆ", "ょ": "よ"})
WAGYO = "動詞,自立,*,*,五段・ワ行"



def rows(path):
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line or line.startswith("#"):
            continue
        yield line.split("\t")


def load_chars():
    kyu = {}
    maruya = {}
    for fields in rows(DATA / "chars.tsv"):
        if len(fields) != 3:
            raise SystemExit(f"chars.tsv: 3 列でない: {fields}")
        char, old, maru = fields
        if old != "-":
            kyu[char] = old
        if maru != "-":
            maruya[char] = maru
    return kyu, maruya


def load_ortho():
    by_key = {}
    by_surface = {}
    files = [DATA / "ortho.tsv"]
    for local in (ROOT / "local" / "vocab.tsv", ROOT / "local" / "overrides.tsv"):
        if local.is_file():
            files.append(local)
            print("local/ の語彙を使つた。配布物には含めないこと", file=sys.stderr)
    for path in files:
        for fields in rows(path):
            if len(fields) != 5:
                raise SystemExit(f"{path.name}: 5 列でない: {fields}")
            reading, modern, pos, kyu, maruya = fields
            value = (pos, None if kyu == "-" else kyu, None if maruya == "-" else maruya)
            if reading == "*":
                by_surface.setdefault(modern, []).append(value)
            else:
                by_key.setdefault((reading, modern), []).append(value)
    return by_key, by_surface


def is_kana(character):
    return "\u3041" <= character <= "\u3096"


def substitute(text, table, longest):
    if not table:
        return text
    output = []
    position = 0
    while position < len(text):
        for size in range(min(longest, len(text) - position), 0, -1):
            value = table.get(text[position : position + size])
            if value is not None:
                output.append(value)
                position += size
                break
        else:
            output.append(text[position])
            position += 1
    return "".join(output)


def wago_keys(positions):
    table = {}
    for path in sorted(MOZC.glob("dictionary*.txt")):
        with path.open(encoding="utf-8") as handle:
            for line in handle:
                fields = line.rstrip("\n").split("\t")
                if len(fields) != 5:
                    continue
                _, lid, _, _, surface = fields
                if not surface or all(is_kana(character) for character in surface):
                    continue
                position = positions.get(int(lid), "")
                if not position.startswith(WAGYO):
                    continue
                old = wago(surface, position)
                if old != surface:
                    table[surface] = old
    longest = max((len(key) for key in table), default=0)
    return table, longest


def kana_keys(by_surface):
    table = {}
    for modern, values in by_surface.items():
        if not all(is_kana(character) for character in modern):
            continue
        pos, kyu, maruya = values[0]
        if kyu:
            table[modern] = kyu
    return table


def lookup(table, key, pos):
    for prefix, kyu, maruya in table.get(key, []):
        if not prefix or pos.startswith(prefix):
            return kyu, maruya
    return None, None


def load_costs():
    costs = {}
    for fields in rows(DATA / "costs.tsv"):
        if len(fields) != 3:
            raise SystemExit(f"costs.tsv: 3 列でない: {fields}")
        costs[(fields[0], fields[1])] = int(fields[2])
    return costs


def load_pos():
    names = {}
    for line in (MOZC / "id.def").read_text(encoding="utf-8").splitlines():
        identifier, _, name = line.partition(" ")
        if identifier.isdigit():
            names[int(identifier)] = name
    return names


def wago(text, pos):
    form = pos.split(",")[5]
    if form == "未然ウ接続":
        if text.endswith("おう"):
            return text[:-2] + "はう"
        if text.endswith("お"):
            return text[:-1] + "は"
    if text and text[-1] in VOWEL:
        return text[:-1] + VOWEL[text[-1]]
    return text


def derive(surface, pos, chars, kana, wago_table):
    text = kana.get(surface, surface)
    text = substitute(text, *wago_table)
    if pos.startswith(WAGYO):
        text = wago(text, pos)
    text = "".join(chars.get(char, char) for char in text)
    return text.translate(BIG)


def old_forms(surface, reading, pos, tables):
    by_key, by_surface, kyu_chars, maruya_chars, kana, wago_table = tables
    kyu, maruya = lookup(by_key, (reading, surface), pos)
    if kyu is None and maruya is None:
        kyu, maruya = lookup(by_surface, surface, pos)
    if kyu is None:
        kyu = derive(surface, pos, kyu_chars, kana, wago_table)
    if maruya is None:
        maruya = derive(surface, pos, maruya_chars, kana, wago_table)
    return kyu, maruya


def entries(tables, costs, positions):
    for path in sorted(MOZC.glob("dictionary*.txt")):
        with path.open(encoding="utf-8") as handle:
            for line in handle:
                fields = line.rstrip("\n").split("\t")
                if len(fields) != 5:
                    continue
                reading, lid, rid, cost, surface = fields
                if not reading or not surface:
                    continue
                position = positions.get(int(lid), "")
                kyu, maruya = old_forms(surface, reading, position, tables)
                yield (
                    reading,
                    surface,
                    kyu,
                    maruya,
                    int(lid),
                    int(rid),
                    costs.get((reading, surface), int(cost)),
                )


class Interning:
    def __init__(self):
        self.blob = bytearray()
        self.seen = {}

    def put(self, text):
        if not text:
            return 0, 0
        known = self.seen.get(text)
        if known is not None:
            return known
        encoded = text.encode("utf-8")
        offset = len(self.blob)
        self.blob += encoded
        value = (offset, len(encoded))
        self.seen[text] = value
        return value


def write_forms(path, records):
    records.sort(key=lambda row: row[0])
    index = []
    previous = None
    for position, record in enumerate(records):
        if record[0] != previous:
            index.append([record[0], position, 1])
            previous = record[0]
        else:
            index[-1][2] += 1

    strings = Interning()
    entries_blob = bytearray()
    for reading, surface, kyu, maruya, lid, rid, cost in records:
        modern_off, modern_len = strings.put(surface)
        kyu_off, kyu_len = strings.put("" if kyu == surface else kyu)
        maruya_off, maruya_len = strings.put("" if maruya == surface else maruya)
        entries_blob += struct.pack(
            "<IHHIHHIHHHHI",
            modern_off,
            modern_len,
            0,
            kyu_off,
            kyu_len,
            0,
            maruya_off,
            maruya_len,
            0,
            lid,
            rid,
            cost,
        )

    index_blob = bytearray()
    for reading, first, count in index:
        offset, length = strings.put(reading)
        index_blob += struct.pack("<IHHII", offset, length, 0, first, count)

    header_size = 28
    entry_at = header_size
    index_at = entry_at + len(entries_blob)
    string_at = index_at + len(index_blob)
    header = struct.pack(
        "<4sIIIIII",
        b"MNXF",
        1,
        len(records),
        len(index),
        entry_at,
        index_at,
        string_at,
    )
    path.write_bytes(header + entries_blob + index_blob + bytes(strings.blob))
    return len(header + entries_blob + index_blob + bytes(strings.blob))


def write_connection(path):
    source = MOZC / "connection.txt"
    with source.open(encoding="utf-8") as handle:
        size = int(handle.readline())
        values = [int(line) for line in handle if line.strip()]
    if len(values) != size * size:
        raise SystemExit(f"connection.txt: {len(values)} != {size * size}")
    path.write_bytes(struct.pack("<4sI", b"MNXC", size) + struct.pack(f"<{len(values)}h", *values))
    return size


def main():
    ortho = load_ortho()
    positions = load_pos()
    tables = (*ortho, *load_chars(), kana_keys(ortho[1]), wago_keys(positions))
    costs = load_costs()

    records = list(entries(tables, costs, positions))
    changed = sum(1 for row in records if row[2] != row[1] or row[3] != row[1])
    print(f"entries {len(records)}  changed {changed} ({changed / len(records):.1%})")

    size = write_forms(DATA / "forms.bin", records)
    print(f"forms.bin {size / 1048576:.1f} MiB")

    size = write_connection(DATA / "connection.bin")
    print(f"connection.bin {size}x{size}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
