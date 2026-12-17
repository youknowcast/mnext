import array
import collections
import functools
import pathlib
import re
import struct
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
DATA = ROOT / "data"
MOZC = DATA / "mozc"

BIG = str.maketrans({"っ": "つ", "ゃ": "や", "ゅ": "ゆ", "ょ": "よ"})
O2A = dict(zip("こごそとのぼもろ", "かがさたなばまら"))
A_OF_O = dict(zip("おこごそぞとどのほぼぽもよろ", "あかがさざただなはばぱまやら"))
VOICED = {
    "か": "が", "き": "ぎ", "く": "ぐ", "け": "げ", "こ": "ご",
    "さ": "ざ", "し": "じ", "す": "ず", "せ": "ぜ", "そ": "ぞ",
    "た": "だ", "ち": "ぢじ", "つ": "づず", "て": "で", "と": "ど",
    "は": "ばぱ", "ひ": "びぴ", "ふ": "ぶぷ", "へ": "べぺ", "ほ": "ぼぽ",
}
SUSPICIOUS = set("わいうえおじず")
GYO = {}
for _row, _u in (("かきくけこ", "く"), ("がぎぐげご", "ぐ"), ("さしすせそ", "す"), ("たちつてと", "つ"),
                 ("なにぬねの", "ぬ"), ("ばびぶべぼ", "ぶ"), ("まみむめも", "む"), ("らりるれろ", "る")):
    for _c in _row:
        GYO[_c] = _u
TYPE_GYO = {"カ行": "く", "ガ行": "ぐ", "サ行": "す", "タ行": "つ", "ナ行": "ぬ", "バ行": "ぶ", "マ行": "む", "ラ行": "る"}
ONBIN = {"い": "くぐ", "っ": "るつ", "ん": "むぶぬ", "し": "す"}
WAGYO = {"基本形": ("う", "ふ"), "未然形": ("わ", "は"), "連用形": ("い", "ひ"),
         "仮定形": ("え", "へ"), "命令ｅ": ("え", "へ"), "未然ウ接続": ("お", "は")}
LEMMA_END = {"W5": "う", "I1": "る", "AJA": "い", "AJI": "い"}
ICHIDAN_DEFAULT = {"え": "へ", "い": "い", "じ": "じ"}
ONBIN_SOURCE = "動詞,自立,*,*,五段・ワ行促音便,基本形"
ONBIN_TARGET = "動詞,自立,*,*,五段・ワ行ウ音便,連用タ接続,*"
ONBIN_PAST = "助動詞,*,*,*,特殊・タ,基本形,た"

ENDLEN = {
    "W5": {"基本形": 1, "未然形": 1, "連用形": 1, "連用タ接続": 1, "仮定形": 1, "命令ｅ": 1, "未然ウ接続": 1},
    "G5": {"基本形": 1, "未然形": 1, "連用形": 1, "連用タ接続": 1, "仮定形": 1, "命令ｅ": 1, "未然ウ接続": 1,
           "命令ｉ": 1, "体言接続特殊": 1, "未然特殊": 1, "仮定縮約１": 2},
    "I1": {"基本形": 1, "未然形": 0, "連用形": 0, "仮定形": 1, "命令ｒｏ": 1, "命令ｙｏ": 1, "命令ｅ": 0,
           "未然ウ接続": 1, "仮定縮約１": 2, "体言接続特殊": 1},
    "AJA": {"基本形": 1, "ガル接続": 0, "文語基本形": 1, "未然ヌ接続": 2, "未然ウ接続": 2, "連用タ接続": 2,
            "体言接続": 1, "仮定形": 2, "命令ｅ": 2, "仮定縮約１": 3, "仮定縮約２": 2, "口語基本形-促音便": 1},
    "AJI": {"基本形": 1, "ガル接続": 0, "文語基本形": 0, "未然ヌ接続": 2, "未然ウ接続": 2, "連用タ接続": 2,
            "体言接続": 1, "仮定形": 2, "命令ｅ": 2, "仮定縮約１": 3, "仮定縮約２": 2},
}


def table_rows(path, widths, required, key, unique=True):
    seen = {}
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if not line or line.startswith("#"):
            continue
        fields = line.split("\t")
        if len(fields) not in widths:
            expected = " か ".join(str(width) for width in widths)
            raise SystemExit(f"{path.name}:{number}: 列数が {expected} でない: {line}")
        for index, label in required.items():
            if index < len(fields) and not fields[index]:
                raise SystemExit(f"{path.name}:{number}: {label} が空: {line}")
        if unique:
            value = key(fields)
            if value in seen:
                raise SystemExit(f"{path.name}:{number}: 鍵が {seen[value]} 行目と重複: {line}")
            seen[value] = number
        yield fields


def is_kana(c):
    return "ぁ" <= c <= "ゖ"


def iskanji(c):
    return "一" <= c <= "鿿" or c in "々〆ヶ"


def has_kanji(text):
    return any(iskanji(c) for c in text)


def kana_text(text):
    return all(is_kana(c) or c == "ー" for c in text)


def hira(c):
    if "ァ" <= c <= "ヶ":
        return chr(ord(c) - 0x60)
    return c


def inflects(name):
    f = name.split(",")
    if f[0] in ("動詞", "形容詞"):
        return True
    return f[0] == "助動詞" and f[4] not in ("*", "不変化型")


def wago_like(modern, kyu):
    if "くわ" in kyu or "ぐわ" in kyu or len(modern) != len(kyu):
        return False
    for i, (a, b) in enumerate(zip(modern, kyu)):
        if a == b:
            continue
        if a in "うゃゅょ":
            return False
        if i + 1 < len(modern) and modern[i + 1] == "う":
            return False
    return True


def kana_of(modern, old):
    if len(modern) != len(old):
        return None
    return "".join(b if is_kana(a) and is_kana(b) else a for a, b in zip(modern, old))


def voiced_variants(reading, inner):
    out = [reading]
    if inner and reading and reading[0] in VOICED:
        out.extend(v + reading[1:] for v in VOICED[reading[0]])
    return out


def klass(f):
    t = f[4]
    if t.startswith("五段・ワ行"):
        return "W5"
    if t.startswith("五段"):
        return "G5"
    if t in ("一段", "一段・クレル"):
        return "I1"
    if t == "形容詞・アウオ段":
        return "AJA"
    if t == "形容詞・イ段":
        return "AJI"
    return None


def endlen(k, form, surface):
    if k in ("AJA", "AJI") and form == "連用テ接続":
        return 2 if surface.endswith("くっ") else 1
    return ENDLEN.get(k, {}).get(form)


def godan_lemmas(f, form, stem, tail):
    for key, u in TYPE_GYO.items():
        if f[4].startswith("五段・" + key):
            return [stem + u]
    if form == "連用タ接続":
        return [stem + u for u in ONBIN.get(tail, "")]
    if form in ("体言接続特殊", "未然特殊"):
        return [stem + "る"]
    if tail[:1] in GYO:
        return [stem + GYO[tail[:1]]]
    return []


def pattern(text):
    out = []
    run = None
    for ch in text:
        h = hira(ch)
        if (is_kana(h) or h == "ー") and ch not in "ヶヵ":
            if run:
                out.append(run)
                run = None
            out.append(re.escape(h))
        elif iskanji(ch) or ch.isalnum():
            run = ".+"
        elif run is None:
            run = ".*"
    if run:
        out.append(run)
    return "".join(out)


@functools.lru_cache(maxsize=None)
def matcher(text):
    return re.compile(pattern(text))


def aligned(surface, reading):
    if not surface:
        return not reading
    return matcher(surface).fullmatch(reading) is not None


def alternatives(reading, inner):
    alts = {reading}
    if inner and reading and reading[0] in VOICED:
        for v in VOICED[reading[0]]:
            alts.add(v + reading[1:])
    return "(?:" + "|".join(re.escape(a) for a in alts) + ")"


def unresolved(text, covered):
    for i, (ch, cov) in enumerate(zip(text, covered)):
        if not cov and ch in SUSPICIOUS and (i > 0 or ch in "じず"):
            return True
    return False


class Keys:
    def __init__(self):
        self.table = collections.defaultdict(dict)
        self.longest = 0
        self.firsts = set()
        self.conflicts = []

    def add(self, surface, reading, base):
        known = self.table[surface].get(reading)
        if known is not None:
            if known != base:
                self.conflicts.append((surface, reading, known, base))
            return
        self.table[surface][reading] = base
        self.longest = max(self.longest, len(surface))
        self.firsts.add(surface[0])

    def substitute(self, surface, reading):
        if not any(c in self.firsts for c in surface):
            return surface, [False] * len(surface)
        out = []
        covered = []
        i = 0
        n = len(surface)
        while i < n:
            if surface[i] not in self.firsts:
                out.append(surface[i])
                covered.append(False)
                i += 1
                continue
            hit = None
            for size in range(min(self.longest, n - i), 0, -1):
                cand = self.table.get(surface[i:i + size])
                if not cand:
                    continue
                head = pattern(surface[:i])
                tail = pattern(surface[i + size:])
                for rk, base in cand.items():
                    if re.fullmatch(head + alternatives(rk, i > 0) + tail, reading):
                        hit = (size, base)
                        break
                if hit:
                    break
            if hit:
                out.append(hit[1])
                covered.extend([True] * len(hit[1]))
                i += hit[0]
            else:
                out.append(surface[i])
                covered.append(False)
                i += 1
        return "".join(out), covered


class Deriver:
    def __init__(self, pos, ents, tables, kyu_chars, maruya_chars):
        self.kyu_chars = kyu_chars
        self.maruya_chars = maruya_chars
        self.pos = pos
        self.F = {i: n.split(",") for i, n in pos.items()}
        self.ents = ents
        self.keys = Keys()
        self.exact = collections.defaultdict(list)
        self.public_kana = set()
        for reading, modern, prefix, kyu, maruya in tables["exact"]:
            self.exact[(reading, modern)].append((prefix, kyu, maruya))
            if kana_text(modern):
                self.public_kana.add(modern)
        self.local = {}
        for reading, modern, prefix, kyu, maruya in tables["local"]:
            if kyu and modern not in self.local:
                self.local[modern] = kyu
        self.local_used = collections.Counter()
        self.kana_lemma = {}
        for row in tables["lemmas"]:
            reading, cls, kyu = row[:3]
            maruya = row[3] if len(row) > 3 else kyu
            self.kana_lemma[(reading, cls)] = (kyu, reading if maruya == "-" else maruya)
        self.ichidan = collections.defaultdict(list)
        for final, kyu, suffix in tables["ichidan"]:
            self.ichidan[final].append((suffix, kyu))
        self.alt = None
        self.deferred = {}
        self.still_held = []
        for reading, surface, base in tables["stems"]:
            self.keys.add(surface, reading, base)
        self.jitai = dict(tables["jitai"])
        self.jitai_longest = max((len(k) for k in self.jitai), default=0)
        self.jitai_first = {k[0] for k in self.jitai}
        self.adj_lemmas = set()
        self.kana_dict = set()
        self.words = set()
        for r, l, rr, c, s in ents:
            self.words.add((s, r))
            if l != rr:
                continue
            f = self.F[l]
            if f[5] != "基本形":
                continue
            if f[0] == "形容詞":
                self.adj_lemmas.add((klass(f), s))
            if f[0] in ("動詞", "形容詞") and kana_text(s):
                self.kana_dict.add((klass(f), s))

    def convert(self, text, chars, jitai):
        out = []
        i = 0
        while i < len(text):
            hit = None
            if jitai and text[i] in self.jitai_first:
                for size in range(min(self.jitai_longest, len(text) - i), 1, -1):
                    value = jitai.get(text[i:i + size])
                    if value is not None:
                        hit = (size, value)
                        break
            if hit:
                out.append(hit[1])
                i += hit[0]
            else:
                out.append(chars.get(text[i], text[i]))
                i += 1
        return "".join(out).translate(BIG)

    def fin(self, base):
        return self.convert(base, self.kyu_chars, self.jitai), self.convert(base, self.maruya_chars, None)

    def lookup_exact(self, reading, surface, name, compound=False):
        open_class = compound or (not inflects(name) and not name.startswith("名詞,固有名詞"))
        for key in ((reading, surface), ("*", surface)):
            for prefix, kyu, maruya in self.exact.get(key, []):
                if prefix:
                    if name.startswith(prefix):
                        return kyu, maruya
                elif open_class or not kana_text(surface):
                    return kyu, maruya
        return None

    def supplement(self, reading, surface, name, base, how):
        row = self.local.get(surface)
        if row is None or base != surface:
            return None
        if not kana_text(surface):
            if how == "keys":
                return row, kana_of(surface, row)
            return None
        if how != "kana" or reading != surface or surface in self.public_kana:
            return None
        if name.startswith("名詞,固有名詞") or name.startswith("感動詞") or name.startswith("フィラー"):
            return None
        return row, row if wago_like(surface, row) else None

    def ending(self, k, form, tail):
        if k == "W5":
            rule = WAGYO.get(form)
            if rule and tail == rule[0]:
                return rule[1]
        if form == "未然ウ接続":
            if k in ("AJA", "AJI") and tail == "かろ":
                return "から"
            if k in ("W5", "G5") and tail in O2A:
                return O2A[tail]
        return tail

    def ichidan_final(self, stem, lemma):
        last = stem[-1]
        if last not in ICHIDAN_DEFAULT:
            return last
        best = (0, ICHIDAN_DEFAULT[last])
        for suffix, kyu in self.ichidan.get(last, ()):
            if lemma.endswith(suffix) and len(suffix) > best[0]:
                best = (len(suffix), kyu)
        return best[1]

    def held(self, stem):
        return (
            any(c in SUSPICIOUS for c in stem[1:])
            or stem[:1] in ("い", "え", "お")
            or any(c in "じず" for c in stem)
        )

    def kana_stem(self, k, f, form, stem, tail):
        if k == "G5":
            lemmas = godan_lemmas(f, form, stem, tail)
        else:
            lemmas = [stem + LEMMA_END[k]]
        results = set()
        from_row = False
        for lemma in lemmas:
            row = self.kana_lemma.get((lemma, k))
            if row is not None:
                results.add((row[0][:-1], row[1][:-1]))
                from_row = True
            elif (k, lemma) in self.kana_dict:
                results.add(None if self.held(stem) else (stem, stem))
        if not results:
            results.add(None if self.held(stem) else (stem, stem))
        if len(results) == 1:
            value = next(iter(results))
            if value is not None:
                return value[0], value[1], "kana-lemma" if from_row else "kana-rule"
        return None, None, "kana-held"

    def single_word(self, reading, surface, lid):
        name = self.pos[lid]
        found = self.lookup_exact(reading, surface, name)
        if found and found[0] and found[1]:
            return found[0], found[0].translate(BIG), found[1].translate(BIG), "exact"
        self.alt = None
        base, how = self.base_of(reading, surface, lid)
        kyu, maruya = self.fin(base)
        if self.alt is not None:
            maruya = self.fin(self.alt)[1]
        extra = None if found else self.supplement(reading, surface, name, base, how)
        if extra:
            self.local_used[how] += 1
            kyu = self.fin(extra[0])[0]
            if extra[1] is not None:
                maruya = self.fin(extra[1])[1]
            return extra[1] or surface, kyu, maruya, "local"
        if found:
            if found[0]:
                kyu = found[0].translate(BIG)
                base = found[0]
            if found[1]:
                maruya = found[1].translate(BIG)
            how = "exact"
        return base, kyu, maruya, how

    def base_of(self, reading, surface, lid):
        f = self.F[lid]
        k = klass(f) if f[0] in ("動詞", "形容詞", "助動詞") else None
        form = f[5]
        kana_only = kana_text(surface)
        if k in ("AJA", "AJI") and form == "連用ゴザイ接続":
            return self.gozai(k, surface, reading, kana_only, lid)
        n = endlen(k, form, surface) if k else None
        if k and n is not None and len(surface) > n:
            stem, tail = (surface[:-n], surface[-n:]) if n else (surface, "")
            rstem = reading[:-n] if n else reading
            if kana_only:
                new_stem, other, how = self.kana_stem(k, f, form, stem, tail)
                if new_stem is None:
                    return surface, how
                end = self.ending(k, form, tail)
                if other != new_stem:
                    self.alt = other + end
                return new_stem + end, how
            if k == "I1" and stem[-1] in "えいじ":
                new_stem, cov = self.keys.substitute(stem[:-1], rstem[:-1])
                new_stem += self.ichidan_final(stem, stem + "る")
                cov = cov + [True]
            else:
                new_stem, cov = self.keys.substitute(stem, rstem)
            ruled = new_stem + self.ending(k, form, tail)
            if unresolved(new_stem, cov):
                self.deferred[(reading, lid, surface)] = ruled
                return surface, "held"
            return ruled, "rule"
        volitional = form == "未然ウ接続" or (f[0] == "助動詞" and form == "未然形")
        if volitional and surface[-1] in O2A and len(surface) > 1:
            if kana_only:
                return surface[:-1] + O2A[surface[-1]], "rule"
            stem, cov = self.keys.substitute(surface[:-1], reading[:-1])
            return stem + O2A[surface[-1]], "rule"
        if kana_only:
            return surface, "kana"
        base, cov = self.keys.substitute(surface, reading)
        return base, "keys"

    def gozai(self, k, surface, reading, kana_only, lid):
        if k == "AJI":
            if not (surface.endswith("ゅう") or surface.endswith("ゅぅ")) or len(surface) < 3:
                return surface, "gozai-skip"
            stem, last = surface[:-2], surface[-1]
            rstem = reading[:-2]
        else:
            if len(surface) < 2 or surface[-1] not in "うぅ":
                return surface, "gozai-skip"
            stem, last = surface[:-1], surface[-1]
            rstem = reading[:-1]
            o = stem[-1]
            if o in A_OF_O:
                a = A_OF_O[o]
                with_a = ("AJA", stem[:-1] + a + "い") in self.adj_lemmas
                with_o = ("AJA", stem[:-1] + o + "い") in self.adj_lemmas
                if with_a and not with_o:
                    stem = stem[:-1] + a
                    if rstem.endswith(o):
                        rstem = rstem[:-1] + a
        if kana_only:
            row = self.kana_lemma.get((stem + "い", k))
            if row is not None:
                if row[1] != row[0]:
                    self.alt = row[1][:-1] + last
                return row[0][:-1] + last, "gozai-lemma"
            if self.held(stem):
                return surface, "gozai-held"
            return stem + last, "gozai-rule"
        new_stem, cov = self.keys.substitute(stem, rstem)
        if unresolved(new_stem, cov):
            self.deferred[(reading, lid, surface)] = new_stem + last
            return surface, "gozai-held"
        return new_stem + last, "gozai"

    def add_keys(self, reading, surface, lid, base):
        f = self.F[lid]
        if f[0] != "動詞" or not has_kanji(surface):
            return
        k = klass(f)
        form = f[5]
        if k == "W5" and form in ("基本形", "未然形", "連用形", "仮定形", "命令ｅ"):
            if base != surface:
                self.keys.add(surface, reading, base)
        elif k == "W5" and form == "未然ウ接続":
            if base != surface:
                self.keys.add(surface + "う", reading + "う", base + "う")
        elif k == "I1" and form == "連用形" and surface[-1] in "えいじ":
            self.keys.add(surface, reading, base)

    def split(self, index, reading, surface, lid, rid):
        lefts = []
        for n in range(len(surface) - 1, 0, -1):
            for r1, k1, m1 in index.get((lid, surface[:n]), ()):
                if reading.startswith(r1) and len(r1) < len(reading):
                    lefts.append((n, r1, k1, m1))
        if not lefts:
            lefts.append(None)
        first = None
        for left in lefts:
            start = left[0] if left else 0
            rrest = reading[len(left[1]):] if left else reading
            right = None
            loose = None
            for s in range(start if left else 1, len(surface)):
                for r2, k2, m2 in index.get((rid, surface[s:]), ()):
                    for alt in voiced_variants(r2, s > 0):
                        if s == start:
                            ok = alt == rrest
                        else:
                            ok = rrest.endswith(alt) and len(alt) < len(rrest)
                        rmid = rrest[: len(rrest) - len(alt)]
                        if ok and s > start and iskanji(surface[s - 1]) and is_kana(surface[s]):
                            ok = (surface[start:s], rmid) in self.words
                        if ok:
                            if loose is None:
                                loose = (s, alt, k2, m2)
                            if aligned(surface[start:s], rmid):
                                right = (s, alt, k2, m2)
                                break
                    if right:
                        break
                if right:
                    break
            if first is None:
                first = (left, loose)
            if right or aligned(surface[start:], rrest):
                return left, right
        return first

    def resolve_held(self, result, hows):
        by_form = collections.defaultdict(list)
        for reading, lid, surface in result:
            by_form[(tuple(self.F[lid][:6]), surface)].append((reading, lid))
        unsure = set()
        for key in sorted(self.deferred, key=lambda e: len(e[2])):
            reading, lid, surface = key
            form = tuple(self.F[lid][:6])
            tail = None
            for start in range(1, len(surface)):
                for r2, l2 in by_form.get((form, surface[start:]), ()):
                    if (r2, l2, surface[start:]) in unsure:
                        continue
                    for alt in voiced_variants(r2, True):
                        if reading.endswith(alt) and len(alt) < len(reading):
                            tail = (start, alt, result[(r2, l2, surface[start:])])
                            break
                    if tail:
                        break
                if tail:
                    break
            if tail:
                head, cov = self.keys.substitute(surface[:tail[0]], reading[: len(reading) - len(tail[1])])
                hk, hm = self.fin(head)
                kyu, maruya = hk + tail[2][0], hm + tail[2][1]
                hows["suffix"] += 1
            else:
                kyu, maruya = self.fin(self.deferred[key])
                unsure.add(key)
                self.still_held.append((surface, reading, self.pos[lid]))
            row = self.local.get(surface)
            if row is not None and kyu == self.fin(surface)[0]:
                kyu = self.fin(row)[0]
                merged = kana_of(surface, row)
                if merged is not None:
                    maruya = self.fin(merged)[1]
                self.local_used["held"] += 1
            result[key] = (kyu, maruya)

    def literary(self, singles, result, how_of, hows):
        lemma = {}
        for reading, lid, rid, cost, surface in singles:
            f = self.F[lid]
            if f[0] == "形容詞" and f[5] == "基本形" and klass(f) in ("AJA", "AJI"):
                key = (klass(f), surface, reading)
                if key not in lemma or cost < lemma[key][0]:
                    lemma[key] = (cost, result[(reading, lid, surface)])
        for reading, lid, rid, cost, surface in singles:
            f = self.F[lid]
            if f[0] != "形容詞" or f[4] != "*" or f[5] != "文語基本形" or not surface.endswith("し"):
                continue
            key = (reading, lid, surface)
            if how_of[key] in ("exact", "local"):
                continue
            choices = []
            for cls, stem, rstem, keep in (("AJI", surface, reading, ""), ("AJA", surface[:-1], reading[:-1], "し")):
                found = lemma.get((cls, stem + "い", rstem + "い"))
                if found is not None and all(form.endswith("い") for form in found[1]):
                    choices.append((found[0], tuple(form[:-1] + keep for form in found[1])))
            if not choices:
                continue
            forms = min(choices, key=lambda choice: choice[0])[1]
            if forms != result[key]:
                result[key] = forms
                hows["literary"] += 1

    def onbin_entries(self, singles, result, connect):
        target = next((i for i, n in self.pos.items() if n == ONBIN_TARGET), None)
        past = next((i for i, n in self.pos.items() if n == ONBIN_PAST), None)
        if target is None or past is None:
            return []
        out = []
        seen = set()
        for reading, lid, rid, cost, surface in singles:
            if not self.pos[lid].startswith(ONBIN_SOURCE):
                continue
            key = (reading, lid, surface)
            if key in seen:
                continue
            seen.add(key)
            margin = connect(lid, past) - connect(target, past) - 1
            if margin <= 0:
                continue
            kyu, maruya = (form[:-1] + "う" if form.endswith("ふ") else form for form in result[key])
            out.append((reading, surface, kyu, maruya, lid, target, cost + margin))
        return out

    def run(self, connect=None):
        singles = [e for e in self.ents if e[1] == e[2]]
        inflecting = []
        others = []
        for e in singles:
            f = self.F[e[1]]
            if f[0] == "動詞" and klass(f) in ("W5", "I1") and has_kanji(e[4]):
                inflecting.append(e)
            else:
                others.append(e)
        inflecting.sort(key=lambda e: len(e[4]))
        result = {}
        how_of = {}
        hows = collections.Counter()
        for reading, lid, rid, cost, surface in inflecting:
            base, kyu, maruya, how = self.single_word(reading, surface, lid)
            key = (reading, lid, surface)
            result[key] = (kyu, maruya)
            how_of[key] = how
            hows[how] += 1
            if how != "held":
                self.add_keys(reading, surface, lid, base)
        for reading, lid, rid, cost, surface in others:
            base, kyu, maruya, how = self.single_word(reading, surface, lid)
            key = (reading, lid, surface)
            result[key] = (kyu, maruya)
            how_of[key] = how
            hows[how] += 1
        self.resolve_held(result, hows)
        self.literary(singles, result, how_of, hows)
        del how_of
        index = collections.defaultdict(list)
        for (reading, lid, surface), (kyu, maruya) in result.items():
            index[(lid, surface)].append((reading, kyu, maruya))
        stats = collections.Counter()
        out = []
        for reading, lid, rid, cost, surface in self.ents:
            if lid == rid:
                kyu, maruya = result[(reading, lid, surface)]
                out.append((reading, surface, kyu, maruya, lid, rid, cost))
                continue
            found = self.lookup_exact(reading, surface, self.pos[lid], compound=True)
            if found and found[0] and found[1]:
                out.append((reading, surface, found[0].translate(BIG), found[1].translate(BIG), lid, rid, cost))
                stats["exact"] += 1
                continue
            left, right = self.split(index, reading, surface, lid, rid)
            start = left[0] if left else 0
            rrest = reading[len(left[1]):] if left else reading
            end = right[0] if right else len(surface)
            middle = surface[start:end]
            rmid = rrest[: len(rrest) - len(right[1])] if right else rrest
            mid_base, cov = self.keys.substitute(middle, rmid) if middle else ("", [])
            mk, mm = self.fin(mid_base)
            kyu = (left[2] if left else "") + mk + (right[2] if right else "")
            maruya = (left[3] if left else "") + mm + (right[3] if right else "")
            row = None if found else self.local.get(surface)
            if row is not None and kyu == self.fin(surface)[0]:
                if not kana_text(surface):
                    kyu = self.fin(row)[0]
                    merged = kana_of(surface, row)
                    if merged is not None:
                        maruya = self.fin(merged)[1]
                    self.local_used["compound"] += 1
                elif surface not in self.public_kana:
                    kyu = self.fin(row)[0]
                    if wago_like(surface, row):
                        maruya = self.fin(row)[1]
                    self.local_used["compound"] += 1
            if found:
                if found[0]:
                    kyu = found[0].translate(BIG)
                if found[1]:
                    maruya = found[1].translate(BIG)
                stats["exact"] += 1
            else:
                stats[("L" if left else "-") + ("R" if right else "-") + ("M" if middle else "")] += 1
            out.append((reading, surface, kyu, maruya, lid, rid, cost))
        if connect is not None:
            extra = self.onbin_entries(singles, result, connect)
            stats["onbin-added"] = len(extra)
            out.extend(extra)
        self.stats = stats
        self.hows = hows
        return out


def load_mozc(folder, costs):
    pos = {}
    for line in (folder / "id.def").read_text(encoding="utf-8").splitlines():
        identifier, _, name = line.partition(" ")
        if identifier.isdigit():
            pos[int(identifier)] = name
    ents = []
    for path in sorted(folder.glob("dictionary*.txt")):
        with path.open(encoding="utf-8") as handle:
            for line in handle:
                f = line.rstrip("\n").split("\t")
                if len(f) != 5 or not f[0] or not f[4]:
                    continue
                ents.append((f[0], int(f[1]), int(f[2]), costs.get((f[0], f[4]), int(f[3])), f[4]))
    return pos, ents


def load_connection(folder):
    with (folder / "connection.txt").open(encoding="utf-8") as handle:
        size = int(handle.readline())
        values = array.array("h", (int(line) for line in handle if line.strip()))
    if len(values) != size * size:
        raise SystemExit(f"connection.txt: {len(values)} != {size * size}")
    return size, values


def load_chars(path):
    kyu = {}
    maruya = {}
    rows = table_rows(path, (3,), {0: "字", 1: "旧字", 2: "丸谷式"}, lambda f: f[0])
    for char, old, maru in rows:
        if old != "-":
            kyu[char] = old
        if maru != "-":
            maruya[char] = maru
    return kyu, maruya


def exact_rows(path, unique):
    out = []
    rows = table_rows(path, (5,), {0: "読み", 1: "見出し"}, lambda f: (f[0], f[1], f[2]), unique)
    for reading, modern, pos, kyu, maruya in rows:
        out.append((reading, modern, pos, None if kyu == "-" else kyu, None if maruya == "-" else maruya))
    return out


def load_tables(local):
    local_rows = []
    if local is not None:
        for name in ("vocab.tsv", "overrides.tsv"):
            path = local / name
            if path.is_file():
                local_rows.extend(exact_rows(path, unique=False))
    if local_rows:
        print("local/ の語彙を使つた。配布物には含めないこと", file=sys.stderr)
    return {
        "exact": exact_rows(DATA / "ortho.tsv", unique=True),
        "lemmas": [tuple(r) for r in table_rows(
            DATA / "lemmas.tsv", (3, 4), {0: "読み", 1: "活用の型", 2: "旧かな", 3: "丸谷式"}, lambda f: (f[0], f[1]))],
        "stems": [tuple(r) for r in table_rows(
            DATA / "stems.tsv", (3,), {0: "読み", 1: "表記", 2: "旧かな"}, lambda f: (f[0], f[1]))],
        "ichidan": [tuple(r) for r in table_rows(
            DATA / "ichidan.tsv", (3,), {0: "語幹末", 1: "旧かな", 2: "原形の末尾"}, lambda f: (f[0], f[2]))],
        "jitai": [tuple(r) for r in table_rows(
            DATA / "jitai.tsv", (2,), {0: "見出し", 1: "旧字体"}, lambda f: f[0])],
        "local": local_rows,
    }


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
        value = (len(self.blob), len(encoded))
        self.blob += encoded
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
        entries_blob += struct.pack("<IHHIHHIHHHHI", modern_off, modern_len, 0, kyu_off, kyu_len, 0,
                                    maruya_off, maruya_len, 0, lid, rid, cost)
    index_blob = bytearray()
    for reading, first, count in index:
        offset, length = strings.put(reading)
        index_blob += struct.pack("<IHHII", offset, length, 0, first, count)
    entry_at = 28
    index_at = entry_at + len(entries_blob)
    string_at = index_at + len(index_blob)
    header = struct.pack("<4sIIIIII", b"MNXF", 1, len(records), len(index), entry_at, index_at, string_at)
    data = header + entries_blob + index_blob + bytes(strings.blob)
    path.write_bytes(data)
    return len(data)


def write_connection(path, size, values):
    if sys.byteorder != "little":
        values = array.array("h", values)
        values.byteswap()
    path.write_bytes(struct.pack("<4sI", b"MNXC", size) + values.tobytes())


SHIMAU_RENYOU = "動詞,非自立,*,*,五段・ワ行促音便,連用形,しまう"
CONTRACTIONS = (
    ("ちゃ", "動詞,非自立,*,*,五段・ワ行促音便,連用形,ちゃう"),
    ("じゃ", "動詞,非自立,*,*,五段・ワ行促音便,連用形,じゃう"),
)
NO_CONNECTION = 30000


def connects_after_shimau(name):
    f = name.split(",")
    if f[0] in ("記号", "BOS/EOS"):
        return True
    if f[0] == "助動詞":
        return f[4] == "特殊・タイ" or (f[4] == "特殊・マス" and f[5] != "未然形" and f[6] != "やす")
    if f[0] in ("動詞", "形容詞"):
        return f[1] == "非自立"
    if f[0] == "名詞":
        return (f[1] == "接尾" and f[2] in ("助動詞語幹", "形容動詞語幹")) or f[1] == "特殊"
    return f[0] == "助詞" and (f[1], f[6]) in (("終助詞", "な"), ("格助詞", "に"))


def install_contractions(pos, size, values, records):
    ids = {name: i for i, name in pos.items()}
    shimau = ids[SHIMAU_RENYOU]
    chau = ids[CONTRACTIONS[0][1]]
    after = [
        min(values[shimau * size + x], values[chau * size + x])
        if connects_after_shimau(pos[x])
        else NO_CONNECTION
        for x in range(size)
    ]
    added = collections.defaultdict(list)
    for head, name in CONTRACTIONS:
        particle = ids["助詞,接続助詞,*,*,*,*," + head]
        own = ids[name]
        for x, cost in enumerate(after):
            values[own * size + x] = cost
        form = "連用タ接続" if head == "じゃ" else "連用"
        for left in range(size):
            left_name = pos[left]
            if left_name.startswith("BOS/EOS") or (left_name.startswith("動詞,") and form in left_name):
                values[left * size + own] = min(values[left * size + own], values[left * size + particle])
            elif head == "じゃ":
                values[left * size + own] = NO_CONNECTION
        for reading, surface, kyu, maruya, lid, rid, cost in records:
            if rid == particle and pos[lid].startswith("動詞,"):
                added[(reading + "い", surface + "い")].append((kyu + "ひ", maruya + "ひ", lid, own, cost))
    for at, (reading, surface, kyu, maruya, lid, rid, cost) in enumerate(records):
        for entry in added.get((reading, surface), ()):
            if entry[2:4] == (lid, rid):
                records[at] = (reading, surface, kyu, maruya, lid, rid, min(cost, entry[4]))
    known = {(row[0], row[1]) for row in records}
    for (reading, surface), entries in added.items():
        if (reading, surface) in known:
            continue
        for kyu, maruya, lid, rid, cost in entries:
            records.append((reading, surface, kyu, maruya, lid, rid, cost))


def main():
    local = ROOT / "local"
    if not local.is_dir():
        local = None

    costs = {(f[0], f[1]): int(f[2]) for f in table_rows(
        DATA / "costs.tsv", (3,), {0: "読み", 1: "見出し", 2: "コスト"}, lambda f: (f[0], f[1]))}
    pos, ents = load_mozc(MOZC, costs)
    kyu_chars, maruya_chars = load_chars(DATA / "chars.tsv")
    deriver = Deriver(pos, ents, load_tables(local), kyu_chars, maruya_chars)
    connection_size, values = load_connection(MOZC)
    connect = lambda rid, lid: max(values[rid * connection_size + lid], 0)
    records = deriver.run(connect=connect)
    install_contractions(pos, connection_size, values, records)

    changed = sum(1 for row in records if row[2] != row[1] or row[3] != row[1])
    print(f"entries {len(records)}  changed {changed} ({changed / len(records):.1%})")

    size = write_forms(DATA / "forms.bin", records)
    print(f"forms.bin {size / 1048576:.1f} MiB")

    write_connection(DATA / "connection.bin", connection_size, values)
    print(f"connection.bin {connection_size}x{connection_size}")

    conflicts = deriver.keys.conflicts
    print(f"key conflicts {len(conflicts)}", file=sys.stderr)
    for conflict in conflicts[:5]:
        print(f"  {conflict}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
