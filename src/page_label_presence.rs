//! Whether the document declares any page labels.

use crate::document::Document;
use crate::error::Result;
use crate::labels::Rule;

impl Document {
    /// Whether `/PageLabels` produces at least one non-empty label.
    pub fn has_page_labels(&self) -> Result<bool> {
        Ok(self.page_label_presence()?.0)
    }

    /// Number of pages whose computed label is non-empty.
    pub fn page_label_count(&self) -> Result<usize> {
        Ok(self.page_label_presence()?.1)
    }

    /// Whether any page has a non-empty label and how many pages do.
    ///
    /// Equivalent to checking each computed label from
    /// [`Document::page_labels`] for emptiness without formatting any label.
    fn page_label_presence(&self) -> Result<(bool, usize)> {
        let Some(rules) = self.label_rule_list()? else {
            return Ok((false, 0));
        };
        let pages = self.page_count()?;
        let mut non_empty = 0usize;
        let mut active: Option<&Rule> = None;
        let mut next_rule = 0;
        let mut page = 0;
        while page < pages {
            while next_rule < rules.len() && rules[next_rule].start <= page {
                active = Some(&rules[next_rule]);
                next_rule += 1;
            }
            let end = rules
                .get(next_rule)
                .map_or(pages, |rule| rule.start.min(pages));
            if let Some(rule) = active {
                non_empty += rule_nonempty_count(rule, page, end);
            }
            page = end;
        }
        Ok((non_empty > 0, non_empty))
    }
}

/// Pages in `[start, end)` for which `rule` produces a non-empty label.
fn rule_nonempty_count(rule: &Rule, start: usize, end: usize) -> usize {
    let total = end - start;
    if !rule.prefix.is_empty() {
        return total;
    }
    if rule.style.is_none() {
        return 0;
    }
    // A style emits text only when its computed number is positive.
    if rule.first >= 1 {
        return total;
    }
    let offset_at =
        |p: usize| -> i64 { i64::try_from(p.saturating_sub(rule.start)).unwrap_or(i64::MAX) };
    let first_offset = offset_at(start);
    let last_offset = offset_at(end);
    let threshold = -i128::from(rule.first) + 1;
    if threshold > i128::from(i64::MAX) {
        return 0;
    }
    let low = first_offset.max(i64::try_from(threshold).unwrap_or(i64::MAX));
    if low >= last_offset {
        return 0;
    }
    usize::try_from(last_offset - low)
        .unwrap_or(total)
        .min(total)
}
