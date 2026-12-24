use miniz_oxide::deflate::compress_to_vec_zlib;
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Str};
use photo_editor_core::{Paper, Placement};
use unicode_normalization::UnicodeNormalization;

use crate::{PixelData, Source};

const FLATE_LEVEL: u8 = 6;
const FONT: Name<'static> = Name(b"F1");
const INDEX_SIZE_PT: f32 = 6.0;
/// Baseline above the bottom of the index strip, leaving room for descenders.
const INDEX_BASELINE_PT: f32 = 2.0;
const MARK_LENGTH_MM: f32 = 3.0;
const MARK_OFFSET_MM: f32 = 1.0;
const MARK_WIDTH_PT: f32 = 0.25;
/// Helvetica advances for ASCII 32 to 126, in thousandths of the font size.
#[rustfmt::skip]
const HELVETICA: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278,
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556,
    1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778,
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556,
    333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556,
    556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];
/// No Helvetica glyph is much wider than this, so truncation errs on the safe side.
const WIDEST_ADVANCE: u16 = 1000;

/// A straight line on a sheet, in millimetres, origin at the top left.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Segment {
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
}

fn pt(mm: f32) -> f32 {
    mm * 72.0 / 25.4
}

/// Writes one PDF page per layout page. Each `Placement::id` indexes both
/// `sources` and `labels`.
///
/// # Panics
///
/// If an id is out of range for `sources` or `labels`.
pub fn write_sheets(
    pages: &[Vec<Placement>],
    sources: &[Source],
    labels: &[String],
    paper: &Paper,
) -> Vec<u8> {
    let mut pdf = Pdf::new();
    let mut last_id = 0;
    let mut next_ref = || {
        last_id += 1;
        Ref::new(last_id)
    };
    let (catalog_id, tree_id, font_id) = (next_ref(), next_ref(), next_ref());
    let mut catalog = pdf.catalog(catalog_id);
    catalog.pages(tree_id);
    // Prints must come out at physical size, so ask viewers not to fit to page.
    catalog
        .insert(Name(b"ViewerPreferences"))
        .dict()
        .pair(Name(b"PrintScaling"), Name(b"None"));
    catalog.finish();
    pdf.type1_font(font_id)
        .base_font(Name(b"Helvetica"))
        .encoding_predefined(Name(b"WinAnsiEncoding"));

    // One XObject per source, however many copies and pages use it.
    let mut images: Vec<Option<Ref>> = vec![None; sources.len()];
    for placement in pages.iter().flatten() {
        if images[placement.id].is_none() {
            let image_id = next_ref();
            let source = &sources[placement.id];
            let icc = source.icc.as_deref().map(|profile| (next_ref(), profile));
            write_image(&mut pdf, image_id, source, icc);
            images[placement.id] = Some(image_id);
        }
    }

    // Rounded so that letter is exactly 612 x 792.
    let media_box = Rect::new(
        0.0,
        0.0,
        pt(paper.width_mm).round(),
        pt(paper.height_mm).round(),
    );
    let mut page_ids = Vec::new();
    for (number, placements) in pages.iter().enumerate() {
        let (page_id, content_id) = (next_ref(), next_ref());
        page_ids.push(page_id);

        let mut page = pdf.page(page_id);
        page.media_box(media_box)
            .parent(tree_id)
            .contents(content_id);
        let mut resources = page.resources();
        resources.fonts().pair(FONT, font_id);
        let mut x_objects = resources.x_objects();
        let mut ids: Vec<usize> = placements.iter().map(|p| p.id).collect();
        ids.sort_unstable();
        ids.dedup();
        for id in ids {
            if let Some(image_id) = images[id] {
                x_objects.pair(Name(image_name(id).as_bytes()), image_id);
            }
        }
        x_objects.finish();
        resources.finish();
        page.finish();

        let heading = format!("Hoja {} de {}", number + 1, pages.len());
        let width_pt = pt(paper.width_mm - 2.0 * paper.margin_mm);
        let index = index_line(&heading, placements, labels, width_pt);
        pdf.stream(content_id, &page_content(placements, &index, paper));
    }
    let count = page_ids.len() as i32;
    pdf.pages(tree_id).kids(page_ids).count(count);
    pdf.finish()
}

fn image_name(id: usize) -> String {
    format!("Im{id}")
}

fn write_image(pdf: &mut Pdf, id: Ref, source: &Source, icc: Option<(Ref, &[u8])>) {
    if let Some((icc_id, profile)) = icc {
        // `load` only keeps profiles of RGB images.
        pdf.icc_profile(icc_id, profile).n(3);
    }
    let packed;
    let (filter, data) = match &source.data {
        PixelData::Jpeg(bytes) => (Filter::DctDecode, bytes),
        PixelData::Rgb(pixels) => {
            packed = compress_to_vec_zlib(pixels, FLATE_LEVEL);
            (Filter::FlateDecode, &packed)
        }
    };
    let mut image = pdf.image_xobject(id, data);
    image.filter(filter);
    image.width(source.width_px as i32);
    image.height(source.height_px as i32);
    image.bits_per_component(8);
    match icc {
        Some((icc_id, _)) => image.color_space().icc_based(icc_id),
        None => image.color_space().device_rgb(),
    }
}

/// Maps the image's unit square onto the placement. PDF's origin is bottom left.
fn image_matrix(p: &Placement, paper: &Paper) -> [f32; 6] {
    let (width, height) = (pt(p.width_mm), pt(p.height_mm));
    let x = pt(p.x_mm);
    let y = pt(paper.height_mm - p.y_mm - p.height_mm);
    if p.rotated {
        // 90 degrees clockwise: the photo's right points down, its top right.
        [0.0, -height, width, 0.0, x, y + height]
    } else {
        [width, 0.0, 0.0, height, x, y]
    }
}

fn page_content(placements: &[Placement], index: &[u8], paper: &Paper) -> Vec<u8> {
    let mut content = Content::new();
    for placement in placements {
        content.save_state();
        content.transform(image_matrix(placement, paper));
        content.x_object(Name(image_name(placement.id).as_bytes()));
        content.restore_state();
    }
    content.set_stroke_gray(0.0);
    content.set_line_width(MARK_WIDTH_PT);
    for s in cut_marks(placements, paper) {
        content.move_to(pt(s.x1), pt(paper.height_mm - s.y1));
        content.line_to(pt(s.x2), pt(paper.height_mm - s.y2));
        content.stroke();
    }
    content.begin_text();
    content.set_font(FONT, INDEX_SIZE_PT);
    content.next_line(pt(paper.margin_mm), pt(paper.margin_mm) + INDEX_BASELINE_PT);
    content.show(Str(index));
    content.end_text();
    content.finish().to_vec()
}

/// Two marks per corner, in line with the edges, dropping any that would print
/// on a photo or fall off the sheet.
fn cut_marks(page: &[Placement], paper: &Paper) -> Vec<Segment> {
    let near = MARK_OFFSET_MM;
    let far = MARK_OFFSET_MM + MARK_LENGTH_MM;
    let segment = |x1, y1, x2, y2| Segment { x1, y1, x2, y2 };
    page.iter()
        .flat_map(|p| {
            let (left, right) = (p.x_mm, p.x_mm + p.width_mm);
            let (top, bottom) = (p.y_mm, p.y_mm + p.height_mm);
            [
                segment(left - far, top, left - near, top),
                segment(left, top - far, left, top - near),
                segment(right + near, top, right + far, top),
                segment(right, top - far, right, top - near),
                segment(left - far, bottom, left - near, bottom),
                segment(left, bottom + near, left, bottom + far),
                segment(right + near, bottom, right + far, bottom),
                segment(right, bottom + near, right, bottom + far),
            ]
        })
        .filter(|s| {
            let on_sheet =
                s.x1 >= 0.0 && s.y1 >= 0.0 && s.x2 <= paper.width_mm && s.y2 <= paper.height_mm;
            let touches = |p: &Placement| {
                s.x1 <= p.x_mm + p.width_mm
                    && s.x2 >= p.x_mm
                    && s.y1 <= p.y_mm + p.height_mm
                    && s.y2 >= p.y_mm
            };
            on_sheet && !page.iter().any(touches)
        })
        .collect()
}

/// `heading: name (x2), other` in WinAnsi, shortening names to fit `width_pt`.
fn index_line(heading: &str, page: &[Placement], labels: &[String], width_pt: f32) -> Vec<u8> {
    let mut copies: Vec<(usize, usize)> = Vec::new();
    for placement in page {
        match copies.iter_mut().find(|(id, _)| *id == placement.id) {
            Some((_, n)) => *n += 1,
            None => copies.push((placement.id, 1)),
        }
    }
    let mut names: Vec<Vec<u8>> = copies.iter().map(|&(id, _)| encode(&labels[id])).collect();
    let heading = encode(heading);
    let join = |names: &[Vec<u8>]| {
        let entries: Vec<Vec<u8>> = names
            .iter()
            .zip(&copies)
            .map(|(name, &(_, n))| match n {
                1 => name.clone(),
                _ => [name.as_slice(), format!(" (x{n})").as_bytes()].concat(),
            })
            .collect();
        [&heading[..], b": ", &entries.join(&b", "[..])].concat()
    };

    let full = names.clone();
    let mut kept: Vec<usize> = full.iter().map(Vec::len).collect();
    let mut line = join(&names);
    while text_width(&line) > width_pt {
        // The widest name that can still get narrower, and its next length.
        let next = (0..names.len())
            .filter_map(|i| {
                let width = text_width(&names[i]);
                (1..kept[i])
                    .rev()
                    .map(|len| (len, [&full[i][..len], b"..."].concat()))
                    .find(|(_, short)| text_width(short) < width)
                    .map(|(len, short)| (width, i, len, short))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, i, len, short)) = next else {
            break;
        };
        kept[i] = len;
        names[i] = short;
        line = join(&names);
    }

    // Last resort, when not even minimal names fit.
    if text_width(&line) > width_pt {
        while !line.is_empty() && text_width(&line) + text_width(b"...") > width_pt {
            line.pop();
        }
        line.extend(b"...");
    }
    line
}

/// Composes accents first, so decomposed file names keep them.
fn encode(text: &str) -> Vec<u8> {
    text.nfc().map(win_ansi).collect()
}

/// Width in points of WinAnsi text set in the index font.
fn text_width(text: &[u8]) -> f32 {
    let advance = |byte: &u8| {
        let glyph = usize::from(*byte).checked_sub(32);
        let units = glyph.and_then(|i| HELVETICA.get(i));
        f32::from(*units.unwrap_or(&WIDEST_ADVANCE)) * INDEX_SIZE_PT / 1000.0
    };
    text.iter().map(advance).sum()
}

fn win_ansi(c: char) -> u8 {
    // The 0x80 to 0x9F block is where WinAnsi differs from Unicode.
    const HIGH: &str = "€\0‚ƒ„…†‡ˆ‰Š‹Œ\0Ž\0\0‘’“”•\u{2013}\u{2014}˜™š›œ\0žŸ";
    match c {
        ' '..='~' | '\u{A0}'..='\u{FF}' => c as u8,
        '\0' => b'?',
        _ => HIGH
            .chars()
            .position(|high| high == c)
            .map_or(b'?', |i| 0x80 + i as u8),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const JPEG: &[u8] = b"\xFF\xD8not really a jpeg\xFF\xD9";

    fn source(data: PixelData, icc: Option<&[u8]>) -> Source {
        Source {
            width_px: 2,
            height_px: 3,
            icc: icc.map(<[u8]>::to_vec),
            data,
        }
    }

    fn placement(id: usize, x_mm: f32, y_mm: f32, rotated: bool) -> Placement {
        let (width_mm, height_mm) = if rotated {
            (150.0, 100.0)
        } else {
            (100.0, 150.0)
        };
        Placement {
            id,
            x_mm,
            y_mm,
            width_mm,
            height_mm,
            rotated,
        }
    }

    fn sheet(pages: &[Vec<Placement>], source: Source, label: &str) -> Vec<u8> {
        write_sheets(pages, &[source], &[label.to_string()], &Paper::letter(5.0))
    }

    fn rgb_sheet(pages: &[Vec<Placement>], label: &str) -> Vec<u8> {
        sheet(pages, source(PixelData::Rgb(vec![0; 18]), None), label)
    }

    fn count(haystack: &[u8], needle: &[u8]) -> usize {
        haystack
            .windows(needle.len())
            .filter(|w| *w == needle)
            .count()
    }

    /// The operands of every `cm` operator.
    fn matrices(pdf: &[u8]) -> Vec<Vec<f32>> {
        String::from_utf8_lossy(pdf)
            .lines()
            .filter_map(|line| line.strip_suffix(" cm"))
            .map(|line| {
                line.split(' ')
                    .map(|n| n.parse().expect("number"))
                    .collect()
            })
            .collect()
    }

    fn assert_close(actual: &[f32], expected: &[f32]) {
        assert_eq!(actual.len(), expected.len(), "{actual:?}");
        assert!(
            actual
                .iter()
                .zip(expected)
                .all(|(a, e)| (a - e).abs() < 0.01),
            "{actual:?} != {expected:?}"
        );
    }

    #[test]
    fn one_page_per_layout_page_in_letter_size() {
        let page = vec![placement(0, 5.0, 5.0, false)];

        let pdf = rgb_sheet(&[page.clone(), page], "a");

        assert_eq!(count(&pdf, b"/MediaBox [0 0 612 792]"), 2);
    }

    #[test]
    fn photo_is_placed_at_physical_size() {
        let pdf = rgb_sheet(&[vec![placement(0, 5.0, 5.0, false)]], "a");

        // 100 x 150 mm, its top edge 5 mm below the top of the sheet.
        assert_close(
            &matrices(&pdf)[0],
            &[283.46, 0.0, 0.0, 425.2, 14.17, 352.63],
        );
    }

    #[test]
    fn rotated_photo_covers_its_placement_turned_clockwise() {
        let pdf = rgb_sheet(&[vec![placement(0, 5.0, 5.0, true)]], "a");
        let m = matrices(&pdf)[0].clone();
        let map = |u: f32, v: f32| [m[0] * u + m[2] * v + m[4], m[1] * u + m[3] * v + m[5]];
        let (left, right) = (14.17, 439.37);
        let (bottom, top) = (494.36, 777.83);

        // The unit square's (0, 1) is the photo's top left corner.
        assert_close(&map(0.0, 1.0), &[right, top]);
        assert_close(&map(1.0, 1.0), &[right, bottom]);
        assert_close(&map(0.0, 0.0), &[left, top]);
        assert_close(&map(1.0, 0.0), &[left, bottom]);
    }

    #[test]
    fn jpeg_is_embedded_untouched() {
        let jpeg = source(PixelData::Jpeg(JPEG.to_vec()), None);

        let pdf = sheet(&[vec![placement(0, 5.0, 5.0, false)]], jpeg, "a");

        assert_eq!(count(&pdf, JPEG), 1);
        assert_eq!(count(&pdf, b"/DCTDecode"), 1);
        assert_eq!(count(&pdf, b"/DeviceRGB"), 1);
    }

    #[test]
    fn rgb_pixels_are_flate_compressed() {
        let pdf = rgb_sheet(&[vec![placement(0, 5.0, 5.0, false)]], "a");
        let packed = compress_to_vec_zlib(&[0; 18], 6);

        assert_eq!(count(&pdf, b"/FlateDecode"), 1);
        assert_eq!(count(&pdf, &packed), 1);
    }

    #[test]
    fn copies_share_one_image_and_profile() {
        let jpeg = source(PixelData::Jpeg(JPEG.to_vec()), Some(b"a profile"));
        let page = vec![
            placement(0, 5.0, 5.0, false),
            placement(0, 108.0, 5.0, false),
        ];

        let pdf = sheet(&[page.clone(), page], jpeg, "a");

        assert_eq!(count(&pdf, JPEG), 1);
        assert_eq!(count(&pdf, b"a profile"), 1);
        assert_eq!(count(&pdf, b"/Subtype /Image"), 1);
        assert_eq!(matrices(&pdf).len(), 4);
    }

    #[test]
    fn icc_profile_is_kept() {
        let tagged = source(PixelData::Rgb(vec![0; 18]), Some(b"a profile"));

        let pdf = sheet(&[vec![placement(0, 5.0, 5.0, false)]], tagged, "a");

        assert_eq!(count(&pdf, b"/ICCBased"), 1);
        assert_eq!(count(&pdf, b"a profile"), 1);
        assert_eq!(count(&pdf, b"/DeviceRGB"), 0);
    }

    #[test]
    fn index_keeps_accents() {
        let pdf = rgb_sheet(&[vec![placement(0, 5.0, 5.0, false)]], "Mamá");

        // "Hoja 1 de 1: Mam\xE1" in WinAnsi, written as a hex string.
        assert_eq!(count(&pdf, b"<486F6A61203120646520313A204D616DE1>"), 1);
    }

    #[test]
    fn index_groups_copies() {
        let labels = ["nombre".to_string(), "otro".to_string()];
        let page = [
            placement(0, 0.0, 0.0, false),
            placement(1, 0.0, 0.0, false),
            placement(0, 0.0, 0.0, false),
        ];

        let line = index_line("Hoja 1 de 4", &page, &labels, 500.0);

        assert_eq!(line, b"Hoja 1 de 4: nombre (x2), otro");
    }

    #[test]
    fn index_replaces_characters_outside_win_ansi() {
        let labels = ["a\u{1F600}\n€’".to_string()];

        let line = index_line("H", &[placement(0, 0.0, 0.0, false)], &labels, 500.0);

        assert_eq!(line, b"H: a??\x80\x92");
    }

    #[test]
    fn long_index_is_truncated_to_the_width() {
        let labels = ["W".repeat(500)];
        let page = [placement(0, 0.0, 0.0, false)];

        let line = index_line("H", &page, &labels, 100.0);

        // At 6 pt: "H" 4.33, ":" 1.67, " " 1.67, each "W" 5.66, "..." 5.0.
        assert_eq!(line, [&b"H: "[..], &b"W".repeat(15), b"..."].concat());
    }

    #[test]
    fn viewers_are_told_not_to_scale_when_printing() {
        let pdf = rgb_sheet(&[vec![placement(0, 5.0, 5.0, false)]], "a");

        assert_eq!(count(&pdf, b"/PrintScaling /None"), 1);
    }

    #[test]
    fn index_composes_decomposed_accents() {
        let labels = ["Mama\u{301}".to_string(), "Ton\u{303}o".to_string()];
        let page = [placement(0, 0.0, 0.0, false), placement(1, 0.0, 0.0, false)];

        let line = index_line("H", &page, &labels, 500.0);

        assert_eq!(line, b"H: Mam\xE1, To\xF1o");
    }

    #[test]
    fn long_index_keeps_every_entry_and_count() {
        let mut labels: Vec<String> = (0..8).map(|i| format!("{i}-{}", "M".repeat(60))).collect();
        labels.push("Ana".to_string());
        let mut page: Vec<_> = (0..9).map(|id| placement(id, 0.0, 0.0, false)).collect();
        page.extend([placement(7, 0.0, 0.0, false), placement(7, 0.0, 0.0, false)]);

        let line = index_line("H", &page, &labels, 400.0);

        assert!(text_width(&line) <= 400.0);
        let text = String::from_utf8(line).expect("ascii");
        let entries: Vec<_> = text.trim_start_matches("H: ").split(", ").collect();
        assert_eq!(entries.len(), 9, "{text}");
        for (i, entry) in entries[..8].iter().enumerate() {
            assert!(entry.starts_with(&format!("{i}-M")), "{text}");
            assert!(entry.contains("..."), "{text}");
        }
        assert!(entries[7].ends_with("... (x3)"), "{text}");
        // Short names are not touched while longer ones can still give way.
        assert_eq!(entries[8], "Ana");
    }

    #[test]
    fn index_too_narrow_for_every_entry_is_still_cut_to_the_width() {
        let labels = ["Ana".to_string(), "Beto".to_string()];
        let page = [placement(0, 0.0, 0.0, false), placement(1, 0.0, 0.0, false)];

        let line = index_line("Hoja 1 de 1", &page, &labels, 30.0);

        assert!(text_width(&line) <= 30.0);
        assert!(line.ends_with(b"..."));
    }

    #[test]
    fn lone_photo_gets_two_marks_per_corner() {
        let marks = cut_marks(&[placement(0, 50.0, 50.0, false)], &Paper::letter(5.0));

        assert_eq!(marks.len(), 8);
        // Top left corner: 3 mm long, 1 mm away, in line with the edges.
        assert!(marks.contains(&Segment {
            x1: 46.0,
            y1: 50.0,
            x2: 49.0,
            y2: 50.0
        }));
        assert!(marks.contains(&Segment {
            x1: 50.0,
            y1: 46.0,
            x2: 50.0,
            y2: 49.0
        }));
    }

    #[test]
    fn cut_marks_never_cross_a_photo() {
        // Side by side with the 3 mm gap, so inner horizontal marks would hit.
        let page = [
            placement(0, 5.0, 5.0, false),
            placement(1, 108.0, 5.0, false),
        ];

        let marks = cut_marks(&page, &Paper::letter(5.0));

        assert_eq!(marks.len(), 12);
        for s in &marks {
            for p in &page {
                let apart = s.x2 < p.x_mm
                    || s.x1 > p.x_mm + p.width_mm
                    || s.y2 < p.y_mm
                    || s.y1 > p.y_mm + p.height_mm;
                assert!(apart, "{s:?} touches {p:?}");
            }
        }
    }

    #[test]
    fn cut_marks_stay_on_the_page() {
        let marks = cut_marks(&[placement(0, 2.0, 2.0, false)], &Paper::letter(2.0));

        // The ones going left and up from the sheet's edge are dropped.
        assert_eq!(marks.len(), 4);
        assert!(marks.iter().all(|s| s.x1 >= 0.0 && s.y1 >= 0.0));
    }
}
