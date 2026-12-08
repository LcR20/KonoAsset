/// Canonical spelling used when writing a supported-avatar label.
pub fn avatar_label(value: &str) -> String {
    let value = value.trim();
    // Distinct BOOTH models share these names (6846646/5862767 and 8067942/5788427).
    if matches!(value, "mao" | "REI") {
        return value.to_owned();
    }
    // Spellings confirmed in the creators' listings. IDs are in avatar_models.tsv.
    const AUTHOR_NAMES: &[&str] = &[
        "MI☆CA",
        "EPBOPO",
        "MUMUS",
        "NIBAN",
        "KILSIKE",
        "LETHALFREET",
        "KALNE",
        "DELTAFLAIR",
        "LIMILIA",
        "INABA",
        "RINDO",
        "RIRU",
        "ELusion",
        "EMISTIA",
        "ERUQYUNA2",
        "SHIRLEY",
    ];
    if let Some(name) = AUTHOR_NAMES
        .iter()
        .find(|name| value.eq_ignore_ascii_case(name))
    {
        return (*name).to_owned();
    }
    let lower = value.to_lowercase();
    let Some((start, first)) = lower.char_indices().find(|(_, c)| c.is_lowercase()) else {
        return lower;
    };
    let mut result = lower[..start].to_owned();
    let mut uppercase = first.to_uppercase();
    result.extend(uppercase.next());
    result.extend(uppercase.flat_map(char::to_lowercase));
    result.push_str(&lower[start + first.len_utf8()..]);
    result
}
