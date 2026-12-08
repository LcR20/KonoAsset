mod catalog;
use dom_query::Document;
use regex::Regex;
use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};

static ALIASES: LazyLock<Vec<(&str, &str)>> = LazyLock::new(|| {
    include_str!("avatar_aliases.tsv")
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .collect()
});
static ITEM_LINK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"https?://(?:[\w-]+\.)?booth\.pm/(?:[\w-]+/)?items/(\d+)").unwrap()
});
static NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"^[\p{Latin}0-9][\p{Latin}\p{M}0-9'’☆._-]*(?: [\p{Latin}0-9][\p{Latin}\p{M}0-9'’☆._-]*){0,3}$"
).unwrap()
});
static HEADING: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)^[\s\p{S}\p{P}]*(?:(?:対応(?:アバター|モデル)|(?:アバター|モデル)対応)|(?:对应|對應|适配|適配)(?:模型|角色)|대응\s*아바타|supported (?:avatars|models)|最近対応したアバター|多くご利用いただいているアバター)(?:[\s\p{P}\p{S}]+(?:(?:対応(?:アバター|モデル)|(?:アバター|モデル)対応)|대응\s*아바타|supported (?:avatars|models)))*\s*(?:[/／:：】〗✧\]]|$)"
).unwrap()
});
// Only treat a bracket as a translation when it follows a non-Latin model name.
static BRACKETED_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"^([^\[\]［］/／]*[\p{Han}\p{Hiragana}\p{Katakana}\p{Hangul}][^\[\]［］/／]*?)\s*[\[［]([^\]］]+)[\]］]"
).unwrap()
});
static EXCLUDE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)対応予定|未対応|非対応|対応していません|撮影(?:用|モデル|協力)|写真撮影|credits?|not supported|unsupported|planned|photo(?:graphy)? (?:credit|model)"
).unwrap()
});
const BULLETS: &[char] = &['⋆', '・', '●', '•', '-', '*', '◆', '🌟', '⭐', '★', '☆'];

// e.g. 『しなの』 Shinano, [ イチゴ] - Ichigo, 「セレスティア」- Selestia
static QUOTED_MODEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[\s※•⋆◆]*[『「【\[［]\s*([^』」】\]］]+?)\s*[』」】\]］]\s*[-‐–—:：]?\s*(.+)$")
        .unwrap()
});

fn quoted_model(label: &str) -> Option<(&str, &str)> {
    let m = QUOTED_MODEL.captures(label.trim())?;
    let local = m.get(1)?.as_str();
    let english = m.get(2)?.as_str().trim();
    NAME.is_match(english).then_some((local, english))
}

// A bilingual row in the author's compatibility table, e.g. [SIO | しお] - Breast_Big ✓.
static MODEL_TABLE_ROW: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"^[\s◆•⋆-]*[\[［]\s*([\p{Latin}\p{M}0-9 .'-]+?)\s*[\]］]?\s*[|｜]\s*[\[［]?\s*([^\]］]+?)\s*[\]］]\s*[-–— ]*\S"
).unwrap()
});
static DASHED_MODEL_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"[-－–—]\s*([\p{Latin}][\p{Latin}\p{M}0-9☆'’ ._-]*?)\s*[-－–—](?:[\s】』」【/／]|$)",
    )
    .unwrap()
});

#[derive(Default)]
struct ModelList {
    referenced_models: HashSet<(String, String)>,
    linked_mao_capitalized: bool,
    confirmed_updates: HashSet<String>,
    linked_models: HashSet<&'static str>,
    names: Vec<String>,
    explicit: HashMap<String, HashSet<String>>,
    linked_names: HashSet<(String, String)>,
    spellings: HashMap<String, HashSet<String>>,
    excluded: HashSet<String>,
}

fn alias(raw: &str) -> Option<&'static str> {
    ALIASES
        .iter()
        .find(|(ja, en)| *ja == raw || *en == raw)
        .map(|(_, en)| *en)
}

impl ModelList {
    fn record(&mut self, line: &str, item_id: Option<&str>, excluded: bool) -> Option<String> {
        let raw = line.split(['(', '（', '※', '[', '【']).next()?.trim();
        let raw = raw
            .trim_end_matches("対応予定")
            .trim_end_matches("未対応")
            .trim_end_matches("非対応")
            .trim();
        let bracketed = BRACKETED_NAME.captures(line);
        let translation = raw.split_once(['/', '／']).or_else(|| {
            let captures = bracketed.as_ref()?;
            let english = captures.get(2)?.as_str().trim();
            // A version or a support note belongs to the entry, not its English spelling.
            if !english.starts_with(char::is_alphabetic)
                || english.to_ascii_lowercase().ends_with(" only")
                || EXCLUDE.is_match(english)
            {
                return None;
            }
            Some((captures.get(1)?.as_str(), english))
        });
        let (local, name) = match translation {
            Some((local, en)) => (local.trim(), en.trim()),
            None => (
                raw,
                alias(raw)
                    .or_else(|| catalog::by_label(raw).map(|m| m.english))
                    .unwrap_or(raw),
            ),
        };
        if !(NAME.is_match(name) && name.chars().any(char::is_alphabetic))
            && !catalog::by_label(name).is_some_and(|model| model.english == name)
        {
            return None;
        }
        // A Japanese label can disambiguate models whose English names differ only by case.
        let name = catalog::by_label(local)
            .filter(|model| model.english.eq_ignore_ascii_case(name))
            .map_or(name, |model| model.english);
        let local = catalog::by_label(local).map(|m| m.local).unwrap_or(local);
        if translation.is_some() {
            self.explicit
                .entry(local.to_owned())
                .or_default()
                .insert(name.to_owned());
        }
        self.spellings
            .entry(local.to_owned())
            .or_default()
            .insert(name.to_owned());
        if excluded {
            self.excluded.insert(name.to_owned());
        } else if item_id
            .is_none_or(|id| self.linked_names.insert((id.to_owned(), name.to_owned())))
        {
            self.names.push(name.to_owned());
        }
        Some(name.to_owned())
    }

    fn section(&mut self, text: &str, variations: &[&str]) {
        let lines: Vec<_> = text.lines().map(str::trim).collect();
        let mut active = false;
        let mut excluded = false;
        let mut previous = None;
        let mut marked_list = false;
        let mut in_parameters = false;
        for (i, line) in lines.iter().copied().enumerate() {
            if line.is_empty() {
                continue;
            }
            // A model attribution is supporting evidence only. A matching sale option
            // below establishes that this product actually offers the model's edition.
            if let Some(link) = ITEM_LINK.find(line) {
                let label =
                    line[..link.start()].trim_end_matches(|c: char| c == '🔗' || c.is_whitespace());
                if let Some((local, english)) = quoted_model(label) {
                    self.referenced_models
                        .insert((local.to_owned(), english.to_lowercase()));
                }
            }
            if line.contains(['✓', '✔', '✅']) {
                if let Some(row) = MODEL_TABLE_ROW.captures(line) {
                    self.referenced_models
                        .insert((row[2].to_owned(), row[1].to_lowercase()));
                }
            }
            if let Some(name) = line.strip_suffix("prefabを追加")
                && let Some(model) = catalog::by_label(name.trim())
            {
                if let Some(name) = self.record(model.local, None, false) {
                    self.confirmed_updates.insert(name);
                }
            }
            if HEADING.is_match(line) || line == "対応" {
                active = true;
                in_parameters = false;
                excluded = EXCLUDE.is_match(line);
                previous = None;
                if let Some((_, entries)) = line.split_once([':', '：']) {
                    for entry in entries.split([',', '、', '，']) {
                        self.record(entry.trim(), None, excluded);
                    }
                }
                marked_list = lines[i + 1..]
                    .iter()
                    .take_while(|s| !HEADING.is_match(s) && !s.starts_with(['〖', '【', '✧', '#']))
                    .any(|s| s.starts_with(BULLETS));
                continue;
            }
            let item_link = ITEM_LINK.captures(line).or_else(|| {
                let next = lines[i + 1..].iter().find(|s| !s.is_empty())?;
                next.trim_start_matches(BULLETS)
                    .trim_start()
                    .starts_with("http")
                    .then(|| ITEM_LINK.captures(next))
                    .flatten()
            });
            let item_id = item_link
                .as_ref()
                .and_then(|c| c.get(1))
                .map(|m| m.as_str());
            if let Some(model) = item_id.and_then(|id| catalog::linked(id, line)) {
                self.linked_models.insert(model.local);
            }
            if active
                && !excluded
                && item_id == Some("6846646")
                && catalog::spelling(line, "mao") == Some("Mao")
                && !EXCLUDE.is_match(line)
            {
                self.linked_mao_capitalized = true;
            }
            let linked_label = item_id
                .and_then(|id| catalog::linked(id, line))
                .is_some_and(|m| {
                    line.contains(m.local) || catalog::spelling(line, m.english).is_some()
                });
            let is_model_title = line.contains("3Dモデル") || line.contains("3Ｄモデル");
            let model_row = linked_label || (is_model_title && item_id.is_some());
            if !model_row
                && (line.starts_with(['〖', '【', '✧', '#'])
                    || line.starts_with("┈")
                    || line == "---")
            {
                if !line.starts_with("┈") {
                    active = false;
                }
                previous = None;
            }
            let lower = line.to_lowercase();
            if [
                "contents",
                "terms of use",
                "how to use",
                "licenses",
                "内容物",
                "利用規約",
                "規約",
                "注意事項",
                "更新履歴",
                "update history",
            ]
            .contains(&lower.trim_matches(|c: char| !c.is_alphanumeric()))
            {
                active = false;
                previous = None;
            }
            let heading = lower.trim_matches(|c: char| !c.is_alphanumeric());
            let shape_key_heading = matches!(
                heading,
                "shapekey"
                    | "shapekeys"
                    | "shape key"
                    | "shape keys"
                    | "blendshapes"
                    | "シェイプキー"
            );
            if excluded && shape_key_heading {
                active = false;
                excluded = false;
                previous = None;
                continue;
            }
            let negative = EXCLUDE.find(line);
            if negative.is_some() && (line.contains("胸揺れ") || lower.contains("breast_")) {
                continue;
            }
            if let Some(m) = negative {
                let label = line.trim_matches(|c: char| !c.is_alphanumeric());
                let negative_heading = label.eq_ignore_ascii_case(m.as_str())
                    || [
                        "planned avatars",
                        "unsupported avatars",
                        "photo credits",
                        "photography credits",
                        "対応予定アバター",
                        "未対応アバター",
                    ]
                    .contains(&label.to_lowercase().as_str());
                if negative_heading && !line.starts_with('※') {
                    active = true;
                    excluded = true;
                    previous = None;
                    continue;
                }
                for &(ja, en) in ALIASES.iter() {
                    if line.contains(ja)
                        || line.split(|c: char| !c.is_alphanumeric()).any(|w| w == en)
                    {
                        self.excluded.insert(en.to_owned());
                        self.excluded.insert(ja.to_owned());
                    }
                }
                if line.starts_with(['※', '(', '（']) {
                    if let Some(name) = previous.take() {
                        self.excluded.insert(name);
                    }
                    continue;
                }
            }
            if !active || line.starts_with("http") {
                continue;
            }
            if ["hand only", "hands only", "feet only", "common base body"]
                .contains(&lower.as_str())
                || line.starts_with("※")
            {
                continue;
            }
            let marked = line.starts_with(BULLETS);
            let entry = line.trim_start_matches(BULLETS).trim();
            if shape_key_heading {
                in_parameters = true;
                previous = None;
                continue;
            }
            if in_parameters && marked && !model_row {
                continue;
            }
            in_parameters = false;
            if !marked && marked_list && !model_row {
                continue;
            }
            if entry.is_empty() {
                continue;
            }
            if (is_model_title || linked_label)
                && let Some(id) = item_id
            {
                if let Some(model) = catalog::linked(id, entry) {
                    let english = catalog::spelling(entry, model.english)
                        .or_else(|| {
                            variations
                                .iter()
                                .find_map(|label| catalog::spelling(label, model.english))
                        })
                        .or_else(|| alias(model.local))
                        .unwrap_or(model.english);
                    previous = self.record(
                        &format!("{} / {english}", model.local),
                        Some(id),
                        excluded || negative.is_some(),
                    );
                } else {
                    // New models can still be identified when the author sells a matching edition.
                    let mut matching = variations
                        .iter()
                        .filter(|label| NAME.is_match(label))
                        .filter_map(|label| catalog::spelling(entry, label));
                    previous = match (matching.next(), matching.next()) {
                        (Some(name), None) => {
                            self.record(name, Some(id), excluded || negative.is_some())
                        }
                        (None, None) => DASHED_MODEL_NAME.captures(entry).and_then(|m| {
                            self.record(
                                m.get(1)?.as_str(),
                                Some(id),
                                excluded || negative.is_some(),
                            )
                        }),
                        _ => None,
                    };
                }
            } else {
                previous = self.record(entry, item_id, excluded || negative.is_some());
            }
        }
    }
}

pub(crate) fn extract<'a>(
    html: Option<&str>,
    description: &str,
    tags: impl Iterator<Item = &'a str>,
    variations: impl Iterator<Item = &'a str>,
) -> Vec<String> {
    let mut list = ModelList::default();
    let normalizer = icu_normalizer::ComposingNormalizer::new_nfkc();
    let normalized: Vec<_> = variations.map(|s| normalizer.normalize(s)).collect();
    let variations: Vec<&str> = normalized.iter().map(|s| s.as_ref()).collect();
    let tags: Vec<_> = tags.collect();
    // Preserve store order, including the order of models within a bundled edition.
    let sale_options: Vec<_> = variations
        .iter()
        .copied()
        .filter(|label| !EXCLUDE.is_match(label))
        .map(|label| (label, catalog::edition(label)))
        .collect();
    if let Some(html) = html {
        let doc = Document::from(html);
        for section in doc.select("section.shop__text, .js-market-item-detail-description, .js-item-description, .item-description").iter() {
            for link in section.select("a[href]").iter() {
                if let Some(href) = link.attr("href") {
                    if let Some(item) = ITEM_LINK.find(&href) {
                        link.append_html(format!("\n{}\n",item.as_str()));
                    }
                }
            }
            section.select("br").replace_with_html("\n");
            section.select("h2,h3,p,li,div").append_html("\n");
            list.section(&section.text(), &variations);
        }
    }
    list.section(description, &variations);
    let has_unresolved_options = sale_options.iter().any(|(label, group)| {
        let lower = label.to_lowercase();
        group.is_none()
            && quoted_model(label).is_none()
            && !["full", "フル", "セット", "all avatars"]
                .iter()
                .any(|word| lower.contains(word))
    });
    let sale_has_support = sale_options
        .iter()
        .filter_map(|(_, group)| group.as_ref())
        .flatten()
        .any(|entry| {
            list.spellings.contains_key(entry.model.local)
                || list.linked_models.contains(entry.model.local)
                || tags.iter().any(|tag| {
                    catalog::by_label(tag.trim_end_matches("対応"))
                        .is_some_and(|m| std::ptr::eq(m, entry.model))
                })
        });
    let mut sale_names = Vec::new();
    for (label, edition) in sale_options {
        if let Some((local, english)) = quoted_model(label) {
            let known_pair =
                catalog::by_label(local).is_some_and(|m| m.english.eq_ignore_ascii_case(english));
            if known_pair
                || list
                    .referenced_models
                    .contains(&(local.to_owned(), english.to_lowercase()))
            {
                let name = catalog::by_label(local)
                    .filter(|m| m.english.eq_ignore_ascii_case(english))
                    .map_or(english, |m| m.english);
                sale_names.push(name.to_owned());
            }
            continue;
        }
        if let Some(group) = edition {
            if group.len() == 1
                && !list.linked_models.contains(group[0].model.local)
                && let Some((_, note)) = label.split_once(['(', '（'])
                && let Some(inner) = catalog::by_label(note.trim_end_matches([')', '）']).trim())
                && list.linked_models.contains(inner.local)
            {
                sale_names.push(inner.english.to_owned());
                continue;
            }
            for entry in group {
                // A lone dictionary word among unrelated options can be a colour or material.
                if has_unresolved_options
                    && !sale_has_support
                    && label.trim().eq_ignore_ascii_case(entry.model.english)
                {
                    continue;
                }
                let local = entry.model.local;
                // A seller can capitalize the sale option differently from its linked model.
                let mut name = entry.model.english;
                if !list.linked_models.contains(local)
                    && !tags.contains(&local)
                    && !label.contains(local)
                    && let Some((_, linked)) = list
                        .linked_names
                        .iter()
                        .find(|(_, n)| n.eq_ignore_ascii_case(entry.name))
                {
                    name = linked;
                }
                sale_names.push(name.to_owned());
            }
        } else if list
            .linked_names
            .iter()
            .any(|(_, n)| n.eq_ignore_ascii_case(label))
        {
            sale_names.push(label.to_owned());
        }
    }
    if !sale_names.is_empty() {
        // Only add models absent from the sale list when the support section gives
        // a model reference or an explicit bilingual model name. Ordinary prose,
        // file names and isolated shop tags are weak evidence.
        list.names.retain(|name| {
            list.confirmed_updates.contains(name)
                || list
                    .linked_names
                    .iter()
                    .any(|(id, n)| n == name && catalog::linked(id, name).is_some())
                || list
                    .explicit
                    .iter()
                    .any(|(local, names)| local != name && names.contains(name))
        });
        sale_names.append(&mut list.names);
        list.names = sale_names;
    } else {
        for tag in tags {
            let tag = tag.trim();
            let raw = tag
                .strip_suffix("専用")
                .or_else(|| tag.strip_suffix("対応"))
                .or_else(|| tag.strip_suffix("用"))
                .unwrap_or(tag)
                .trim();
            if let Some(name) = alias(raw).or_else(|| {
                let model = catalog::by_label(raw)?;
                (raw != tag || list.spellings.contains_key(model.local)).then_some(model.english)
            }) {
                if !list.excluded.contains(raw) {
                    let local = catalog::by_label(raw).map(|m| m.local).unwrap_or(raw);
                    match list
                        .spellings
                        .get(raw)
                        .or_else(|| list.spellings.get(local))
                    {
                        Some(entries) if entries.len() == 1 => {
                            list.names.extend(entries.iter().cloned())
                        }
                        None if !list.names.iter().any(|n| n.eq_ignore_ascii_case(name)) => {
                            list.names.push(name.to_owned())
                        }
                        _ => (),
                    }
                }
            }
        }
    }
    for (local, supplied) in &list.explicit {
        if let Some(canonical) = alias(local) {
            if !supplied.contains(canonical)
                && !list
                    .explicit
                    .values()
                    .any(|names| names.contains(canonical))
            {
                list.excluded.insert(canonical.to_owned());
            }
            if list.excluded.contains(local) {
                list.excluded.extend(supplied.iter().cloned());
            }
        }
    }
    let excluded: HashSet<_> = list
        .excluded
        .iter()
        .map(|n| model::avatar_label(n))
        .collect();
    // A seller can explicitly label 真央 (6846646) as Mao. Keep the two labels
    // distinct when the product also offers マオ (5862767).
    let prefer_mao_title_case = (list.linked_mao_capitalized
        || variations.iter().any(|label| {
            label.contains("真央")
                && catalog::spelling(label, "mao") == Some("Mao")
                && !EXCLUDE.is_match(label)
        }))
        && !list.linked_models.contains("マオ")
        && !variations.iter().any(|label| label.contains("マオ"));
    let mut seen = HashSet::new();
    list.names
        .into_iter()
        .map(|n| model::avatar_label(&n))
        .filter(|n| !excluded.contains(n))
        .map(|name| {
            if prefer_mao_title_case && name == "mao" {
                "Mao".to_owned()
            } else {
                name
            }
        })
        .filter(|n| seen.insert(n.clone()))
        .collect()
}

#[cfg(test)]
mod tests;
