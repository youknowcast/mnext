CLASSES = {
    "五段": {
        "未然": "ら",
        "連用": "り",
        "終止": "る",
        "仮定": "れ",
        "命令": "れ",
        "過去": "った",
        "て形": "って",
        "ない": "らない",
        "ます": "ります",
        "推量": "ろう",
    },
    "上一": {
        "未然": "い",
        "連用": "い",
        "終止": "る",
        "仮定": "れ",
        "命令": "ろ",
        "過去": "た",
        "て形": "て",
        "ない": "ない",
        "ます": "ます",
        "推量": "よう",
    },
}

LEMMAS = [
    ("居る", "い", "上一", "ゐる"),
    ("要る", "い", "五段", "いる"),
    ("入る", "い", "五段", "入る"),
]

BY_READING = {}
for lemma, stem, klass, old in LEMMAS:
    for slot, suffix in CLASSES[klass].items():
        reading = stem + suffix
        if slot == "仮定":
            reading += "ば"
        BY_READING.setdefault(reading, []).append((lemma, old, slot))

print("== 読みが競合する活用形（居る・要る・入る）==")
for reading, rows in BY_READING.items():
    lemmas = sorted({row[0] for row in rows})
    if len(lemmas) > 1:
        detail = " / ".join(f"{lemma}→{old}" for lemma, old, slot in rows)
        print(f"  {reading:6} {detail}")

print()
print("== 競合しない例 ==")
for reading in ("いた", "いない", "いて", "います", "いった"):
    rows = BY_READING.get(reading, [])
    detail = " / ".join(f"{lemma}→{old}" for lemma, old, slot in rows) or "（なし）"
    print(f"  {reading:6} {detail}")
