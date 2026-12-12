//! `hooks/regex/format.ts`

use crate::core::report::{grouped_section, with_skipped};
use crate::hook::scan::{Finding, ScanResult};
use crate::wide::lossy;

const EMPTY: &str = "no unsafe patterns found\n";

const UNSAFE_HEADER: &str = "Vulnerable regular expressions found:";

const UNDETERMINED_HEADER: &str =
    "Regular expressions the analysis could not settle (review manually):";

const UNCONFIRMED_HEADER: &str =
    "Strings that would be vulnerable as regular expressions (unconfirmed, review manually):";

const DYNAMIC_HEADER: &str =
    "Dynamically built regular expressions (review manually by simulating a constructed regex):";

const STATIC_WRAP_HEADER: &str = "Static regex wrapped in a constructor (use a literal instead):";

fn finding_line(finding: &Finding) -> String {
    let mut details = vec![finding.reason.clone().unwrap_or_default()];

    details.extend(finding.scope.clone());

    if !finding.flags.is_empty() {
        details.push(format!("flags: {}", finding.flags));
    }

    format!("{} ({})", lossy(&finding.source), details.join(", "))
}

fn finding_section(header: &str, findings: &[Finding]) -> String {
    let items: Vec<(String, String)> = findings
        .iter()
        .map(|finding| (finding.file.clone(), finding_line(finding)))
        .collect();

    grouped_section(header, &items)
}

fn file_section(header: &str, files: &[String]) -> String {
    format!("{header}\n\n{}", files.join("\n"))
}

fn findings_text(result: &ScanResult) -> String {
    let mut sections = Vec::new();

    if !result.unsafe_.is_empty() {
        sections.push(finding_section(UNSAFE_HEADER, &result.unsafe_));
    }

    if !result.undetermined.is_empty() {
        sections.push(finding_section(UNDETERMINED_HEADER, &result.undetermined));
    }

    if !result.unconfirmed.is_empty() {
        sections.push(finding_section(UNCONFIRMED_HEADER, &result.unconfirmed));
    }

    if !result.dynamic.is_empty() {
        sections.push(file_section(DYNAMIC_HEADER, &result.dynamic));
    }

    if !result.static_wrap.is_empty() {
        sections.push(file_section(STATIC_WRAP_HEADER, &result.static_wrap));
    }

    if sections.is_empty() {
        return EMPTY.to_string();
    }

    format!("{}\n", sections.join("\n\n"))
}

/// `format`
pub fn format(result: &ScanResult) -> String {
    with_skipped(findings_text(result), result.skipped)
}
