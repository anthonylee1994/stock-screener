//! Ordering shared by every scoring stage.

/// Stable sort, highest score first, missing scores last.
pub fn sort_by_score_descending<T>(rows: &mut [T], score: fn(&T) -> Option<f64>) {
    rows.sort_by(|left, right| match (score(left), score(right)) {
        (Some(left), Some(right)) => right
            .partial_cmp(&left)
            .unwrap_or(std::cmp::Ordering::Equal),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_descending_with_missing_scores_last() {
        let mut rows = vec![
            ("A", Some(1.0)),
            ("B", None),
            ("C", Some(3.0)),
            ("D", Some(2.0)),
        ];

        sort_by_score_descending(&mut rows, |row| row.1);

        assert_eq!(
            rows,
            [
                ("C", Some(3.0)),
                ("D", Some(2.0)),
                ("A", Some(1.0)),
                ("B", None)
            ]
        );
    }
}
