//! Which page of a booklet is shown.

/// The page `step` pages away from `number`, counted from 0, staying inside the booklet.
pub fn turned(number: usize, step: isize, count: usize) -> usize {
    number
        .saturating_add_signed(step)
        .min(count.saturating_sub(1))
}

/// Such as "2 of 16"; empty while the booklet is not known.
pub fn position(number: usize, count: usize) -> String {
    if count == 0 {
        return String::new();
    }
    format!("{} of {count}", number + 1)
}

/// What the booklet's route is about: which of the album's booklets, and the album.
pub fn subject(entry: usize, album: &str) -> String {
    format!("{entry}:{album}")
}

/// The booklet and the album a `subject` names; a bare album means its first.
pub fn parts(subject: &str) -> (usize, &str) {
    subject
        .split_once(':')
        .and_then(|(entry, album)| Some((entry.parse().ok()?, album)))
        .unwrap_or((0, subject))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_stops_at_both_covers() {
        assert_eq!(turned(0, 1, 6), 1);
        assert_eq!(turned(0, -1, 6), 0);
        assert_eq!(turned(5, 1, 6), 5);
        assert_eq!(turned(0, 1, 0), 0);
    }

    #[test]
    fn the_position_counts_from_one() {
        assert_eq!(position(1, 16), "2 of 16");
        assert_eq!(position(0, 0), "");
    }
}
