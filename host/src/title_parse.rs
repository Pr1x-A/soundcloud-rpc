// Разбор названия трека SoundCloud вида «Исполнитель - Название».
//
// Разделители-кандидаты ищутся правилами, затем небольшая сеть
// (12 признаков -> 6 tanh-нейронов -> sigmoid) оценивает, является ли
// кандидат границей между исполнителем и названием.
// Веса получены скриптом tools/train_title_split_nn.mjs; порядок признаков
// должен совпадать со скриптом.

use std::collections::HashSet;

const SPACED_SEPS: [(&str, f32); 8] = [
    (" // ", 0.75),
    (" - ", 1.0),
    (" – ", 1.0),
    (" — ", 1.0),
    (" ― ", 1.0),
    (" − ", 1.0),
    (" | ", 0.9),
    (" / ", 0.5),
];

const LEFT_KW: [&str; 11] = [
    "remix", "prod", "mix", "version", "official", "lyrics", "премьера", "слив", "mashup",
    "bootleg", "edit",
];
const RIGHT_KW: [&str; 16] = [
    "remix", "prod", "mix", "version", "official", "lyrics", "премьера", "слив", "mashup",
    "bootleg", "edit", "feat", "slowed", "sped", "nightcore", "bass boosted",
];

// Исполнители, по которым можно понять обратный порядок «Трек - Исполнитель».
// Список намеренно небольшой: он используется только как подсказка, когда
// загрузчик не совпадает ни с одной из частей названия.
const KNOWN_ARTISTS: &[&str] = &[
    "Duster", "Sweet Trip", "Slowdive", "My Bloody Valentine", "Radiohead", "Nirvana", "Queen",
    "Metallica", "Rammstein", "Muse", "Linkin Park", "System of a Down", "Imagine Dragons",
    "Twenty One Pilots", "Panic! At The Disco", "Fall Out Boy", "Green Day", "Paramore",
    "The Strokes", "Interpol", "Arctic Monkeys", "Tame Impala", "Mac DeMarco", "The Neighbourhood",
    "Cigarettes After Sex", "Mitski", "Alex G", "Elliott Smith", "Car Seat Headrest",
    "Title Fight", "Basement", "Superheaven", "Fleshwater", "Julie", "Wisp", "Quannnic",
    "Glare", "Trauma Ray", "Deftones", "Korn", "Slipknot", "Placebo", "Joy Division",
    "New Order", "The Cure", "Depeche Mode", "The Smiths", "Pink Floyd", "Led Zeppelin",
    "The Doors", "The Rolling Stones", "Oasis", "Blur", "The Verve", "Pulp", "Suede",
    "Aphex Twin", "Boards of Canada", "Massive Attack", "Portishead", "Björk",
    "Lana Del Rey", "Frank Ocean", "Tyler, The Creator", "Kendrick Lamar", "Kanye West",
    "Travis Scott", "Playboi Carti", "The Weeknd", "Billie Eilish", "Daft Punk",
    "AC / DC", "Guns N' Roses", "A$AP Rocky", "21 Savage", "XXXTENTACION",
    "Кино", "Сплин", "Земфира", "Мумий Тролль", "Би-2", "Ленинград", "Король и Шут",
    "Агата Кристи", "Наутилус Помпилиус", "Сектор Газа", "Ария", "ДДТ", "Аквариум",
    "Молчат Дома", "Где Фантом?", "Автоспорт", "Тима Белорусских", "Скриптонит",
    "MiyaGi & Andy Panda", "Пошлая Молли", "Каспийский Груз", "Нервы", "ЛСП", "МУККА",
    "три дня дождя", "Джизус", "Zivert", "ANIVAR", "Bones", "Eminem", "Soda Luv", "Корж",
    "Arcane", "IC3PEAK", "FACE", "Oxxxymiron", "Noize MC", "The Kid LAROI", "Juice WRLD",
];

// --- Веса, экспортированные tools/train_title_split_nn.mjs ---
const W1: [[f32; 12]; 6] = [
    [-1.618406, 0.807412, 1.642313, -0.616538, 0.058390, 0.907762, -0.220882, -0.350651, 1.989423, -0.190852, -0.498546, 1.603905],
    [0.446939, -0.714095, 2.848129, -0.904341, 0.844237, -0.828201, 0.081542, 0.048109, 1.765993, -0.900991, 0.051952, -0.311694],
    [1.528723, -0.179729, 1.461988, 0.108442, 1.254278, -0.870686, -0.116959, 0.065807, -1.430243, -0.202059, 0.406512, -1.648271],
    [-0.864984, 0.632306, 0.767396, -0.112135, -0.231121, 0.613943, 0.068689, -0.237996, 0.700958, -0.120353, 0.068419, 0.383379],
    [-0.054599, 0.505715, -2.657691, 0.886820, -0.791169, 0.682339, 0.367157, -0.368951, -2.108989, 0.877858, -0.235040, -0.665286],
    [-1.781868, 0.443768, -1.099960, -0.442795, 3.061368, 0.759671, -0.544277, -0.135048, 1.792971, 0.225426, -0.265017, 1.263237],
];
const B1: [f32; 6] = [0.568134, -1.080550, -0.161249, 0.279632, 0.955420, 0.403094];
const W2: [f32; 6] = [-3.879986, -3.551635, 3.385509, -1.616422, 3.458966, -4.146134];
const B2: f32 = -0.173352;

struct Candidate {
    left: String,
    right: String,
    strength: f32,
    spaced: f32,
}

fn match_spaced(chars: &[char], i: usize) -> Option<(usize, f32)> {
    for (sep, strength) in SPACED_SEPS {
        let mut count = 0usize;
        let mut ok = true;
        for sc in sep.chars() {
            if i + count >= chars.len() || chars[i + count] != sc {
                ok = false;
                break;
            }
            count += 1;
        }
        if ok {
            return Some((count, strength));
        }
    }
    None
}

fn valid_parts(left: &str, right: &str) -> bool {
    let lc = left.chars().count();
    let rc = right.chars().count();
    if lc == 0 || lc > 64 || rc == 0 || rc > 200 {
        return false;
    }
    left.chars().any(|c| c.is_alphabetic()) && right.chars().any(|c| c.is_alphanumeric())
}

fn find_candidates(text: &str) -> Vec<Candidate> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        let mut matched: Option<(usize, f32, f32)> = None;
        if let Some((len, strength)) = match_spaced(&chars, i) {
            matched = Some((len, strength, 1.0));
        } else if (chars[i] == '–' || chars[i] == '—') && i > 0 && i + 1 < chars.len() {
            let prev = chars[i - 1];
            let next = chars[i + 1];
            if !prev.is_whitespace() && !next.is_whitespace() {
                matched = Some((1, 0.9, 0.0));
            }
        }
        if let Some((len, strength, spaced)) = matched {
            let left: String = chars[..i].iter().collect::<String>().trim().to_string();
            let right: String = chars[i + len..].iter().collect::<String>().trim().to_string();
            if valid_parts(&left, &right) {
                out.push(Candidate {
                    left,
                    right,
                    strength,
                    spaced,
                });
            }
            i += len;
        } else {
            i += 1;
        }
    }
    out
}

fn tokens(s: &str) -> HashSet<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(|t| t.to_string())
        .collect()
}

fn similarity(a: &str, b: &str) -> f32 {
    let ta = tokens(a);
    let tb = tokens(b);
    if ta.is_empty() || tb.is_empty() {
        return 0.0;
    }
    let hit = ta.iter().filter(|t| tb.contains(*t)).count() as f32;
    (hit / ta.len() as f32).max(hit / tb.len() as f32)
}

fn has_numbering_prefix(left: &str) -> bool {
    let t = left.trim_start();
    let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 || digits > 2 {
        return false;
    }
    let rest: String = t.chars().skip(digits).collect();
    matches!(
        rest.trim_start().chars().next(),
        Some('.') | Some(')') | Some(']')
    )
}

fn features(c: &Candidate, uploader: &str) -> [f32; 12] {
    let left = &c.left;
    let right = &c.right;
    let lower_l = left.to_lowercase();
    let lower_r = right.to_lowercase();
    let last = left.trim_end().chars().last();
    let name_like = matches!(
        last,
        Some('?') | Some('!') | Some('»') | Some('”') | Some('"') | Some('\'') | Some('&')
    ) || left.contains('&');
    let left_len = left.chars().count() as f32;
    let right_len = right.chars().count() as f32;

    [
        c.strength,
        c.spaced,
        left_len.min(40.0) / 40.0,
        right_len.min(80.0) / 80.0,
        if find_candidates(left).is_empty() { 0.0 } else { 1.0 },
        if find_candidates(right).is_empty() { 0.0 } else { 1.0 },
        if name_like { 1.0 } else { 0.0 },
        if has_numbering_prefix(left) { 1.0 } else { 0.0 },
        if LEFT_KW.iter().any(|k| lower_l.contains(k)) { 1.0 } else { 0.0 },
        if RIGHT_KW.iter().any(|k| lower_r.contains(k)) { 1.0 } else { 0.0 },
        similarity(left, uploader),
        similarity(right, uploader),
    ]
}

fn predict(f: &[f32; 12]) -> f32 {
    let mut z_out = B2;
    for j in 0..6 {
        let mut z = B1[j];
        for i in 0..12 {
            z += W1[j][i] * f[i];
        }
        z_out += W2[j] * z.tanh();
    }
    1.0 / (1.0 + (-z_out).exp())
}

/// Если в названии уверенно распознана пара «Исполнитель - Название»,
/// возвращает (исполнитель, название), иначе None.
pub fn split_artist_title(title: &str, uploader: &str) -> Option<(String, String)> {
    let mut best: Option<(f32, String, String)> = None;
    for c in find_candidates(title) {
        let (artist, track) = if should_swap_orientation(&c.left, &c.right, uploader) {
            (c.right.clone(), c.left.clone())
        } else {
            (c.left.clone(), c.right.clone())
        };
        // Сеть обучена на порядке «Исполнитель - Название», поэтому проверяем
        // разделитель уже в правильной ориентации.
        let oriented = Candidate {
            left: artist.clone(),
            right: track.clone(),
            strength: c.strength,
            spaced: c.spaced,
        };
        let p = predict(&features(&oriented, uploader));
        if p >= 0.5 && best.as_ref().map(|(bp, _, _)| p > *bp).unwrap_or(true) {
            best = Some((p, artist, track));
        }
    }
    best.map(|(_, artist, track)| (artist, track))
}

fn normalize_name(s: &str) -> String {
    let mut out = String::new();
    let mut pending_space = false;
    for ch in s.chars() {
        if ch.is_alphanumeric() {
            if pending_space && !out.is_empty() {
                out.push(' ');
            }
            for lower in ch.to_lowercase() {
                out.push(lower);
            }
            pending_space = false;
        } else {
            pending_space = true;
        }
    }
    out
}

fn is_known_artist(s: &str) -> bool {
    let name = normalize_name(s);
    !name.is_empty()
        && KNOWN_ARTISTS
            .iter()
            .any(|artist| normalize_name(artist) == name)
}

/// Обычно исполнитель стоит слева. Но загрузчики иногда пишут
/// «Трек - Исполнитель»; тогда сторону подсказывает ник загрузчика
/// или список известных исполнителей.
fn should_swap_orientation(left: &str, right: &str, uploader: &str) -> bool {
    let sim_left = similarity(left, uploader);
    let sim_right = similarity(right, uploader);
    if sim_right >= 0.5 && sim_right > sim_left {
        true
    } else if sim_left >= 0.5 && sim_left > sim_right {
        false
    } else {
        is_known_artist(right) && !is_known_artist(left)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(t: &str, u: &str) -> Option<(String, String)> {
        split_artist_title(t, u)
    }

    #[test]
    fn splits_artist_dash_title() {
        assert_eq!(
            split("Где Фантом? - Старик", "жаворонок кишок"),
            Some(("Где Фантом?".into(), "Старик".into()))
        );
        assert_eq!(
            split("Linkin Park - In the End", "Linkin Park"),
            Some(("Linkin Park".into(), "In the End".into()))
        );
        assert_eq!(
            split("MiyaGi & Andy Panda — Utopia", "MiyaGi"),
            Some(("MiyaGi & Andy Panda".into(), "Utopia".into()))
        );
        assert_eq!(
            split("Каспийский Груз – Тает лёд", "Каспийский Груз"),
            Some(("Каспийский Груз".into(), "Тает лёд".into()))
        );
        assert_eq!(
            split("Artist | Title", "some label"),
            Some(("Artist".into(), "Title".into()))
        );
        assert_eq!(
            split("Artist—Title", "Artist"),
            Some(("Artist".into(), "Title".into()))
        );
    }

    #[test]
    fn keeps_single_title() {
        assert_eq!(split("Я не буду спать", "Автоспорт"), None);
        assert_eq!(split("AC / DC", "AC/DC"), None);
        assert_eq!(split("25 - 30", "Someone"), None);
        assert_eq!(split("Prod. by Noxi - Some Track", "Noxi"), None);
    }

    #[test]
    fn handles_nested_dash_and_slash() {
        assert_eq!(
            split("AC / DC - Back in Black", "AC/DC"),
            Some(("AC / DC".into(), "Back in Black".into()))
        );
        assert_eq!(
            split("Artist - Title - Remix", "Artist"),
            Some(("Artist".into(), "Title - Remix".into()))
        );
        assert_eq!(
            split("Artist - Title (Prod. by Noxi)", "Artist"),
            Some(("Artist".into(), "Title (Prod. by Noxi)".into()))
        );
    }

    #[test]
    fn handles_reversed_title_and_artist() {
        assert_eq!(
            split("orbitron - duster", "ivn"),
            Some(("duster".into(), "orbitron".into()))
        );
        assert_eq!(
            split("Orbitron - Duster", "Duster Official"),
            Some(("Duster".into(), "Orbitron".into()))
        );
        assert_eq!(
            split("Duster - Orbitron", "ivn"),
            Some(("Duster".into(), "Orbitron".into()))
        );
    }

    #[test]
    fn keeps_readme_examples() {
        assert_eq!(
            split("The Beatles - And I Love Her", "ECORADIOCHILE"),
            Some(("The Beatles".into(), "And I Love Her".into()))
        );
        assert_eq!(
            split("Дайте танк (!) - утро", "dsh.dv"),
            Some(("Дайте танк (!)".into(), "утро".into()))
        );
    }
}
