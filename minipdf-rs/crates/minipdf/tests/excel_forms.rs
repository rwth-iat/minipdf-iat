//! End-to-end checks on small workbooks. No font is registered here, so text is
//! written with the built-in Helvetica faces (F1 regular, F2 bold) and is
//! readable in the uncompressed content stream.

use std::io::{Cursor, Write};

use minipdf::{convert_bytes_to_pdf, convert_bytes_to_pdf_with_options, ConversionOptions};
use zip::write::SimpleFileOptions;

struct Book {
    /// Children of `styleSheet` before `cellXfs`; empty parts get a default.
    num_fmts: &'static str,
    fonts: &'static str,
    fills: &'static str,
    borders: &'static str,
    xfs: &'static str,
    colors: &'static str,
    /// Everything inside `worksheet`.
    sheet: String,
}

impl Default for Book {
    fn default() -> Self {
        Self {
            num_fmts: "",
            fonts: r#"<font><sz val="10"/><name val="Arial"/></font>"#,
            fills: "<fill/>",
            borders: "<border/>",
            xfs: r#"<xf numFmtId="0" fontId="0" fillId="0" borderId="0"/>"#,
            colors: "",
            sheet: String::new(),
        }
    }
}

impl Book {
    fn bytes(&self) -> Vec<u8> {
        let styles = format!(
            "<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><numFmts>{}</numFmts><fonts>{}</fonts><fills>{}</fills><borders>{}</borders><cellXfs>{}</cellXfs>{}</styleSheet>",
            self.num_fmts, self.fonts, self.fills, self.borders, self.xfs, self.colors
        );
        let sheet = format!(
            "<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">{}</worksheet>",
            self.sheet
        );
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, text) in [
            (
                "[Content_Types].xml",
                "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"/>",
            ),
            (
                "xl/workbook.xml",
                r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="S" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
            ),
            (
                "xl/_rels/workbook.xml.rels",
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
            ),
            ("xl/styles.xml", styles.as_str()),
            ("xl/worksheets/sheet1.xml", sheet.as_str()),
        ] {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    fn page(&self) -> String {
        String::from_utf8_lossy(&convert_bytes_to_pdf(&self.bytes()).unwrap()).into_owned()
    }
}

/// `(x, y)` of the shown text, whether positioned with `Td` or `Tm`.
fn position(page: &str, text: &str) -> (f32, f32) {
    let line = page
        .lines()
        .find(|line| line.contains(&format!("({text}) Tj")))
        .unwrap_or_else(|| panic!("{text:?} is not drawn as one piece"));
    let words = line.split(' ').collect::<Vec<_>>();
    let operator = words
        .iter()
        .position(|w| matches!(*w, "Td" | "Tm"))
        .unwrap();
    (
        words[operator - 2].parse().unwrap(),
        words[operator - 1].parse().unwrap(),
    )
}

/// `[x, y, width, height]` of every rectangle filled with the colour.
fn rects(page: &str, color: &str) -> Vec<[f32; 4]> {
    page.lines()
        .filter(|line| line.starts_with(&format!("{color} rg ")) && line.ends_with(" re f"))
        .map(|line| {
            let n = line.split(' ').skip(4).take(4);
            let n = n.map(|v| v.parse().unwrap()).collect::<Vec<f32>>();
            [n[0], n[1], n[2], n[3]]
        })
        .collect()
}

const MARGINS: &str =
    r#"<pageMargins left="0.5" right="0.5" top="1" bottom="1" header="0" footer="0"/>"#;

#[test]
fn draws_text_rotated_by_90_degrees_as_rotated_text() {
    let page = Book {
        xfs: r#"<xf/><xf fontId="0"><alignment horizontal="center" vertical="center" textRotation="90"/></xf><xf fontId="0"><alignment horizontal="center" vertical="center" textRotation="180"/></xf>"#,
        sheet: format!(r#"<cols><col min="1" max="2" width="8"/></cols><sheetData><row r="1" ht="60"><c r="A1" s="1"><v>4.5</v></c><c r="B1" s="2"><v>7.25</v></c></row></sheetData>{MARGINS}"#),
        ..Book::default()
    }
    .page();
    assert!(page.contains("0.0000 1.0000 -1.0000 0.0000 "), "upwards");
    assert!(page.contains("0.0000 -1.0000 1.0000 0.0000 "), "downwards");
    let (x, y) = position(&page, "4.5");
    let top = 841.89 - 72.0;
    // Baseline right of the column centre, text start below the row centre by half its width.
    assert!((36.0 + 21.0..36.0 + 27.0).contains(&x), "x {x}");
    assert!((y - (top - 30.0 - 13.9 / 2.0)).abs() < 0.2, "y {y}");
}

#[test]
fn reads_indexed_colors_from_the_workbook_palette_and_the_default_palette() {
    let sheet =
        r#"<sheetData><row r="1"><c r="A1" s="1"><v>1</v></c></row></sheetData>"#.to_owned();
    let mut book = Book {
        fills: r#"<fill/><fill><patternFill patternType="solid"><fgColor indexed="10"/></patternFill></fill>"#,
        xfs: r#"<xf/><xf fillId="1"/>"#,
        colors: r#"<colors><indexedColors><rgbColor rgb="0"/><rgbColor rgb="0"/><rgbColor rgb="0"/><rgbColor rgb="0"/><rgbColor rgb="0"/><rgbColor rgb="0"/><rgbColor rgb="0"/><rgbColor rgb="0"/><rgbColor rgb="0"/><rgbColor rgb="0"/><rgbColor rgb="00336699"/></indexedColors></colors>"#,
        sheet,
        ..Book::default()
    };
    assert_eq!(rects(&book.page(), "0.200 0.400 0.600").len(), 1);
    book.colors = "";
    assert_eq!(rects(&book.page(), "1.000 0.000 0.000").len(), 1);
    book.fills = r#"<fill/><fill><patternFill patternType="solid"><fgColor indexed="43"/></patternFill></fill>"#;
    assert_eq!(rects(&book.page(), "1.000 1.000 0.600").len(), 1);
}

/// 40 columns of 60 pt shrink to about 30 percent on a portrait page.
fn shrunk_form() -> Book {
    Book {
        fonts: r#"<font><sz val="10"/><name val="Arial"/></font><font><sz val="36"/><name val="Arial"/></font>"#,
        fills: r#"<fill/><fill><patternFill patternType="solid"><fgColor rgb="FF00FF00"/></patternFill></fill>"#,
        borders: r#"<border/><border diagonalDown="1"><left style="medium"/><right style="medium"/><top style="medium"/><bottom style="medium"/><diagonal style="thin"><color rgb="FFFF0000"/></diagonal></border>"#,
        xfs: r#"<xf/><xf fontId="1" fillId="1" borderId="1"><alignment horizontal="center" vertical="center" wrapText="1"/></xf>"#,
        sheet: format!(
            r#"<sheetPr><pageSetUpPr fitToPage="1"/></sheetPr><sheetFormatPr baseColWidth="10" defaultRowHeight="12.75"/><sheetData><row r="1" ht="60"><c r="A1" s="1"><v>10</v></c><c r="B1" s="1"><v>31</v></c><c r="AN1" s="1"/></row></sheetData>{MARGINS}"#
        ),
        ..Book::default()
    }
}

#[test]
fn scales_cell_padding_with_the_page_so_that_two_digits_stay_on_one_line() {
    let page = shrunk_form().page();
    position(&page, "10");
    position(&page, "31");
}

#[test]
fn reads_the_default_column_width_and_scales_to_a_whole_percentage() {
    let page = shrunk_form().page();
    let mut left = rects(&page, "0.000 1.000 0.000");
    left.sort_by(|a, b| a[0].total_cmp(&b[0]));
    // baseColWidth 10 is 80 px = 60 pt; 523.28 / 2400 = 21.8 percent, Excel prints 21.
    assert!(
        (left[1][0] - left[0][0] - 60.0 * 0.21 * 1.0048).abs() < 0.02,
        "{left:?}"
    );
}

#[test]
fn draws_all_fills_below_all_borders_and_scales_border_widths() {
    let page = shrunk_form().page();
    let last_fill = page.rfind("0.000 1.000 0.000 rg").unwrap();
    let first_border = page.find("0.000 0.000 0.000 rg").unwrap();
    assert!(last_fill < first_border);
    let thickness = rects(&page, "0.000 0.000 0.000")
        .into_iter()
        .map(|r| r[2].min(r[3]))
        .collect::<Vec<_>>();
    assert_eq!(thickness.len(), 12);
    // medium = 2 px = 1.5 pt at 100 percent
    assert!(
        thickness.iter().all(|w| (w - 1.5 * 0.21).abs() < 0.011),
        "{thickness:?}"
    );
}

#[test]
fn draws_diagonal_borders_from_corner_to_corner() {
    let page = shrunk_form().page();
    let line = page
        .lines()
        .find(|line| line.contains("1.000 0.000 0.000 RG"))
        .expect("diagonal is drawn");
    let n = line
        .split(' ')
        .filter_map(|v| v.parse::<f32>().ok())
        .collect::<Vec<_>>();
    let [x1, y1, x2, y2] = n[n.len() - 4..] else {
        unreachable!()
    };
    assert!(x2 > x1 && y1 > y2, "{line}");
}

fn formatted(code: &'static str, value: &str, options: &ConversionOptions) -> String {
    let book = Book {
        num_fmts: code,
        xfs: r#"<xf/><xf numFmtId="170"/>"#,
        sheet: format!(
            r#"<sheetData><row r="1"><c r="A1" s="1"><v>{value}</v></c></row></sheetData>"#
        ),
        ..Book::default()
    };
    let pdf = convert_bytes_to_pdf_with_options(&book.bytes(), options).unwrap();
    let page = String::from_utf8_lossy(&pdf);
    let start = page.find(" Td (").unwrap() + 5;
    page[start..start + page[start..].find(") Tj").unwrap()].to_owned()
}

#[test]
fn applies_number_date_and_duration_formats() {
    let options = ConversionOptions::default();
    for (code, value, expected) in [
        (
            r#"<numFmt numFmtId="170" formatCode="0.00"/>"#,
            "4.5",
            "4.50",
        ),
        (
            r#"<numFmt numFmtId="170" formatCode="0.00"/>"#,
            "2.675",
            "2.68",
        ),
        (
            r##"<numFmt numFmtId="170" formatCode="#,##0.00\ "/>"##,
            "1037.3",
            "1,037.30 ",
        ),
        (
            r##"<numFmt numFmtId="170" formatCode="#,##0.##"/>"##,
            "1037.3",
            "1,037.3",
        ),
        (
            r##"<numFmt numFmtId="170" formatCode="#,##0.00\ [$EUR-1]"/>"##,
            "37.3",
            "37.30 EUR",
        ),
        (
            r#"<numFmt numFmtId="170" formatCode="0.0%"/>"#,
            "0.125",
            "12.5%",
        ),
        (
            r#"<numFmt numFmtId="170" formatCode="0.0;[Red]\-0.0;&quot;none&quot;"/>"#,
            "-1.25",
            "-1.3",
        ),
        (
            r#"<numFmt numFmtId="170" formatCode="0.0;[Red]\-0.0;&quot;none&quot;"/>"#,
            "0",
            "none",
        ),
        (
            r#"<numFmt numFmtId="170" formatCode="[h]:mm"/>"#,
            "1.659722222222222",
            "39:50",
        ),
        (
            r#"<numFmt numFmtId="170" formatCode="[hh]:mm"/>"#,
            "0.3333333333333333",
            "08:00",
        ),
        (
            r#"<numFmt numFmtId="170" formatCode="h:mm;@"/>"#,
            "0.3125",
            "7:30",
        ),
        (
            r#"<numFmt numFmtId="170" formatCode="[h]:mm:ss"/>"#,
            "0",
            "0:00:00",
        ),
        (
            r#"<numFmt numFmtId="170" formatCode="dd/mm/yyyy\ hh:mm"/>"#,
            "46084.5",
            "03/03/2026 12:00",
        ),
        (
            r#"<numFmt numFmtId="170" formatCode="ddd"/>"#,
            "46084",
            "Tue",
        ),
        (
            r##"<numFmt numFmtId="170" formatCode="# ?/?"/>"##,
            "0.5",
            "0.5",
        ),
    ] {
        assert_eq!(formatted(code, value, &options), expected, "{code}");
    }
}

#[test]
fn applies_the_decimal_separator_to_numbers_only() {
    let options = ConversionOptions {
        decimal_separator: Some(','),
        ..ConversionOptions::default()
    };
    for (code, value, expected) in [
        (
            r#"<numFmt numFmtId="170" formatCode="0.00"/>"#,
            "4.5",
            "4,50",
        ),
        (
            r##"<numFmt numFmtId="170" formatCode="#,##0.00"/>"##,
            "1037.3",
            "1.037,30",
        ),
        (
            r#"<numFmt numFmtId="170" formatCode="General"/>"#,
            "39.83",
            "39,83",
        ),
        (
            r#"<numFmt numFmtId="170" formatCode="dd.mm.yyyy"/>"#,
            "46084",
            "03.03.2026",
        ),
    ] {
        assert_eq!(formatted(code, value, &options), expected, "{code}");
    }
    let bad = ConversionOptions {
        decimal_separator: Some('x'),
        ..ConversionOptions::default()
    };
    assert!(convert_bytes_to_pdf_with_options(&Book::default().bytes(), &bad).is_err());
}

#[test]
fn keeps_the_start_of_top_aligned_text_that_is_taller_than_its_cell() {
    let page = Book {
        xfs: r#"<xf/><xf fontId="0"><alignment vertical="top" wrapText="1"/></xf><xf fontId="0"><alignment vertical="center" wrapText="1"/></xf>"#,
        sheet: format!(r#"<cols><col min="1" max="2" width="8"/></cols><sheetData><row r="1" ht="15"><c r="A1" s="1" t="inlineStr"><is><t>one&#10;two</t></is></c><c r="B1" s="2" t="inlineStr"><is><t>abc&#10;def</t></is></c></row></sheetData>{MARGINS}"#),
        ..Book::default()
    }
    .page();
    let top = 841.89 - 72.0;
    let (_, first) = position(&page, "one");
    assert!((first - (top - 9.5)).abs() < 0.1, "top: {first}");
    let (_, upper) = position(&page, "abc");
    let (_, lower) = position(&page, "def");
    // The block is centred, so it is cut equally at the top and at the bottom.
    assert!(((upper + 9.5 + lower - 2.5) / 2.0 - (top - 7.5)).abs() < 0.1);
}

#[test]
fn keeps_descenders_of_bottom_aligned_text_inside_the_cell() {
    let page = Book {
        sheet: format!(r#"<sheetData><row r="1" ht="15"><c r="A1" t="inlineStr"><is><t>gyp</t></is></c></row></sheetData>{MARGINS}"#),
        ..Book::default()
    }
    .page();
    let bottom = 841.89 - 72.0 - 15.0;
    assert!(position(&page, "gyp").1 - bottom >= 2.5);
}

#[test]
fn clips_text_to_a_merged_cell() {
    let page = Book {
        sheet: format!(r#"<cols><col min="1" max="3" width="4"/></cols><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>much too long for two columns</t></is></c><c r="B1"/><c r="C1"/></row></sheetData><mergeCells><mergeCell ref="A1:B1"/></mergeCells>{MARGINS}"#),
        ..Book::default()
    }
    .page();
    let clip = page
        .lines()
        .find(|line| line.ends_with("re W n"))
        .expect("clipped");
    assert!(clip.starts_with("q 36.00 "), "{clip}");
}

#[test]
fn underlines_text() {
    let page = Book {
        fonts: r#"<font><u/><sz val="10"/><name val="Arial"/></font>"#,
        sheet: format!(r#"<sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>sum</t></is></c></row></sheetData>{MARGINS}"#),
        ..Book::default()
    }
    .page();
    assert_eq!(
        page.lines().filter(|line| line.ends_with(" l S")).count(),
        1
    );
}

#[test]
fn draws_rich_text_runs_with_their_own_fonts() {
    let page = Book {
        xfs: r#"<xf fontId="0"/><xf fontId="0"><alignment wrapText="1"/></xf>"#,
        sheet: format!(r#"<cols><col min="1" max="1" width="14"/></cols><sheetData><row r="1" ht="40"><c r="A1" s="1" t="inlineStr"><is><r><t xml:space="preserve">Label </t></r><r><rPr><b/><sz val="5"/><rFont val="Arial"/></rPr><t>small note that wraps</t></r></is></c></row></sheetData>{MARGINS}"#),
        ..Book::default()
    }
    .page();
    let (label_x, label_y) = position(&page, "Label ");
    let first = page
        .lines()
        .find(|line| line.starts_with("BT /F2 5.00 Tf") && line.contains("(small"))
        .expect("bold small run on the first line");
    assert!(first.contains(&format!(" {label_y:.2} Td")), "{first}");
    // Advance of "Label " in Helvetica 10.
    let x: f32 = first.split(' ').nth(8).unwrap().parse().unwrap();
    assert!((x - label_x - 27.24).abs() < 0.05, "{x} {label_x}");
    assert_eq!(page.matches("BT /F2 5.00 Tf").count(), 2, "wraps once");
}

#[test]
fn hides_the_border_that_overflowing_text_crosses() {
    let sheet = |text: &str| {
        Book {
            borders: r#"<border/><border><left style="thin"/><right style="thin"/></border>"#,
            xfs: r#"<xf fontId="0"/><xf fontId="0" borderId="1"/>"#,
            sheet: format!(r#"<cols><col min="1" max="3" width="8"/></cols><sheetData><row r="1"><c r="A1" s="1" t="inlineStr"><is><t>{text}</t></is></c><c r="B1" s="1"/><c r="C1" s="1"/></row></sheetData>{MARGINS}"#),
            ..Book::default()
        }
        .page()
    };
    // Three cells with two edges each; A|B is drawn by both neighbours.
    assert_eq!(rects(&sheet("a"), "0.000 0.000 0.000").len(), 6);
    assert_eq!(
        rects(&sheet("runs into B only"), "0.000 0.000 0.000").len(),
        4
    );
}
