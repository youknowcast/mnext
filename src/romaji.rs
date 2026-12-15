const TABLE: &[(&str, &str)] = &[
    ("sya", "しゃ"),
    ("syu", "しゅ"),
    ("syo", "しょ"),
    ("tya", "ちゃ"),
    ("tyi", "ちぃ"),
    ("tyu", "ちゅ"),
    ("tye", "ちぇ"),
    ("tyo", "ちょ"),
    ("cya", "ちゃ"),
    ("cyi", "ちぃ"),
    ("cyu", "ちゅ"),
    ("cye", "ちぇ"),
    ("cyo", "ちょ"),
    ("zya", "じゃ"),
    ("zyu", "じゅ"),
    ("zyo", "じょ"),
    ("dya", "ぢゃ"),
    ("dyi", "ぢぃ"),
    ("dyu", "ぢゅ"),
    ("dye", "ぢぇ"),
    ("dyo", "ぢょ"),
    ("xya", "ゃ"),
    ("xyu", "ゅ"),
    ("xyo", "ょ"),
    ("xtu", "っ"),
    ("lya", "ゃ"),
    ("lyu", "ゅ"),
    ("lyo", "ょ"),
    ("ltu", "っ"),
    ("xwa", "ゎ"),
    ("lwa", "ゎ"),
    ("kya", "きゃ"),
    ("kyu", "きゅ"),
    ("kyo", "きょ"),
    ("sha", "しゃ"),
    ("shu", "しゅ"),
    ("sho", "しょ"),
    ("cha", "ちゃ"),
    ("chu", "ちゅ"),
    ("cho", "ちょ"),
    ("nya", "にゃ"),
    ("nyu", "にゅ"),
    ("nyo", "にょ"),
    ("hya", "ひゃ"),
    ("hyu", "ひゅ"),
    ("hyo", "ひょ"),
    ("mya", "みゃ"),
    ("myu", "みゅ"),
    ("myo", "みょ"),
    ("rya", "りゃ"),
    ("ryu", "りゅ"),
    ("ryo", "りょ"),
    ("gya", "ぎゃ"),
    ("gyu", "ぎゅ"),
    ("gyo", "ぎょ"),
    ("ja", "じゃ"),
    ("ju", "じゅ"),
    ("jo", "じょ"),
    ("jya", "じゃ"),
    ("jyu", "じゅ"),
    ("jyo", "じょ"),
    ("bya", "びゃ"),
    ("byu", "びゅ"),
    ("byo", "びょ"),
    ("pya", "ぴゃ"),
    ("pyu", "ぴゅ"),
    ("pyo", "ぴょ"),
    ("shi", "し"),
    ("chi", "ち"),
    ("tsu", "つ"),
    ("si", "し"),
    ("ti", "ち"),
    ("tu", "つ"),
    ("hu", "ふ"),
    ("zi", "じ"),
    ("di", "ぢ"),
    ("du", "づ"),
    ("va", "ゔぁ"),
    ("vi", "ゔぃ"),
    ("vu", "ゔ"),
    ("ve", "ゔぇ"),
    ("vo", "ゔぉ"),
    ("qa", "くぁ"),
    ("qi", "くぃ"),
    ("qe", "くぇ"),
    ("qo", "くぉ"),
    ("je", "じぇ"),
    ("xa", "ぁ"),
    ("xi", "ぃ"),
    ("xu", "ぅ"),
    ("xe", "ぇ"),
    ("xo", "ぉ"),
    ("la", "ぁ"),
    ("li", "ぃ"),
    ("lu", "ぅ"),
    ("le", "ぇ"),
    ("lo", "ぉ"),
    ("wi", "うぃ"),
    ("we", "うぇ"),
    ("ka", "か"),
    ("ki", "き"),
    ("ku", "く"),
    ("ke", "け"),
    ("ko", "こ"),
    ("sa", "さ"),
    ("su", "す"),
    ("se", "せ"),
    ("so", "そ"),
    ("ta", "た"),
    ("te", "て"),
    ("to", "と"),
    ("na", "な"),
    ("ni", "に"),
    ("nu", "ぬ"),
    ("ne", "ね"),
    ("no", "の"),
    ("ha", "は"),
    ("hi", "ひ"),
    ("thi", "てぃ"),
    ("dhi", "でぃ"),
    ("twu", "とぅ"),
    ("dwu", "どぅ"),
    ("she", "しぇ"),
    ("che", "ちぇ"),
    ("tsa", "つぁ"),
    ("tsi", "つぃ"),
    ("tse", "つぇ"),
    ("tso", "つぉ"),
    ("fa", "ふぁ"),
    ("fi", "ふぃ"),
    ("fu", "ふ"),
    ("fe", "ふぇ"),
    ("fo", "ふぉ"),
    ("he", "へ"),
    ("ho", "ほ"),
    ("ma", "ま"),
    ("mi", "み"),
    ("mu", "む"),
    ("me", "め"),
    ("mo", "も"),
    ("ya", "や"),
    ("yu", "ゆ"),
    ("yo", "よ"),
    ("ra", "ら"),
    ("ri", "り"),
    ("ru", "る"),
    ("re", "れ"),
    ("ro", "ろ"),
    ("wa", "わ"),
    ("wo", "を"),
    ("ga", "が"),
    ("gi", "ぎ"),
    ("gu", "ぐ"),
    ("ge", "げ"),
    ("go", "ご"),
    ("za", "ざ"),
    ("ji", "じ"),
    ("zu", "ず"),
    ("ze", "ぜ"),
    ("zo", "ぞ"),
    ("da", "だ"),
    ("de", "で"),
    ("do", "ど"),
    ("ba", "ば"),
    ("bi", "び"),
    ("bu", "ぶ"),
    ("be", "べ"),
    ("bo", "ぼ"),
    ("pa", "ぱ"),
    ("pi", "ぴ"),
    ("pu", "ぷ"),
    ("pe", "ぺ"),
    ("po", "ぽ"),
    ("f", "ふ"),
    ("a", "あ"),
    ("i", "い"),
    ("u", "う"),
    ("e", "え"),
    ("o", "お"),
    ("-", "ー"),
];

fn lookup(input: &str) -> Option<&'static str> {
    TABLE
        .iter()
        .find(|(romaji, _)| *romaji == input)
        .map(|(_, kana)| *kana)
}

fn is_vowel(value: char) -> bool {
    matches!(value, 'a' | 'i' | 'u' | 'e' | 'o')
}

fn is_consonant(value: char) -> bool {
    value.is_ascii_alphabetic() && !is_vowel(value)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NnSite {
    pub anchor: usize,
    pub primary: bool,
    primary_tail: &'static str,
    alternate_tail: &'static str,
}

impl NnSite {
    pub fn current_tail(&self) -> &'static str {
        if self.primary {
            self.primary_tail
        } else {
            self.alternate_tail
        }
    }

    pub fn other_tail(&self) -> &'static str {
        if self.primary {
            self.alternate_tail
        } else {
            self.primary_tail
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadingState {
    pub reading: String,
    pub sites: Vec<NnSite>,
}

impl ReadingState {
    pub fn toggle(&self, index: usize) -> Option<ReadingState> {
        let site = self.sites.get(index)?;
        let current_tail = site.current_tail();
        let other_tail = site.other_tail();
        let tail_begin = site.anchor + 'ん'.len_utf8();
        let tail_end = tail_begin + current_tail.len();
        if self.reading.get(tail_begin..tail_end) != Some(current_tail) {
            return None;
        }
        let mut reading = String::with_capacity(
            self.reading.len() + other_tail.len().saturating_sub(current_tail.len()),
        );
        reading.push_str(&self.reading[..tail_begin]);
        reading.push_str(other_tail);
        reading.push_str(&self.reading[tail_end..]);

        let shift = other_tail.len() as isize - current_tail.len() as isize;
        let mut sites = self.sites.clone();
        for (position, value) in sites.iter_mut().enumerate() {
            if position == index {
                value.primary = !value.primary;
            } else if value.anchor > site.anchor {
                value.anchor = (value.anchor as isize + shift) as usize;
            }
        }
        Some(ReadingState { reading, sites })
    }
}

pub fn to_kana(input: &str) -> String {
    to_kana_state(input, &[]).reading
}

pub fn to_kana_variants(input: &str) -> Vec<String> {
    let primary = to_kana_state(input, &[]);
    let alternative = to_kana_state(input, &vec![false; primary.sites.len()]);
    if alternative.reading != primary.reading {
        vec![primary.reading, alternative.reading]
    } else {
        vec![primary.reading]
    }
}

pub fn to_kana_state(input: &str, choices: &[bool]) -> ReadingState {
    let characters: Vec<char> = input.chars().collect();
    let mut output = String::new();
    let mut sites: Vec<NnSite> = Vec::new();
    let mut position = 0;

    while position < characters.len() {
        let current = characters[position];

        if is_consonant(current) && current != 'n' && characters.get(position + 1) == Some(&current)
        {
            output.push('っ');
            position += 1;
            continue;
        }

        if current == 'n' {
            match characters.get(position + 1) {
                None => {
                    output.push('ん');
                    position += 1;
                    continue;
                }
                Some('n') => {
                    let after = characters.get(position + 2).copied();
                    let following = characters.get(position + 3).copied();
                    if let Some((primary_tail, alternate_tail)) =
                        after.and_then(|value| nn_tails(value, following))
                    {
                        let primary = choices.get(sites.len()).copied().unwrap_or(true);
                        let anchor = output.len();
                        output.push('ん');
                        sites.push(NnSite {
                            anchor,
                            primary,
                            primary_tail,
                            alternate_tail,
                        });
                        if primary {
                            position += 1;
                        } else {
                            position += 2;
                        }
                        continue;
                    }
                    output.push('ん');
                    position += 2;
                    continue;
                }
                Some('\'') => {
                    output.push('ん');
                    position += 2;
                    continue;
                }
                Some(&next) if !is_vowel(next) && next != 'y' => {
                    output.push('ん');
                    position += 1;
                    continue;
                }
                _ => {}
            }
        }

        let mut taken = 0;
        for size in (1..=3).rev() {
            if position + size > characters.len() {
                continue;
            }
            let candidate: String = characters[position..position + size].iter().collect();
            if let Some(kana) = lookup(&candidate) {
                output.push_str(kana);
                taken = size;
                break;
            }
        }

        if taken == 0 {
            output.push(current);
            taken = 1;
        }
        position += taken;
    }

    ReadingState {
        reading: output,
        sites,
    }
}

fn nn_tails(after: char, following: Option<char>) -> Option<(&'static str, &'static str)> {
    match (after, following) {
        ('a', _) => Some(("な", "あ")),
        ('i', _) => Some(("に", "い")),
        ('u', _) => Some(("ぬ", "う")),
        ('e', _) => Some(("ね", "え")),
        ('o', _) => Some(("の", "お")),
        ('y', Some('a')) => Some(("にゃ", "や")),
        ('y', Some('u')) => Some(("にゅ", "ゆ")),
        ('y', Some('o')) => Some(("にょ", "よ")),
        _ => None,
    }
}
