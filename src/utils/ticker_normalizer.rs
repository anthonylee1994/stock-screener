//! Ticker cleanup shared by the API request layer and the technical screener.

use std::collections::HashSet;

/// Trim, upper-case and de-duplicate, keeping the first occurrence of each
/// ticker and dropping blanks. Accepts a comma separated string or any list.
pub fn normalize_tickers<I, S>(tickers: I) -> Vec<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut normalized_tickers = Vec::new();
    let mut seen_tickers = HashSet::new();
    for ticker in tickers {
        let normalized_ticker = ticker.as_ref().trim().to_uppercase();
        if normalized_ticker.is_empty() || !seen_tickers.insert(normalized_ticker.clone()) {
            continue;
        }
        normalized_tickers.push(normalized_ticker);
    }
    normalized_tickers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_upper_cases_and_drops_duplicates() {
        assert_eq!(
            normalize_tickers(" aapl, MSFT, aapl, , nvda ".split(',')),
            ["AAPL", "MSFT", "NVDA"]
        );
        assert_eq!(normalize_tickers(["nvda", "NVDA"]), ["NVDA"]);
        assert!(normalize_tickers(Vec::<String>::new()).is_empty());
    }
}
