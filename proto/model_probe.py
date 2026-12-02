import pathlib
import sys

KATAKANA = (0x30A1, 0x30FA)

KYUJI = {
    "国": "國", "学": "學", "芸": "藝", "弁": "辯", "蔵": "藏",
    "証": "證", "尽": "盡", "昼": "晝", "沢": "澤", "広": "廣",
}

MARUYA_KYUJI = {"芸": "藝", "蔵": "藏", "証": "證", "尽": "盡", "昼": "晝"}

TSU_ON = str.maketrans({"っ": "つ", "ゃ": "や", "ゅ": "ゆ", "ょ": "よ"})

EXCEPTIONS = {
    "kyu": {"花弁": "花瓣"},
    "maruya": {"花弁": "花弁"},
}

LEXICON = [
    ("そう", "然う", "さう", "さう", 10, 1),
    ("そう", "沿う", "沿ふ", "沿う", 20, 2),
    ("いう", "言う", "言ふ", "言ふ", 10, 3),
    ("べんかい", "弁解", "辯解", "弁解", 10, 4),
    ("べんご", "弁護", "辯護", "弁護", 10, 5),
    ("はなびら", "花弁", "花瓣", "花弁", 10, 6),
    ("ぶんがくぶ", "文学部", "文學部", "文学部", 10, 7),
    ("げいじゅつ", "芸術", "藝術", "藝術", 10, 8),
    ("いる", "居る", "ゐる", "ゐる", 10, 9),
    ("いる", "要る", "いる", "いる", 20, 10),
    ("いる", "入る", "入る", "入る", 30, 11),
    ("きょう", "今日", "けふ", "けふ", 10, 12),
    ("きょう", "京", "きゃう", "きゃう", 20, 13),
    ("とうきょう", "東京", "東京", "東京", 10, 14),
    ("いった", "言った", None, None, 10, 15),
    ("いって", "言って", None, None, 10, 16),
    ("あっさり", "あっさり", None, None, 10, 17),
    ("ヨーロッパ", "ヨーロッパ", None, None, 10, 18),
    ("へや", "部屋", "部屋", "部屋", 10, 30),
    ("には", "には", "には", "には", 10, 31),
    ("かれ", "彼", "彼", "彼", 10, 32),
    ("が", "が", "が", "が", 10, 33),
    ("いた", "居た", "ゐた", "ゐた", 10, 34),
]

PROFILES = {
    "現代表記": None,
    "旧字旧仮名": ("kyu", KYUJI),
    "丸谷式": ("maruya", MARUYA_KYUJI),
}


def in_katakana(word, index):
    for offset in (-1, 0, 1):
        position = index + offset
        if 0 <= position < len(word) and KATAKANA[0] <= ord(word[position]) <= KATAKANA[1]:
            return True
    return False


def big_kana(word):
    return "".join(
        char if in_katakana(word, index) else char.translate(TSU_ON)
        for index, char in enumerate(word)
    )


def derive(modern, table, exceptions):
    text = "".join(table.get(char, char) for char in modern)
    text = big_kana(text)
    return exceptions.get(modern, text)


def surface(entry, profile):
    reading, modern, kyu, maruya, cost, lemma = entry
    if profile == "現代表記":
        return modern
    key, table = PROFILES[profile]
    explicit = kyu if key == "kyu" else maruya
    if explicit is not None:
        return explicit
    return derive(modern, table, EXCEPTIONS[key])


BY_READING = {}
for entry in LEXICON:
    BY_READING.setdefault(entry[0], []).append(entry)

MAXLEN = max(len(key) for key in BY_READING)

CONTEXT = {
    "金が": {"いる": "要る"},
    "人が": {"いる": "居る"},
    "時間が": {"いる": "要る"},
    "手が": {"いる": "要る"},
    "気に": {"いる": "入る"},
}


def context_pick(reading, before):
    for size in range(min(4, len(before)), 0, -1):
        entry = CONTEXT.get(before[-size:])
        if entry and reading in entry:
            return entry[reading]
    return None


def rank(reading, before):
    rows = sorted(BY_READING.get(reading, []), key=lambda entry: entry[4])
    picked = context_pick(reading, before)
    if picked:
        rows.sort(key=lambda entry: (entry[1] != picked, entry[4]))
    return rows


def match(text):
    spans = []
    index = 0
    while index < len(text):
        for size in range(min(MAXLEN, len(text) - index), 0, -1):
            chunk = text[index : index + size]
            if chunk in BY_READING:
                spans.append(sorted(BY_READING[chunk], key=lambda entry: entry[4]))
                index += size
                break
        else:
            spans.append(None)
            index += 1
    return spans


def render(spans, profile):
    return "".join(
        "?" if rows is None else surface(rows[0], profile) for rows in spans
    )


def blind(text, table, maxlen):
    out = []
    index = 0
    while index < len(text):
        for size in range(min(maxlen, len(text) - index), 0, -1):
            key = text[index : index + size]
            if key in table:
                out.append(table[key])
                index += size
                break
        else:
            out.append(text[index])
            index += 1
    return "".join(out)


def load_blind():
    table = {}
    path = pathlib.Path(__file__).resolve().parent.parent / "local" / "maruya2k.tsv"
    if not path.is_file():
        print("local/maruya2k.tsv が無いので比較を省略")
        return {}, 1
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) < 2 or not parts[0] or parts[0] == parts[1]:
            continue
        table[parts[0]] = parts[1]
    return table, max(len(key) for key in table)


def show(text):
    spans = match(text)
    print(f"入力  {text}")
    for profile in PROFILES:
        print(f"  {profile:6} {render(spans, profile)}")
    first = spans[0]
    if first and len(first) > 1:
        names = [surface(entry, "現代表記") for entry in first]
        print(f"  候補   {' / '.join(names)}")
    print()


def main():
    print("== 語・字・活用型の 3 段 ==")
    for text in (
        "そういう",
        "そういうべんかい",
        "いる",
        "いった",
        "いって",
        "あっさり",
        "ヨーロッパ",
        "きょう",
        "はなびら",
        "ぶんがくぶ",
        "げいじゅつ",
        "へやにはかれがいた",
    ):
        show(text)

    table, maxlen = load_blind()
    print(f"== 文脈による候補順位（2-gram 1 枚）==")
    for before in ("", "金が", "人が", "気に"):
        rows = rank("いる", before)
        names = []
        for entry in rows[:3]:
            modern = surface(entry, "現代表記")
            old = surface(entry, "旧字旧仮名")
            names.append(modern if modern == old else f"{modern}→{old}")
        label = before if before else "（文脈なし）"
        print(f"  {label:8} + いる →  {' / '.join(names)}")
    print()

    print(f"== 丸谷君2000 の字面置換（実効 {len(table)} 行）==")
    for text in ("金がいる", "そういう弁解は要らない", "言っている", "折っている"):
        print(f"  {text:14} →  {blind(text, table, maxlen)}")
    print()


if __name__ == "__main__":
    sys.exit(main())
