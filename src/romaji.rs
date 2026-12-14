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

pub fn to_kana(input: &str) -> String {
    to_kana_impl(input, true)
}

pub fn to_kana_variants(input: &str) -> Vec<String> {
    let primary = to_kana_impl(input, true);
    let alternative = to_kana_impl(input, false);
    if alternative != primary {
        vec![primary, alternative]
    } else {
        vec![primary]
    }
}

fn to_kana_impl(input: &str, nn_split: bool) -> String {
    let characters: Vec<char> = input.chars().collect();
    let mut output = String::new();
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
                    output.push('ん');
                    if nn_split && after.is_some_and(|next| is_vowel(next) || next == 'y') {
                        position += 1;
                    } else {
                        position += 2;
                    }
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

    output
}
