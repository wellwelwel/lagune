//! What the regex hook uses of `core/scan/report.ts` and `core/collections.ts`.

use crate::core::collate::compare_str;

pub const CONFIGS_FILE: &str = ".lagune/configs.json";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SkippedCounts {
    pub git: usize,
    pub configs: usize,
}

/// `allOf`: values joined with commas and a final "and".
pub fn all_of(values: &[String]) -> String {
    match values.len() {
        0 => String::new(),
        1 => values[0].clone(),
        2 => format!("{} and {}", values[0], values[1]),
        count => format!(
            "{}, and {}",
            values[..count - 1].join(", "),
            values[count - 1]
        ),
    }
}

/// `groupedSection`: each file once, sorted, with its details indented beneath it.
pub fn grouped_section(header: &str, items: &[(String, String)]) -> String {
    let mut groups: Vec<(String, Vec<&str>)> = Vec::new();
    let mut slots: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();

    for (file, detail) in items {
        match slots.get(file.as_str()) {
            Some(&slot) => groups[slot].1.push(detail),
            None => {
                slots.insert(file, groups.len());
                groups.push((file.clone(), vec![detail.as_str()]));
            }
        }
    }

    groups.sort_by(|(left, _), (right, _)| compare_str(left, right));

    let blocks: Vec<String> = groups
        .iter()
        .map(|(file, details)| {
            let lines: Vec<String> = details.iter().map(|detail| format!("  {detail}")).collect();

            format!("{file}\n{}", lines.join("\n"))
        })
        .collect();

    format!("{header}\n\n{}", blocks.join("\n\n"))
}

fn ignored_by(count: usize, origin: &str) -> String {
    format!(
        "{count} {} that {origin} ignores",
        if count == 1 { "path" } else { "paths" }
    )
}

/// `skippedSentence`
pub fn skipped_sentence(skipped: SkippedCounts) -> Option<String> {
    let mut counted = Vec::new();

    if skipped.git > 0 {
        counted.push(ignored_by(skipped.git, "Git"));
    }

    if skipped.configs > 0 {
        counted.push(ignored_by(skipped.configs, CONFIGS_FILE));
    }

    if counted.is_empty() {
        None
    } else {
        Some(format!("Skipped {}.", all_of(&counted)))
    }
}

/// `withSkipped`
pub fn with_skipped(output: String, skipped: SkippedCounts) -> String {
    match skipped_sentence(skipped) {
        None => output,
        Some(sentence) => {
            format!("{output}\n{sentence} Name one with --dir or --file to scan it.\n")
        }
    }
}
