use super::Occurrence;

// Compare given-name components in order. Two different expanded names never
// match solely because they start with the same letter.
fn abbreviated_name_matches(left: &str, right: &str) -> bool {
    let (Some((lf, lg)), Some((rf, rg))) = (left.split_once(','), right.split_once(',')) else {
        return false;
    };
    if lf.trim().is_empty() || lf.trim() != rf.trim() {
        return false;
    }
    let parts = |ch: char| ch.is_whitespace() || matches!(ch, '.' | '-');
    let mut left = lg.split(parts).filter(|v| !v.is_empty());
    let mut right = rg.split(parts).filter(|v| !v.is_empty());
    let mut has_initial = false;
    loop {
        match (left.next(), right.next()) {
            (None, None) => return has_initial,
            (Some(a), Some(b))
                if a.chars().all(char::is_alphabetic) && b.chars().all(char::is_alphabetic) =>
            {
                let initial = a.chars().count() == 1 || b.chars().count() == 1;
                if a != b && !(initial && a.chars().next() == b.chars().next()) {
                    return false;
                }
                has_initial |= initial;
            }
            _ => return false,
        }
    }
}

impl Occurrence<'_> {
    /// The first author differs in initial form, and all listed authors
    /// correspond in order. This comparison supplies inspection evidence only.
    pub fn authors_match_by_initials(&self, other: &Self) -> bool {
        let (Some(left), Some(right)) = (self.authors(), other.authors()) else {
            return false;
        };
        left.len() == right.len()
            && left.first() != right.first()
            && left
                .iter()
                .zip(right)
                .all(|(a, b)| a == &b || abbreviated_name_matches(a, &b))
    }
}
