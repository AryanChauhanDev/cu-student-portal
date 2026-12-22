//! Expand spans on visible-cell snapshots without running scripts or touching the portal.

use super::{parse_structured_table, Capture, Section};

const MAX_ROWS: usize = 500;
const MAX_COLUMNS: usize = 64;
const MAX_COL_SPAN: usize = 32;
const MAX_CELL_BYTES: usize = 8_192;

#[derive(Clone, Copy, Debug)]
pub struct VisibleCell<'a> {
    pub text: &'a str,
    pub rows: u16,
    pub columns: u8,
}

impl<'a> VisibleCell<'a> {
    pub fn plain(text: &'a str) -> Self {
        Self {
            text,
            rows: 1,
            columns: 1,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GridError {
    InvalidSpan,
    OccupiedColumn,
    OversizedCell,
}

#[derive(Debug, Eq, PartialEq)]
pub struct VisibleGrid<'a> {
    pub values: Vec<Vec<&'a str>>,
    pub incomplete: bool,
}

/// Replicates visible cells occupying multiple rows/columns. Interior holes
/// remain blank. An invalid or overlapping range is not shifted or guessed.
pub fn expand_visible_grid<'a>(rows: &[&[VisibleCell<'a>]]) -> Result<VisibleGrid<'a>, GridError> {
    let mut values = Vec::new();
    let mut carried = [None::<(&str, usize)>; MAX_COLUMNS];
    for input in rows.iter().take(MAX_ROWS) {
        let mut current = [None::<&str>; MAX_COLUMNS];
        for (index, span) in carried.iter_mut().enumerate() {
            if let Some((value, remaining)) = *span {
                current[index] = Some(value);
                *span = (remaining > 1).then_some((value, remaining.saturating_sub(1)));
            }
        }
        let mut column = 0;
        for cell in *input {
            if cell.text.len() > MAX_CELL_BYTES {
                return Err(GridError::OversizedCell);
            }
            let width = usize::from(cell.columns);
            let height = usize::from(cell.rows);
            if !(1..=MAX_COL_SPAN).contains(&width) || !(1..=MAX_ROWS).contains(&height) {
                return Err(GridError::InvalidSpan);
            }
            while column < MAX_COLUMNS && current[column].is_some() {
                column += 1;
            }
            let end = column + width;
            if end > MAX_COLUMNS {
                return Err(GridError::InvalidSpan);
            }
            if current[column..end].iter().any(Option::is_some) {
                return Err(GridError::OccupiedColumn);
            }
            for index in column..end {
                current[index] = Some(cell.text);
                carried[index] = (height > 1).then_some((cell.text, height - 1));
            }
            column = end;
        }
        let width = current
            .iter()
            .rposition(Option::is_some)
            .map_or(0, |index| index + 1);
        values.push(
            current[..width]
                .iter()
                .map(|value| value.unwrap_or(""))
                .collect(),
        );
    }
    Ok(VisibleGrid {
        values,
        incomplete: rows.len() > MAX_ROWS || carried.iter().any(Option::is_some),
    })
}

/// Parse explicit headers and bounded spanned body rows from one positively
/// identified section. The caller selects the actual header, not a title row.
pub fn parse_spanned_structured_table(
    target: Section,
    verified_section: Option<Section>,
    selected_semester: Option<&str>,
    headers: &[&str],
    rows: &[&[VisibleCell<'_>]],
) -> Capture {
    if verified_section != Some(target) {
        return Capture::UncertainPage;
    }
    let Ok(grid) = expand_visible_grid(rows) else {
        return Capture::UncertainPage;
    };
    let refs: Vec<_> = grid.values.iter().map(Vec::as_slice).collect();
    match parse_structured_table(target, verified_section, selected_semester, headers, &refs) {
        Capture::Rows {
            rows,
            rejected_rows,
            limited,
        } => Capture::Rows {
            rows,
            rejected_rows,
            limited: limited || grid.incomplete,
        },
        result => result,
    }
}
