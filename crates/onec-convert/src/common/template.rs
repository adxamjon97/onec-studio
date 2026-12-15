//! Fixed files written from templates in `templates/` (built into the binary with `include_str!`).
//!
//! A template is the file as the target tool writes it; `{name}` marks a value to put in.
//! Every `{name}` must get a value and every value must be used, so a typo fails loudly.
//! Line ends become CRLF, as EDT and Designer write them.
use anyhow::{bail, Result};

/// Puts `vars` into `{name}` places of `src` (values as given: escape XML before if needed).
pub fn fill(src: &str, vars: &[(&str, &str)]) -> Result<Vec<u8>> {
    let mut out = String::with_capacity(src.len() + 64);
    let mut used = vec![false; vars.len()];
    let mut rest = src;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let close = after.find('}').filter(|&c| {
            c > 0
                && after[..c]
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        });
        let Some(close) = close else {
            out.push('{');
            rest = after;
            continue;
        };
        let key = &after[..close];
        let Some(i) = vars.iter().position(|(k, _)| *k == key) else {
            bail!("template: no value for {{{key}}}");
        };
        used[i] = true;
        out.push_str(vars[i].1);
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    if let Some(i) = used.iter().position(|u| !u) {
        bail!("template: value {} is not used", vars[i].0);
    }
    Ok(out.replace("\r\n", "\n").replace('\n', "\r\n").into_bytes())
}

#[cfg(test)]
mod tests {
    use super::fill;

    #[test]
    fn fills_and_checks() {
        let t = "<a>{x}</a>\n<b>{y}{x}</b>\n{ not a key } {}\n";
        assert_eq!(
            fill(t, &[("x", "1"), ("y", "2")]).unwrap(),
            b"<a>1</a>\r\n<b>21</b>\r\n{ not a key } {}\r\n"
        );
        assert!(fill("{x}", &[]).is_err());
        assert!(fill("x", &[("x", "1")]).is_err());
    }
}
