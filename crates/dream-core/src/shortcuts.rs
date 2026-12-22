/// Dream OS-managed shortcut block markers. The block is replaced as a unit so
/// user bindings outside it are never touched.
pub const BEGIN: &str = "    // >>> dream-os-managed >>>";
pub const END: &str = "    // <<< dream-os-managed <<<";
pub const DESCRIPTION_PREFIX: &str = "Dream OS:";

/// Merge a generated block of shortcut lines into an existing COSMIC shortcuts
/// file. Old Dream OS entries (recognised by their description prefix) are
/// removed before the new block is inserted inside the top-level `{ ... }` map.
pub fn merge_managed(existing: &str, managed_lines: &[String]) -> String {
    let mut kept = strip_block(existing);
    kept.retain(|line| !line.contains(&format!("description: Some(\"{DESCRIPTION_PREFIX}")));
    let managed_keys: Vec<&str> = managed_lines
        .iter()
        .filter_map(|line| {
            let line = line.trim();
            line.find(", description:").map(|index| &line[..index])
        })
        .collect();
    kept.retain(|line| {
        let line = line.trim();
        !managed_keys
            .iter()
            .any(|key| line.starts_with(*key) && line.contains("):"))
    });

    // Strip trailing blank lines before the closing brace.
    while kept.len() > 1 && kept.last().is_some_and(|line| line.trim().is_empty()) {
        kept.pop();
    }

    let insert_at = kept.iter().rposition(|line| line.trim() == "}");
    let mut block = Vec::with_capacity(managed_lines.len() + 2);
    block.push(BEGIN.to_string());
    for line in managed_lines {
        block.push(format!("    {}", line.trim()));
    }
    block.push(END.to_string());

    match insert_at {
        Some(index) => {
            for (offset, line) in block.into_iter().enumerate() {
                kept.insert(index + offset, line);
            }
        }
        None => kept.extend(block),
    }

    let mut output = kept.join("\n");
    output.push('\n');
    output
}

/// Remove a previously managed block, including both marker lines.
pub fn strip_block(existing: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut skipping = false;
    for line in existing.lines() {
        if line.trim() == BEGIN.trim() {
            skipping = true;
            continue;
        }
        if line.trim() == END.trim() {
            skipping = false;
            continue;
        }
        if !skipping {
            lines.push(line.to_string());
        }
    }
    lines
}

/// Helper for a single managed binding. The description is deliberately
/// prefixed so a later run can find and replace it even if the block markers
/// were lost.
pub fn binding(key: &str, action: &str, description: &str) -> String {
    let inner = key
        .trim()
        .strip_prefix('(')
        .and_then(|value| value.strip_suffix(')'))
        .unwrap_or(key.trim());
    format!("({inner}, description: Some(\"{DESCRIPTION_PREFIX} {description}\")): {action},")
}

#[cfg(test)]
mod tests {
    use super::*;

    const USER: &str = "{\n    (modifiers: [Super], key: \"k\"): Spawn(\"keep\"),\n}\n";

    #[test]
    fn adds_a_marked_block_inside_the_map() {
        let merged = merge_managed(
            USER,
            &["(modifiers: [Super], key: \"l\"): System(LockScreen),".into()],
        );
        assert!(merged.contains(">>> dream-os-managed"));
        assert!(merged.contains("key: \"k\""));
        assert!(merged.contains("LockScreen"));
        let close = merged.rfind('}').unwrap();
        let marker = merged.find(END).unwrap();
        assert!(marker < close);
    }

    #[test]
    fn replaces_the_old_block() {
        let first = merge_managed(USER, &["(modifiers: [Super], key: \"l\"): Old,".into()]);
        let second = merge_managed(&first, &["(modifiers: [Super], key: \"l\"): New,".into()]);
        assert!(!second.contains("Old"));
        assert!(second.contains("New"));
        assert_eq!(second.matches(">>> dream-os-managed").count(), 1);
    }

    #[test]
    fn removes_legacy_described_entries() {
        let existing = "{\n    (modifiers: [Super], key: \"l\", description: Some(\"Dream OS: Lock\")): System(LockScreen),\n    (modifiers: [Super], key: \"k\"): Keep,\n}\n";
        let merged = merge_managed(existing, &[]);
        assert!(!merged.contains("Dream OS: Lock"));
        assert!(merged.contains("\"k\""));
    }

    #[test]
    fn replaces_an_existing_binding_on_the_same_key() {
        let existing = "{\n    (modifiers: [Super], key: \"l\"): Old,\n    (modifiers: [Super], key: \"k\"): Keep,\n}\n";
        let merged = merge_managed(
            existing,
            &[
                "(modifiers: [Super], key: \"l\", description: Some(\"Dream OS: Lock\")): New,"
                    .into(),
            ],
        );
        assert!(!merged.contains("Old"));
        assert!(merged.contains("Keep"));
        assert!(merged.contains("New"));
    }

    #[test]
    fn output_parses_as_ron_when_entries_are_valid() {
        let merged = merge_managed(
            USER,
            &["(modifiers: [Super], key: \"l\"): Spawn(\"true\"),".into()],
        );
        let value: Result<ron::Value, _> = ron::from_str(&merged);
        assert!(value.is_ok(), "merged shortcuts should parse: {merged}");
    }
}
