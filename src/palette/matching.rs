//! The order a query gives the palette's commands.

/// The place of each command a query matches, best first, groups in their first order.
pub fn filter(commands: &[(&str, &str)], query: &str) -> Vec<usize> {
    let letters: Vec<char> = query.to_lowercase().chars().collect();
    let mut groups: Vec<&str> = Vec::new();
    for (group, _) in commands {
        if !groups.contains(group) {
            groups.push(group);
        }
    }
    let rank = |group: &str| groups.iter().position(|known| *known == group);
    let mut hits: Vec<(usize, (usize, i32, usize))> = commands
        .iter()
        .enumerate()
        .filter_map(|(at, (group, name))| {
            score(name, &letters).map(|value| (at, (rank(group).unwrap_or(usize::MAX), -value, at)))
        })
        .collect();
    hits.sort_by_key(|(_, key)| *key);
    hits.into_iter().map(|(at, _)| at).collect()
}

/// The best score a query gives these fields, each matched on its own; none when one field must span another.
pub fn score_fields(fields: &[&str], query: &str) -> Option<i32> {
    let letters: Vec<char> = query.to_lowercase().chars().collect();
    fields
        .iter()
        .filter_map(|field| score(field, &letters))
        .max()
}

/// A name scores higher the earlier and closer its letters match; an empty query keeps every command.
fn score(name: &str, letters: &[char]) -> Option<i32> {
    if letters.is_empty() {
        return Some(0);
    }
    let lower: Vec<char> = name.to_lowercase().chars().collect();
    let (mut at, mut first, mut skipped) = (0usize, 0usize, 0i32);
    for (place, ch) in lower.iter().enumerate() {
        if at < letters.len() && *ch == letters[at] {
            if at == 0 {
                first = place;
            }
            at += 1;
            if at == letters.len() {
                break;
            }
        } else if at > 0 {
            skipped += 1;
        }
    }
    (at == letters.len()).then(|| 100 - (first as i32) * 2 - skipped + i32::from(first == 0) * 20)
}

/// Moves the selection, clamped to the matches, starting at an end when none is selected.
pub fn move_selection(selected: Option<usize>, len: usize, delta: i32) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let at = match selected {
        Some(at) => at as i32 + delta,
        None if delta >= 0 => 0,
        None => len as i32 - 1,
    };
    Some(at.clamp(0, len as i32 - 1) as usize)
}
