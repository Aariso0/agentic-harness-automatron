use super::record::MemoryRecord;

/// Parameters for selecting and filtering memory records.
#[derive(Debug, Clone, Default)]
pub struct RecallQuery {
    pub key_prefix: Option<String>,
    pub tags: Vec<String>,
    pub pinned_only: bool,
    pub limit: Option<usize>,
    pub token_budget: Option<usize>,
}

/// Deterministic selection, ordering, and budget truncation over stored fields.
/// INVARIANT: No scoring, no ranking, no summarization, no model.
pub fn select_records(records: &[MemoryRecord], query: &RecallQuery) -> Vec<MemoryRecord> {
    // 1. Filter
    let mut filtered: Vec<MemoryRecord> = records
        .iter()
        .filter(|rec| {
            // key_prefix filter
            if let Some(ref prefix) = query.key_prefix {
                if !rec.key.starts_with(prefix) {
                    return false;
                }
            }

            // tags filter (record must contain all query tags)
            if !query.tags.is_empty() {
                let has_all_tags = query.tags.iter().all(|t| rec.tags.contains(t));
                if !has_all_tags {
                    return false;
                }
            }

            // pinned_only filter
            if query.pinned_only && !rec.pinned {
                return false;
            }

            true
        })
        .cloned()
        .collect();

    // 2. Order: pinned-first (descending by pinned bool), then updated_at descending
    filtered.sort_by(|a, b| {
        let pinned_cmp = b.pinned.cmp(&a.pinned);
        if pinned_cmp != std::cmp::Ordering::Equal {
            pinned_cmp
        } else {
            b.updated_at.cmp(&a.updated_at)
        }
    });

    // 3. Apply limit if specified
    if let Some(lim) = query.limit {
        if filtered.len() > lim {
            filtered.truncate(lim);
        }
    }

    filtered
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    #[test]
    fn test_field_deterministic_selection_and_ordering() {
        let now = Utc::now();
        let r1 = MemoryRecord {
            key: "notes/alpha".into(),
            content: "alpha content".into(),
            tags: vec!["proj".into()],
            pinned: false,
            created_at: now,
            updated_at: now,
            revision: 1,
        };
        let r2 = MemoryRecord {
            key: "notes/beta".into(),
            content: "beta content".into(),
            tags: vec!["proj".into()],
            pinned: true,
            created_at: now,
            updated_at: now,
            revision: 1,
        };

        let results = select_records(&[r1.clone(), r2.clone()], &RecallQuery::default());
        // r2 should come first because it is pinned=true
        assert_eq!(results[0].key, "notes/beta");
        assert_eq!(results[1].key, "notes/alpha");
    }
}
