//! A conservative subset for isolated documents. Both preloader and worker
//! check the intersection of policies. Unsupported sources fail closed.
#[derive(Debug, Default)]
pub(super) struct Rules {
    allow: Vec<Vec<String>>,
    deny: bool,
}
impl Rules {
    pub(super) fn new(headers: &[String]) -> Self {
        let mut out = Self::default();
        for header in headers.iter().flat_map(|s| s.split(',')) {
            let mut lists = [vec![], vec![], vec![]];
            for d in header.split(';') {
                let mut words = d.split_ascii_whitespace();
                let Some(name) = words.next() else { continue };
                let i = match name.to_ascii_lowercase().as_str() {
                    "sandbox" | "trusted-types" | "require-trusted-types-for" => {
                        out.deny = true;
                        continue;
                    }
                    "script-src-elem" => 0,
                    "script-src" => 1,
                    "default-src" => 2,
                    _ => continue,
                };
                lists[i].push(words.map(str::to_owned).collect::<Vec<_>>());
            }
            if let Some(selected) = lists.into_iter().find(|v| !v.is_empty()) {
                out.allow.extend(selected)
            }
        }
        out
    }
    pub(super) fn blocked(&self) -> bool {
        self.deny
            || self
                .allow
                .iter()
                .any(|list| list.iter().all(|s| s.eq_ignore_ascii_case("'none'")))
    }
    /// External scripts have an additional same-origin check at each end of IPC.
    pub(super) fn permits(&self, nonce: &str, external: bool) -> bool {
        !self.blocked()
            && self.allow.iter().all(|list| {
                let mut inline = false;
                let mut own = false;
                let mut restricted = false;
                let mut strict = false;
                for entry in list {
                    let token = entry.to_ascii_lowercase();
                    if token == "'unsafe-inline'" {
                        inline = true
                    }
                    if token == "'self'" {
                        own = true
                    }
                    if token == "'strict-dynamic'" {
                        strict = true
                    }
                    if token.starts_with("'sha") || token.starts_with("'nonce-") {
                        restricted = true
                    }
                    if !nonce.is_empty()
                        && nonce
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"+/-_=".contains(&b))
                        && token.starts_with("'nonce-")
                        && entry.strip_suffix('\'').and_then(|s| s.get(7..)) == Some(nonce)
                    {
                        return true;
                    }
                }
                !strict && if external { own } else { inline && !restricted }
            })
    }
}
#[cfg(test)]
mod tests {
    use super::Rules;
    #[test]
    fn policies_intersect() {
        let r = Rules::new(&[
            "default-src 'none';script-src 'nonce-AbC' 'strict-dynamic' 'unsafe-inline' 'self'"
                .into(),
            "script-src-elem 'nonce-AbC'".into(),
        ]);
        assert!(r.permits("AbC", false));
        assert!(!r.permits("abc", false));
        assert!(!r.permits("", true));
        let same = Rules::new(&["script-src 'self'".into()]);
        assert!(same.permits("", true));
        assert!(!same.permits("", false));
        for bad in [
            "script-src 'nonce-AbC',default-src 'none'",
            "script-src 'unsafe-inline' 'sha256-aaaa'",
            "script-src 'nonce-AbC';script-src 'none'",
            "sandbox",
            "require-trusted-types-for 'script'",
        ] {
            assert!(!Rules::new(&[bad.into()]).permits("AbC", false))
        }
        assert!(Rules::new(&["frame-ancestors 'none'".into()]).permits("", false));
    }
}
