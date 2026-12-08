use regex::Regex;
use std::sync::LazyLock;

// Some sellers concatenate Japanese model names without punctuation.
static JAPANESE_LABEL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[\p{Hiragana}\p{Katakana}\p{Han}ー]+$").unwrap());

static SALE_PREFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^sale[^\p{L}\p{N}]+").unwrap());

static VERSION_SUFFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\s+(?:v(?:er\.?)?\s*)?[0-9]+(?:\.[0-9]+)+$").unwrap());

// A blank ID records a verified bilingual name without attributing it to a specific listing.
// One product may also sell several models.
pub(super) struct Model {
    id: &'static str,
    pub local: &'static str,
    pub english: &'static str,
    aliases: Vec<&'static str>,
}
static MODELS: LazyLock<Vec<Model>> = LazyLock::new(|| {
    include_str!("../avatar_models.tsv")
        .lines()
        .map(|row| {
            let (id, names) = row.split_once('\t').expect("model ID");
            let (local, english) = names.split_once('\t').expect("bilingual name");
            let mut spellings = english.split('\t');
            let english = spellings.next().expect("English name");
            Model {
                id,
                local,
                english,
                aliases: spellings.collect(),
            }
        })
        .collect()
});

pub(super) fn by_label(label: &str) -> Option<&'static Model> {
    let exact = |m: &&Model| m.local == label || m.english == label || m.aliases.contains(&label);
    let mut exact_matches = MODELS.iter().filter(exact);
    if let Some(first) = exact_matches.next() {
        return exact_matches.next().is_none().then_some(first);
    }
    let mut folded = MODELS
        .iter()
        .filter(|m| m.english.eq_ignore_ascii_case(label));
    let first = folded.next()?;
    folded.next().is_none().then_some(first)
}

pub(super) fn linked(id: &str, title: &str) -> Option<&'static Model> {
    let mut entries = MODELS.iter().filter(|model| model.id == id);
    let first = entries.next()?;
    if entries.next().is_none() {
        return Some(first);
    }
    let mut named = MODELS.iter().filter(|m| {
        m.id == id && (title.contains(m.local) || spelling(title, m.english).is_some())
    });
    let selected = named.next()?;
    named.next().is_none().then_some(selected)
}

pub(super) fn spelling<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.char_indices().find_map(|(start, _)| {
        let rest = &text[start..];
        let matched = rest.get(..name.len())?;
        (matched.eq_ignore_ascii_case(name)
            && !text[..start].ends_with(char::is_alphanumeric)
            && !rest[name.len()..].starts_with(char::is_alphanumeric))
        .then_some(matched)
    })
}

pub(super) struct Edition<'a> {
    pub model: &'static Model,
    pub name: &'a str,
}

// Shops may repeat a bundle's names in English and Japanese, either side by side
// or in pairs, e.g. "SCB Milfy/Eku-ミルフィ/エクVer". Verify both lists.
fn bilingual_version(label: &str) -> Option<Vec<Edition<'_>>> {
    let label = label.strip_suffix("Ver")?.trim();
    let parse = |text: &str| {
        let mut english = Vec::new();
        let mut local = Vec::new();
        for token in text.split(['-', '‐', '－', '–', '/', '／']).map(str::trim) {
            let model = by_label(token)?;
            if token.eq_ignore_ascii_case(model.english) {
                english.push(model);
            } else {
                local.push(model);
            }
        }
        if english.is_empty()
            || !english
                .iter()
                .map(|m| m.local)
                .eq(local.iter().map(|m| m.local))
        {
            return None;
        }
        Some(
            english
                .into_iter()
                .map(|model| Edition {
                    model,
                    name: model.english,
                })
                .collect(),
        )
    };
    parse(label).or_else(|| {
        let (prefix, names) = label.split_once(' ')?;
        if by_label(prefix).is_some() {
            return None;
        }
        parse(names)
    })
}

// Compare the Japanese and Latin halves position by position. Resolve through the
// Japanese name first, which distinguishes 真央 (mao) from マオ (Mao).
fn parallel_names(label: &str) -> Option<Vec<Edition<'_>>> {
    let label = label.trim().trim_end_matches('-').trim_end();
    let (left, right) = label
        .strip_suffix('」')
        .and_then(|s| s.split_once('「'))
        .or_else(|| label.split_once(" -"))
        .or_else(|| label.split_once('-'))
        .or_else(|| label.split_once('/'))?;
    let (local, english) = if left.is_ascii() {
        (right, left)
    } else {
        (left, right)
    };
    let local = local.trim().trim_end_matches("専用").trim_end_matches('用');
    fn parts(s: &str) -> impl Iterator<Item = &str> {
        s.split(" and ")
            .flat_map(|group| group.split([',', '/', '&', '、']))
            .map(str::trim)
    }
    if parts(local).count() != parts(english).count() {
        return None;
    }
    parts(local)
        .zip(parts(english))
        .map(|(local, english)| {
            // Parenthesized fit notes such as "FCのみ" describe the edition.
            let base = |s: &str| s.find('(').filter(|_| s.ends_with(')')).unwrap_or(s.len());
            let local = &local[..base(local)];
            let english = &english[..base(english)];
            if local.is_ascii() || !english.is_ascii() {
                return None;
            }
            let model = by_label(local.trim())?;
            let matches = std::iter::once(model.english)
                .chain(model.aliases.iter().copied())
                .any(|alias| alias.eq_ignore_ascii_case(english.trim()));
            matches.then_some(Edition {
                model,
                name: english.trim(),
            })
        })
        .collect()
}

// Consume a complete sale label, longest name first so "Milk Re" stays together.
pub(super) fn edition(label: &str) -> Option<Vec<Edition<'_>>> {
    fn separator(c: char) -> bool {
        c.is_whitespace() || "_・/／,+＆&、".contains(c)
    }
    if let Some(group) = parallel_names(label) {
        return Some(group);
    }
    let label = label.trim_matches(|c: char| !c.is_alphanumeric());
    let label = SALE_PREFIX
        .find(label)
        .map_or(label, |prefix| &label[prefix.end()..]);
    if let Some(version) = bilingual_version(label).or_else(|| parallel_names(label)) {
        return Some(version);
    }
    if let Some((english, remainder)) = label.split_once('_')
        && let Some((local, _product)) = remainder.split_once('_')
        && let (Some(model), Some(other)) = (by_label(english), by_label(local))
        && std::ptr::eq(model, other)
    {
        return Some(vec![Edition {
            model,
            name: model.english,
        }]);
    }
    if let Some((first, tail)) = label.split_once([')', '）'])
        && let Some(next) = tail.trim_start().strip_prefix(['+', '＆', '&'])
    {
        let mut models = edition(first)?;
        models.extend(edition(next.trim())?);
        return Some(models);
    }
    let mut rest = label
        .split(['(', '（', '[', '［', '】', '』', '」', '｜', '|', '※'])
        .next()?
        .trim()
        .trim_end_matches("専用")
        .trim_end_matches('用')
        .trim();
    if let Some(version) = VERSION_SUFFIX.find(rest) {
        rest = &rest[..version.start()];
    }
    let joined = JAPANESE_LABEL.is_match(rest);
    let mut entries = Vec::new();
    while !rest.is_empty() {
        let mut best = None;
        let mut best_rank = (0, false);
        let mut ambiguous = false;
        for model in MODELS.iter() {
            for alias in [model.local, model.english]
                .into_iter()
                .chain(model.aliases.iter().copied())
            {
                let Some(prefix) = rest.get(..alias.len()) else {
                    continue;
                };
                let tail = &rest[alias.len()..];
                if !prefix.eq_ignore_ascii_case(alias)
                    || !(joined || tail.is_empty() || tail.starts_with(separator))
                {
                    continue;
                }
                let rank = (prefix.len(), prefix == alias);
                if rank > best_rank {
                    best_rank = rank;
                    let name = if prefix.eq_ignore_ascii_case(model.english) {
                        prefix
                    } else {
                        model.english
                    };
                    best = Some(Edition { model, name });
                    ambiguous = false;
                } else if rank == best_rank
                    && best
                        .as_ref()
                        .is_some_and(|e| e.model.english != model.english)
                {
                    ambiguous = true;
                }
            }
        }
        if ambiguous {
            return None;
        }
        entries.push(best?);
        rest = rest[best_rank.0..].trim_start_matches(separator);
    }
    (!entries.is_empty()).then_some(entries)
}
