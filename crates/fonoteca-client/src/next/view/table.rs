//! What a table of columns of `browse` draws, for any item the table lists: the headings, how wide
//! each is, and a row's cells as text.

use crate::browse::{Column, Table, narrowest};

const COLUMN_GAP: f32 = 16.0;
/// `Theme.compact-actions-breakpoint`: a narrower window has the narrow `Margins`.
const NARROW_BELOW: f32 = 1100.0;

/// What a row takes of the window's width besides the columns, as drawn: the sidebar, the page's
/// padding, the row's padding, the cover, the heart and the menu button, and the gaps between them
/// and the columns.
fn around_columns(page_width: f32) -> f32 {
    let page_padding = if page_width < NARROW_BELOW {
        12.0
    } else {
        68.0
    };
    240.0 + 2.0 * page_padding + 2.0 * 12.0 + 40.0 + 2.0 * 32.0 + 3.0 * COLUMN_GAP
}
/// What the phone's second line puts between its parts.
const DETAIL_SEPARATOR: &str = " · ";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sorted {
    No,
    Ascending,
    Descending,
}

#[derive(Debug)]
pub struct Heading {
    pub label: &'static str,
    pub sorted: Sorted,
    pub is_numeric: bool,
    pub width: f32,
}

/// What a page that has not said how wide it is gets: the desktop window's.
pub const DEFAULT_PAGE_WIDTH: f32 = 1440.0;

/// The first of `wanted` columns that fit a page `page_width` wide at their narrowest, at least
/// one: a column that would only be cut to a few letters is left out instead, from the last.
pub fn columns_that_fit(wanted: &[f32], page_width: f32) -> usize {
    let mut fitting = wanted.len();
    while fitting > 1 {
        let least: f32 = wanted[..fitting]
            .iter()
            .map(|&width| narrowest(width))
            .sum();
        let gaps = COLUMN_GAP * fitting.saturating_sub(2) as f32;
        if page_width - around_columns(page_width) - gaps >= least {
            break;
        }
        fitting -= 1;
    }
    fitting
}

/// The headings of `drawn`, the columns of `all` the table shows, for a page `page_width` wide.
pub fn headings<T>(
    all: &[Column<T>],
    table: &Table,
    drawn: &[usize],
    page_width: f32,
) -> Vec<Heading> {
    let wanted: Vec<f32> = drawn.iter().map(|&column| all[column].width).collect();
    drawn
        .iter()
        .zip(fitted_widths(&wanted, page_width))
        .map(|(&column, width)| Heading {
            label: all[column].title,
            sorted: match (table.sort == Some(column), table.descending) {
                (false, _) => Sorted::No,
                (true, false) => Sorted::Ascending,
                (true, true) => Sorted::Descending,
            },
            is_numeric: all[column].number.is_some(),
            width,
        })
        .collect()
}

/// The widths of columns that each like to be `wanted` wide, for a page `page_width` wide: as wide
/// as each likes when they fit, the first taking what is left over; else narrower, and below the
/// least each needs only when even those do not fit, as they do not on a tablet: the texts are cut
/// short then.
pub fn fitted_widths(wanted: &[f32], page_width: f32) -> Vec<f32> {
    let gaps = COLUMN_GAP * wanted.len().saturating_sub(2) as f32;
    let room = page_width - around_columns(page_width) - gaps;
    let least: Vec<f32> = wanted.iter().map(|&width| narrowest(width)).collect();
    let (wanted_total, least_total) = (wanted.iter().sum::<f32>(), least.iter().sum::<f32>());
    if room >= wanted_total {
        let mut widths = wanted.to_vec();
        widths[0] += room - wanted_total;
        return widths;
    }
    if room <= least_total {
        let shrink = room.max(0.0) / least_total;
        return least.iter().map(|width| width * shrink).collect();
    }
    let share = (room - least_total) / (wanted_total - least_total);
    wanted
        .iter()
        .zip(&least)
        .map(|(wanted, least)| least + share * (wanted - least))
        .collect()
}

/// How the table is sorted, in words.
pub fn sort_label<T>(all: &[Column<T>], table: &Table) -> String {
    match table.sort {
        None => "Library order".to_owned(),
        Some(column) if table.descending => format!("{}, descending", all[column].title),
        Some(column) => all[column].title.to_owned(),
    }
}

/// `parts` with the empty ones left out, as the phone's second line says them.
pub fn joined(parts: &[&str]) -> String {
    let filled: Vec<&str> = parts
        .iter()
        .copied()
        .filter(|part| !part.is_empty())
        .collect();
    filled.join(DETAIL_SEPARATOR)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_that_fit_keep_their_width_and_the_first_takes_the_rest() {
        let widths = fitted_widths(&[200.0, 100.0], 1200.0);
        assert_eq!(widths[1], 100.0);
        assert!(widths[0] > 200.0);
    }

    #[test]
    fn columns_that_do_not_fit_are_narrower_but_never_wider() {
        let wanted = [200.0, 170.0, 100.0];
        let widths = fitted_widths(&wanted, 900.0);
        assert!(
            widths
                .iter()
                .zip(wanted)
                .all(|(width, wanted)| *width <= wanted)
        );
        assert!(widths.iter().all(|width| *width > 0.0));
    }

    #[test]
    fn narrower_columns_fill_the_room_there_is() {
        let wanted = [200.0, 170.0, 100.0];
        let total: f32 = wanted.iter().sum();
        let page = around_columns(0.0) + COLUMN_GAP + total * 0.8;
        let filled: f32 = fitted_widths(&wanted, page).iter().sum();
        assert!((filled - total * 0.8).abs() < 0.5, "{filled}");
    }

    #[test]
    fn a_page_with_no_room_leaves_no_negative_width() {
        assert!(
            fitted_widths(&[200.0, 100.0], 100.0)
                .iter()
                .all(|width| *width >= 0.0)
        );
    }

    #[test]
    fn a_narrow_page_leaves_out_the_last_columns_but_never_the_first() {
        let wanted = [200.0, 170.0, 88.0, 96.0];
        assert_eq!(columns_that_fit(&wanted, 1440.0), 4);
        assert_eq!(columns_that_fit(&wanted, 788.0), 3);
        assert_eq!(columns_that_fit(&wanted, 0.0), 1);
        assert_eq!(columns_that_fit(&[], 900.0), 0);
    }

    #[test]
    fn what_is_empty_is_left_out_of_the_second_line() {
        assert_eq!(joined(&["Bach", "", "1721"]), "Bach · 1721");
    }
}
