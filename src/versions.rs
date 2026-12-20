use super::valid_version;
pub(super) fn parts(s: &str) -> Option<[u32; 3]> {
    if !valid_version(s) {
        return None;
    }
    let mut nums = s.split('.');
    Some([
        nums.next()?.parse().ok()?,
        nums.next()?.parse().ok()?,
        nums.next()?.parse().ok()?,
    ])
}

pub(super) fn matches(req: &str, version: &str) -> bool {
    let Some(v) = parts(version) else {
        return false;
    };
    let Some(base) = req.strip_prefix(['^', '~']) else {
        return req == version;
    };
    let Some(min) = parts(base) else { return false };
    let same = if req.starts_with('~') {
        2
    } else {
        min.iter().position(|&n| n != 0).map_or(3, |i| i + 1)
    };
    v >= min && v[..same] == min[..same]
}

pub(super) fn latest<'a>(
    releases: &'a std::collections::BTreeSet<(String, String)>,
    name: &str,
    req: &str,
) -> Option<&'a str> {
    releases
        .iter()
        .filter(|(n, v)| n == name && matches(req, v))
        .map(|(_, v)| v.as_str())
        .max_by_key(|v| parts(v))
}

#[test]
fn range_bounds() {
    assert!(matches("^1.2.0", "1.10.0"));
    assert!(!matches("~1.2.0", "1.3.0"));
    assert!(!matches("^0.2.3", "0.3.0"));
    assert!(!matches("^0.0.1", "0.0.2"));
    assert!(!matches("^1.2.0", "1.1.9"));
    assert!(!matches("~1.0", "1.0.1"));
}
