use std::cmp::Reverse;

use thiserror::Error;

use crate::FrameSize;

/// Absorbs `f32` rounding when a print fits exactly.
const EPSILON_MM: f32 = 0.001;

/// One copy to print. `id` identifies the photo and may repeat.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Print {
    pub id: usize,
    pub size: FrameSize,
    /// Orientation of the photo.
    pub landscape: bool,
}

/// Position on a sheet, origin at the top left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub id: usize,
    pub x_mm: f32,
    pub y_mm: f32,
    pub width_mm: f32,
    pub height_mm: f32,
    /// Turned 90 degrees relative to the photo.
    pub rotated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paper {
    pub width_mm: f32,
    pub height_mm: f32,
    pub margin_mm: f32,
    pub gap_mm: f32,
    /// Strip reserved above the bottom margin for the sheet index.
    pub index_mm: f32,
}

impl Paper {
    pub fn letter(margin_mm: f32) -> Self {
        Self {
            width_mm: 215.9,
            height_mm: 279.4,
            margin_mm,
            gap_mm: 3.0,
            index_mm: 4.0,
        }
    }

    fn usable_width(&self) -> f32 {
        self.width_mm - 2.0 * self.margin_mm
    }

    fn usable_height(&self) -> f32 {
        self.height_mm - 2.0 * self.margin_mm - self.index_mm
    }
}

#[derive(Debug, Error, PartialEq)]
pub enum LayoutError {
    #[error("print {id} does not fit on the paper")]
    DoesNotFit { id: usize },
}

#[derive(Clone, Copy)]
struct Orientation {
    width_mm: f32,
    height_mm: f32,
    rotated: bool,
}

struct Shelf {
    height_mm: f32,
    used_mm: f32,
    /// `x_mm` is relative to the shelf until the sheet is centred.
    items: Vec<Placement>,
}

impl Shelf {
    fn next_x(&self, gap_mm: f32) -> f32 {
        if self.items.is_empty() {
            0.0
        } else {
            self.used_mm + gap_mm
        }
    }

    fn try_push(&mut self, id: usize, o: Orientation, paper: &Paper) -> bool {
        let x_mm = self.next_x(paper.gap_mm);
        let fits = o.height_mm <= self.height_mm + EPSILON_MM
            && x_mm + o.width_mm <= paper.usable_width() + EPSILON_MM;
        if fits {
            self.used_mm = x_mm + o.width_mm;
            self.items.push(Placement {
                id,
                x_mm,
                y_mm: 0.0,
                width_mm: o.width_mm,
                height_mm: o.height_mm,
                rotated: o.rotated,
            });
        }
        fits
    }
}

/// Orientations that fit an empty sheet: most per shelf first, then the lowest.
fn orientations(print: &Print, paper: &Paper) -> Vec<Orientation> {
    let (short, long) = (print.size.width_mm, print.size.height_mm);
    let (width_mm, height_mm) = if print.landscape {
        (long, short)
    } else {
        (short, long)
    };
    let mut options: Vec<_> = [
        Orientation {
            width_mm,
            height_mm,
            rotated: false,
        },
        Orientation {
            width_mm: height_mm,
            height_mm: width_mm,
            rotated: true,
        },
    ]
    .into_iter()
    .filter(|o| {
        o.width_mm <= paper.usable_width() + EPSILON_MM
            && o.height_mm <= paper.usable_height() + EPSILON_MM
    })
    .collect();
    let per_shelf = |o: &Orientation| {
        ((paper.usable_width() + paper.gap_mm + EPSILON_MM) / (o.width_mm + paper.gap_mm)).floor()
            as u32
    };
    options.sort_by(|a, b| {
        Reverse(per_shelf(a))
            .cmp(&Reverse(per_shelf(b)))
            .then(a.height_mm.total_cmp(&b.height_mm))
    });
    options
}

fn height_used(shelves: &[Shelf], gap_mm: f32) -> f32 {
    shelves.iter().map(|s| s.height_mm + gap_mm).sum()
}

/// Adds a shelf to the first sheet with room, or to a new sheet.
fn add_shelf(sheets: &mut Vec<Vec<Shelf>>, id: usize, options: &[Orientation], paper: &Paper) {
    let shelf = |o: &Orientation| {
        let mut shelf = Shelf {
            height_mm: o.height_mm,
            used_mm: 0.0,
            items: Vec::new(),
        };
        shelf.try_push(id, *o, paper);
        shelf
    };
    for shelves in sheets.iter_mut() {
        let free = paper.usable_height() - height_used(shelves, paper.gap_mm);
        if let Some(o) = options.iter().find(|o| o.height_mm <= free + EPSILON_MM) {
            shelves.push(shelf(o));
            return;
        }
    }
    sheets.extend(options.first().map(|o| vec![shelf(o)]));
}

fn place(shelves: Vec<Shelf>, paper: &Paper) -> Vec<Placement> {
    let mut y_mm = paper.margin_mm;
    let mut placements = Vec::new();
    for shelf in shelves {
        let left = paper.margin_mm + (paper.usable_width() - shelf.used_mm) / 2.0;
        placements.extend(shelf.items.into_iter().map(|p| Placement {
            x_mm: left + p.x_mm,
            y_mm,
            ..p
        }));
        y_mm += shelf.height_mm + paper.gap_mm;
    }
    placements
}

/// Packs prints into sheets of shelves, largest first.
// shortcut: greedy shelf packing, not optimal; revisit if it wastes noticeable paper.
pub fn layout(prints: &[Print], paper: &Paper) -> Result<Vec<Vec<Placement>>, LayoutError> {
    let area = |p: &Print| p.size.width_mm * p.size.height_mm;
    let mut sorted: Vec<&Print> = prints.iter().collect();
    sorted.sort_by(|a, b| area(b).total_cmp(&area(a)));

    let mut sheets: Vec<Vec<Shelf>> = Vec::new();
    for print in sorted {
        let options = orientations(print, paper);
        if options.is_empty() {
            return Err(LayoutError::DoesNotFit { id: print.id });
        }
        let placed = sheets
            .iter_mut()
            .flatten()
            .any(|shelf| options.iter().any(|o| shelf.try_push(print.id, *o, paper)));
        if !placed {
            add_shelf(&mut sheets, print.id, &options, paper);
        }
    }
    Ok(sheets.into_iter().map(|s| place(s, paper)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n_prints(n: usize, width_mm: f32, height_mm: f32) -> Vec<Print> {
        let size = FrameSize {
            width_mm,
            height_mm,
        };
        (0..n)
            .map(|id| Print {
                id,
                size,
                landscape: false,
            })
            .collect()
    }

    fn assert_close(actual: &[(f32, f32, f32)], expected: &[(f32, f32, f32)]) {
        assert_eq!(actual.len(), expected.len(), "{actual:?}");
        for (a, e) in actual.iter().zip(expected) {
            let close = |a: f32, e: f32| (a - e).abs() < 0.01;
            assert!(
                close(a.0, e.0) && close(a.1, e.1) && close(a.2, e.2),
                "{actual:?} != {expected:?}"
            );
        }
    }

    #[test]
    fn three_10x15_per_letter_sheet() {
        let pages = layout(&n_prints(3, 100.0, 150.0), &Paper::letter(5.0)).unwrap();
        assert_eq!(pages.len(), 1);
        let xy: Vec<_> = pages[0]
            .iter()
            .map(|p| (p.x_mm, p.y_mm, p.width_mm))
            .collect();
        assert_close(
            &xy,
            &[
                (6.45, 5.0, 100.0),
                (109.45, 5.0, 100.0),
                (32.95, 158.0, 150.0),
            ],
        );
    }

    #[test]
    fn counts_per_sheet() {
        for (w, h, n, sheets) in [
            (100.0, 150.0, 11, 4),
            (130.0, 180.0, 2, 1),
            (150.0, 200.0, 2, 2),
        ] {
            assert_eq!(
                layout(&n_prints(n, w, h), &Paper::letter(5.0))
                    .unwrap()
                    .len(),
                sheets
            );
        }
    }

    #[test]
    fn oversize_print_is_an_error() {
        assert_eq!(
            layout(&n_prints(1, 220.0, 300.0), &Paper::letter(5.0)),
            Err(LayoutError::DoesNotFit { id: 0 })
        );
    }

    #[test]
    fn mixed_sizes_never_overlap_nor_leave_the_margins() {
        let mut prints = n_prints(4, 100.0, 150.0);
        prints.extend(n_prints(2, 130.0, 180.0));
        prints.extend(n_prints(1, 150.0, 200.0));
        for (id, p) in prints.iter_mut().enumerate() {
            p.id = id;
        }
        let pages = layout(&prints, &Paper::letter(5.0)).unwrap();
        let mut seen: Vec<usize> = pages.iter().flatten().map(|p| p.id).collect();
        seen.sort();
        assert_eq!(seen, (0..7).collect::<Vec<_>>());
        for page in &pages {
            for (i, a) in page.iter().enumerate() {
                assert!(a.x_mm >= 4.99 && a.y_mm >= 4.99);
                assert!(a.x_mm + a.width_mm <= 210.91 && a.y_mm + a.height_mm <= 270.41);
                for b in &page[i + 1..] {
                    assert!(
                        a.x_mm + a.width_mm + 2.99 <= b.x_mm
                            || b.x_mm + b.width_mm + 2.99 <= a.x_mm
                            || a.y_mm + a.height_mm + 2.99 <= b.y_mm
                            || b.y_mm + b.height_mm + 2.99 <= a.y_mm
                    );
                }
            }
        }
    }

    #[test]
    fn copies_share_an_id_and_rotation_is_relative_to_the_photo() {
        let mut prints = n_prints(1, 100.0, 150.0);
        prints[0].landscape = true;
        prints.push(prints[0]);
        let pages = layout(&prints, &Paper::letter(5.0)).unwrap();
        // Portrait on paper fits two per shelf, so a landscape photo is turned.
        let got: Vec<_> = pages[0]
            .iter()
            .map(|p| (p.id, p.width_mm, p.rotated))
            .collect();
        assert_eq!(got, [(0, 100.0, true), (0, 100.0, true)]);
    }
}
