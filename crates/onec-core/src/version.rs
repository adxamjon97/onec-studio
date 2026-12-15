//! Dotted versions as they appear on the site and on disk: 8.3.25.1394, 2024.2.6, 11.4.13.71 (from 1C_Loader).

use std::cmp::Ordering;

/// Numeric parts of a version; non-numeric tails (e.g. "+7") are ignored.
pub fn parts(v: &str) -> Vec<u64> {
    v.split(['.', '_', '-', '+'])
        .map_while(|p| p.parse().ok())
        .collect()
}

pub fn cmp(a: &str, b: &str) -> Ordering {
    parts(a).cmp(&parts(b)).then_with(|| a.cmp(b))
}

/// `have` equals `want`, or extends it: "2024.2.6.7" satisfies "2024.2.6".
pub fn matches(want: &str, have: &str) -> bool {
    let (w, h) = (parts(want), parts(have));
    !w.is_empty() && h.starts_with(&w)
}

/// Sorts newest first.
pub fn sort_desc(v: &mut [String]) {
    v.sort_by(|a, b| cmp(b, a));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_numerically() {
        assert_eq!(cmp("8.3.9.2170", "8.3.25.1394"), Ordering::Less);
        assert_eq!(cmp("2024.2.6", "2024.10.1"), Ordering::Less);
        let mut v = vec!["8.3.9.1".to_string(), "8.3.25.1394".into(), "8.5.1.1150".into()];
        sort_desc(&mut v);
        assert_eq!(v, ["8.5.1.1150", "8.3.25.1394", "8.3.9.1"]);
    }

    #[test]
    fn prefix_match() {
        assert!(matches("2024.2.6", "2024.2.6.7"));
        assert!(matches("11.4.13.71", "11_4_13_71"));
        assert!(!matches("2024.2.6", "2024.2.5"));
        assert!(!matches("", "1.0"));
    }
}
