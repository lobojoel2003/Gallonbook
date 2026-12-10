//! PDF worksheet that mirrors the lines of Form 5120.17 Part I, so numbers
//! can be transcribed line for line onto the official form or Pay.gov.
//! Uses the PDF base-14 Helvetica fonts, so nothing is embedded.

use crate::build_info;
use crate::class::TaxClass;
use crate::report::Report;
use crate::units::Precision;
use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str, TextStr};

const PAGE_W: f32 = 612.0;
const PAGE_H: f32 = 792.0;
const MARGIN: f32 = 32.0;

const COL_LINE: f32 = 20.0;
const COL_DESC: f32 = 182.0;
const COL_NUM: f32 = 57.6;

#[derive(Clone, Copy, PartialEq)]
enum Font {
    Regular,
    Bold,
    Italic,
}

impl Font {
    fn name(self) -> Name<'static> {
        match self {
            Font::Regular => Name(b"F1"),
            Font::Bold => Name(b"F2"),
            Font::Italic => Name(b"F3"),
        }
    }
}

#[derive(Clone, Copy)]
enum Align {
    Left,
    Right,
    Center,
}

/// Helvetica advance widths (1/1000 em) for WinAnsi bytes 32..=126.
const HELVETICA: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
    611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
    222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

/// Helvetica-Bold advance widths for WinAnsi bytes 32..=126.
const HELVETICA_BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
    556, 556, 556, 556, 556, 556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667,
    611, 778, 722, 278, 556, 722, 611, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
    667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611, 556, 333, 611, 611, 278, 278, 556,
    278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389, 280, 389, 584,
];

/// Encode text as WinAnsi (cp1252) bytes, replacing what it cannot show.
fn winansi(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            ' '..='~' => out.push(ch as u8),
            '–' => out.push(0x96),
            '—' => out.push(0x97),
            '’' | '‘' => out.push(0x92),
            '“' => out.push(0x93),
            '”' => out.push(0x94),
            '•' => out.push(0x95),
            '·' => out.push(0xB7),
            '×' => out.push(0xD7),
            '§' => out.push(0xA7),
            '©' => out.push(0xA9),
            '°' => out.push(0xB0),
            'é' => out.push(0xE9),
            'è' => out.push(0xE8),
            'ñ' => out.push(0xF1),
            'ü' => out.push(0xFC),
            '≤' => out.extend_from_slice(b"<="),
            '→' => out.extend_from_slice(b"->"),
            '−' => out.push(b'-'),
            '✓' => out.extend_from_slice(b"OK"),
            _ => out.push(b'?'),
        }
    }
    out
}

fn char_width(font: Font, b: u8) -> u16 {
    let table = match font {
        Font::Bold => &HELVETICA_BOLD,
        _ => &HELVETICA,
    };
    match b {
        32..=126 => table[(b - 32) as usize],
        0x96 => 556,
        0x97 => 1000,
        0x92..=0x94 => 333,
        0x95 => 350,
        0xB7 => 278,
        0xD7 => 584,
        _ => 556,
    }
}

fn text_width(font: Font, size: f32, s: &str) -> f32 {
    winansi(s)
        .iter()
        .map(|b| char_width(font, *b) as f32)
        .sum::<f32>()
        * size
        / 1000.0
}

/// Greedy word wrap to `width` points.
fn wrap(font: Font, size: f32, s: &str, width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        let candidate = if cur.is_empty() {
            word.to_string()
        } else {
            format!("{cur} {word}")
        };
        if text_width(font, size, &candidate) <= width || cur.is_empty() {
            cur = candidate;
        } else {
            lines.push(std::mem::take(&mut cur));
            cur = word.to_string();
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// Truncate with an ellipsis to fit `width`.
fn fit(font: Font, size: f32, s: &str, width: f32) -> String {
    if text_width(font, size, s) <= width {
        return s.to_string();
    }
    let mut out = String::new();
    for ch in s.chars() {
        let next = format!("{out}{ch}...");
        if text_width(font, size, &next) > width {
            break;
        }
        out.push(ch);
    }
    format!("{}...", out.trim_end())
}

struct Page {
    c: Content,
}

impl Page {
    fn new() -> Self {
        Page { c: Content::new() }
    }

    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, x: f32, y: f32, size: f32, font: Font, s: &str, align: Align, gray: f32) {
        if s.is_empty() {
            return;
        }
        let w = text_width(font, size, s);
        let x = match align {
            Align::Left => x,
            Align::Right => x - w,
            Align::Center => x - w / 2.0,
        };
        let bytes = winansi(s);
        self.c.set_fill_gray(gray);
        self.c.begin_text();
        self.c.set_font(font.name(), size);
        self.c.next_line(x, y);
        self.c.show(Str(&bytes));
        self.c.end_text();
    }

    fn rule(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32, gray: f32) {
        self.c.set_stroke_gray(gray);
        self.c.set_line_width(width);
        self.c.move_to(x1, y1);
        self.c.line_to(x2, y2);
        self.c.stroke();
    }

    #[allow(clippy::too_many_arguments)]
    fn fill(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, g: f32, b: f32) {
        self.c.set_fill_rgb(r, g, b);
        self.c.rect(x, y, w, h);
        self.c.fill_nonzero();
    }

    fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, width: f32, gray: f32) {
        self.c.set_stroke_gray(gray);
        self.c.set_line_width(width);
        self.c.rect(x, y, w, h);
        self.c.stroke();
    }
}

const WINE: (f32, f32, f32) = (0.42, 0.11, 0.20);

fn checkbox(p: &mut Page, x: f32, y: f32, checked: bool, label: &str) {
    p.frame(x, y - 1.0, 7.0, 7.0, 0.6, 0.2);
    if checked {
        p.text(x + 1.2, y, 7.0, Font::Bold, "X", Align::Left, 0.0);
    }
    p.text(x + 10.0, y, 7.5, Font::Regular, label, Align::Left, 0.1);
}

#[allow(clippy::too_many_arguments)]
fn field(p: &mut Page, x: f32, y: f32, w: f32, h: f32, n: &str, label: &str, value: &[String]) {
    p.frame(x, y - h, w, h, 0.5, 0.55);
    p.text(x + 3.0, y - 8.0, 6.0, Font::Bold, n, Align::Left, 0.35);
    p.text(
        x + 3.0 + text_width(Font::Bold, 6.0, n) + 3.0,
        y - 8.0,
        6.0,
        Font::Regular,
        label,
        Align::Left,
        0.35,
    );
    let mut yy = y - 19.0;
    for v in value {
        p.text(
            x + 5.0,
            yy,
            9.0,
            Font::Regular,
            &fit(Font::Regular, 9.0, v, w - 10.0),
            Align::Left,
            0.0,
        );
        yy -= 10.5;
    }
}

fn header(p: &mut Page, r: &Report, y: &mut f32) {
    // Title band.
    p.fill(
        MARGIN,
        *y - 34.0,
        PAGE_W - 2.0 * MARGIN,
        34.0,
        WINE.0,
        WINE.1,
        WINE.2,
    );
    p.text(
        MARGIN + 10.0,
        *y - 15.0,
        13.0,
        Font::Bold,
        "Worksheet for TTB F 5120.17",
        Align::Left,
        1.0,
    );
    p.text(
        MARGIN + 10.0,
        *y - 27.0,
        8.0,
        Font::Regular,
        "Report of Wine Premises Operations — Part I, line for line",
        Align::Left,
        1.0,
    );
    p.text(
        PAGE_W - MARGIN - 10.0,
        *y - 15.0,
        9.0,
        Font::Bold,
        &r.period.label,
        Align::Right,
        1.0,
    );
    p.text(
        PAGE_W - MARGIN - 10.0,
        *y - 27.0,
        7.5,
        Font::Regular,
        &format!(
            "{} to {} · due {}",
            r.period.start, r.period.end, r.period.due
        ),
        Align::Right,
        1.0,
    );
    *y -= 44.0;
    p.text(
        MARGIN,
        *y,
        6.8,
        Font::Italic,
        "Prepared by Gallonbook from cellar entries. This is not an official TTB form: transcribe these values to TTB F 5120.17 or file through Pay.gov, then sign the official report.",
        Align::Left,
        0.3,
    );
    *y -= 8.0;

    let w = &r.winery;
    let full_w = PAGE_W - 2.0 * MARGIN;
    let half = full_w / 2.0;
    let h = 32.0;
    let addr = [
        w.address.street.clone(),
        format!(
            "{}{}{} {}",
            w.address.city,
            if w.address.city.is_empty() { "" } else { ", " },
            w.address.state,
            w.address.zip
        )
        .trim()
        .to_string(),
    ];
    field(
        p,
        MARGIN,
        *y,
        half * 0.55,
        h,
        "1",
        "REGISTRY NUMBER",
        std::slice::from_ref(&w.registry_number),
    );
    field(
        p,
        MARGIN + half * 0.55,
        *y,
        half * 0.45,
        h,
        "2",
        "EMPLOYER ID (EIN)",
        std::slice::from_ref(&w.ein),
    );
    let proprietor = if w.proprietor.is_empty() {
        w.name.clone()
    } else {
        w.proprietor.clone()
    };
    field(
        p,
        MARGIN + half,
        *y,
        half,
        h,
        "3",
        "PROPRIETOR",
        &[proprietor],
    );
    *y -= h;
    field(
        p,
        MARGIN,
        *y,
        half,
        42.0,
        "4",
        "OPERATED BY / ADDRESS",
        &[
            w.name.clone(),
            [addr[0].clone(), addr[1].clone()]
                .iter()
                .filter(|s| !s.is_empty())
                .cloned()
                .collect::<Vec<_>>()
                .join(", "),
        ],
    );
    p.frame(MARGIN + half, *y - 42.0, half, 42.0, 0.5, 0.55);
    p.text(
        MARGIN + half + 3.0,
        *y - 8.0,
        6.0,
        Font::Bold,
        "5",
        Align::Left,
        0.35,
    );
    p.text(
        MARGIN + half + 9.0,
        *y - 8.0,
        6.0,
        Font::Regular,
        "REPORTING PERIOD",
        Align::Left,
        0.35,
    );
    let f = r.period.frequency;
    use crate::model::Frequency;
    checkbox(
        p,
        MARGIN + half + 8.0,
        *y - 21.0,
        f == Frequency::Monthly,
        "Monthly",
    );
    checkbox(
        p,
        MARGIN + half + 68.0,
        *y - 21.0,
        f == Frequency::Quarterly,
        "Quarterly",
    );
    checkbox(
        p,
        MARGIN + half + 132.0,
        *y - 21.0,
        f == Frequency::Annual,
        "Annual",
    );
    p.text(
        MARGIN + half + 8.0,
        *y - 35.0,
        8.0,
        Font::Regular,
        &format!(
            "From {} to {}",
            r.period.start.format("%B %-d, %Y"),
            r.period.end.format("%B %-d, %Y")
        ),
        Align::Left,
        0.0,
    );
    *y -= 52.0;
}

fn units(r: &Report, v: i64) -> String {
    if v == 0 {
        String::new()
    } else {
        r.precision.format_units(v)
    }
}

fn section_table(p: &mut Page, r: &Report, idx: usize, y: &mut f32) {
    let s = &r.sections[idx];
    let x0 = MARGIN;
    let table_w = COL_LINE + COL_DESC + 6.0 * COL_NUM;
    // Section heading.
    p.text(
        x0,
        *y,
        10.0,
        Font::Bold,
        &s.title.to_uppercase(),
        Align::Left,
        0.0,
    );
    p.text(
        x0 + table_w,
        *y,
        7.0,
        Font::Regular,
        &format!(
            "Wine gallons{}",
            if r.precision == Precision::Tenths {
                ", tenths"
            } else {
                ""
            }
        ),
        Align::Right,
        0.35,
    );
    *y -= 6.0;
    // Column header.
    let hh = 33.0;
    p.fill(x0, *y - hh, table_w, hh, 0.95, 0.93, 0.90);
    p.frame(x0, *y - hh, table_w, hh, 0.6, 0.3);
    p.text(
        x0 + COL_LINE / 2.0,
        *y - 18.0,
        6.5,
        Font::Bold,
        "LINE",
        Align::Center,
        0.2,
    );
    p.text(
        x0 + COL_LINE + 5.0,
        *y - 18.0,
        6.5,
        Font::Bold,
        "DESCRIPTION",
        Align::Left,
        0.2,
    );
    for (c, class) in TaxClass::FORM.iter().enumerate() {
        let cx = x0 + COL_LINE + COL_DESC + c as f32 * COL_NUM;
        p.rule(cx, *y, cx, *y - hh, 0.4, 0.5);
        p.text(
            cx + COL_NUM / 2.0,
            *y - 8.0,
            6.5,
            Font::Bold,
            &format!("({})", class.letter()),
            Align::Center,
            0.15,
        );
        let lines = wrap(
            Font::Regular,
            5.8,
            &class.label().to_uppercase(),
            COL_NUM - 4.0,
        );
        let mut ly = *y - 15.5;
        for l in lines.iter().take(3) {
            p.text(
                cx + COL_NUM / 2.0,
                ly,
                5.8,
                Font::Regular,
                l,
                Align::Center,
                0.25,
            );
            ly -= 6.4;
        }
    }
    p.rule(x0 + COL_LINE, *y, x0 + COL_LINE, *y - hh, 0.4, 0.5);
    *y -= hh;

    let rh = if idx == 0 { 12.2 } else { 12.6 };
    for (i, line) in s.lines.iter().enumerate() {
        let top = *y;
        let bold = matches!(
            line.kind.as_str(),
            "subtotal" | "total" | "closing" | "opening"
        );
        // Inset fills so they never cover the row rules.
        if line.kind == "subtotal" || line.kind == "total" {
            p.fill(x0, top - rh + 0.4, table_w, rh - 0.8, 0.97, 0.94, 0.88);
        } else if i % 2 == 1 {
            p.fill(x0, top - rh + 0.4, table_w, rh - 0.8, 0.985, 0.98, 0.975);
        }
        let baseline = top - rh + 3.6;
        p.text(
            x0 + COL_LINE / 2.0,
            baseline,
            7.2,
            Font::Bold,
            &line.number.to_string(),
            Align::Center,
            0.2,
        );
        let (font, label, gray) = if line.kind == "write_in" {
            if line.label.is_empty() {
                (Font::Italic, "(write-in)".to_string(), 0.6)
            } else {
                (Font::Italic, line.label.clone(), 0.0)
            }
        } else {
            (
                if bold { Font::Bold } else { Font::Regular },
                line.label.clone(),
                0.0,
            )
        };
        p.text(
            x0 + COL_LINE + 5.0,
            baseline,
            7.2,
            font,
            &fit(font, 7.2, &label, COL_DESC - 8.0),
            Align::Left,
            gray,
        );
        for (c, value) in line.values.iter().enumerate() {
            let cx = x0 + COL_LINE + COL_DESC + c as f32 * COL_NUM;
            p.text(
                cx + COL_NUM - 4.0,
                baseline,
                7.6,
                if bold { Font::Bold } else { Font::Regular },
                &units(r, *value),
                Align::Right,
                0.0,
            );
        }
        let heavy = line.kind == "subtotal" || line.kind == "total";
        p.rule(
            x0,
            top - rh,
            x0 + table_w,
            top - rh,
            if heavy { 0.8 } else { 0.3 },
            if heavy { 0.2 } else { 0.7 },
        );
        if heavy {
            p.rule(x0, top, x0 + table_w, top, 0.8, 0.2);
        }
        *y -= rh;
    }
    // Vertical rules and frame.
    let height = s.lines.len() as f32 * rh;
    let top = *y + height;
    p.rule(x0 + COL_LINE, top, x0 + COL_LINE, *y, 0.4, 0.5);
    for c in 0..6 {
        let cx = x0 + COL_LINE + COL_DESC + c as f32 * COL_NUM;
        p.rule(cx, top, cx, *y, 0.4, 0.5);
    }
    p.frame(x0, *y, table_w, height, 0.6, 0.3);
}

fn footer(p: &mut Page, r: &Report, page: usize, pages: usize) {
    let bi = build_info::get();
    p.rule(MARGIN, 30.0, PAGE_W - MARGIN, 30.0, 0.4, 0.6);
    p.text(
        MARGIN,
        20.0,
        6.5,
        Font::Regular,
        &format!(
            "Gallonbook {} (build {}, {}) · generated {} · {} cellar entries · {}",
            bi.version, bi.build, bi.commit, r.generated_on, r.entry_count, r.form_revision
        ),
        Align::Left,
        0.4,
    );
    p.text(
        PAGE_W - MARGIN,
        20.0,
        6.5,
        Font::Regular,
        &format!("Page {page} of {pages}"),
        Align::Right,
        0.4,
    );
}

fn small_heading(p: &mut Page, y: &mut f32, s: &str) {
    p.text(MARGIN, *y, 9.0, Font::Bold, s, Align::Left, 0.0);
    *y -= 4.0;
    p.rule(MARGIN, *y, PAGE_W - MARGIN, *y, 0.5, 0.4);
    *y -= 10.0;
}

fn kv(p: &mut Page, x: f32, y: f32, k: &str, v: &str) {
    p.text(x, y, 7.5, Font::Regular, k, Align::Left, 0.25);
    p.text(x + 150.0, y, 7.5, Font::Bold, v, Align::Right, 0.0);
}

/// Render the report as a two-page US Letter PDF.
pub fn render(r: &Report) -> Vec<u8> {
    let mut pages: Vec<Page> = Vec::new();

    // Page 1: header + Section A.
    let mut p1 = Page::new();
    let mut y = PAGE_H - MARGIN;
    header(&mut p1, r, &mut y);
    section_table(&mut p1, r, 0, &mut y);
    pages.push(p1);

    // Page 2: Section B + supporting schedules.
    let mut p2 = Page::new();
    let mut y = PAGE_H - MARGIN - 6.0;
    p2.text(
        MARGIN,
        y,
        8.0,
        Font::Bold,
        &format!(
            "{} · {} · {}",
            r.winery.name, r.winery.registry_number, r.period.label
        ),
        Align::Left,
        0.35,
    );
    y -= 18.0;
    section_table(&mut p2, r, 1, &mut y);
    y -= 22.0;

    let prec = r.precision;
    let g = |v: crate::units::Gallons| prec.format_units(v.round_to(prec));
    small_heading(
        &mut p2,
        &mut y,
        "SUPPORTING SCHEDULE — JUICE AND MUST (not wine; not reported in Part I)",
    );
    let col2 = MARGIN + 190.0;
    let col3 = MARGIN + 380.0;
    kv(
        &mut p2,
        MARGIN,
        y,
        "On hand beginning of period",
        &g(r.juice.opening),
    );
    kv(
        &mut p2,
        col2,
        y,
        "Fermented into wine",
        &g(r.juice.fermented),
    );
    kv(
        &mut p2,
        col3,
        y,
        "On hand end of period",
        &g(r.juice.closing),
    );
    y -= 11.0;
    kv(
        &mut p2,
        MARGIN,
        y,
        "Produced (crush / press)",
        &g(r.juice.produced),
    );
    kv(&mut p2, col2, y, "Removed", &g(r.juice.removed));
    y -= 11.0;
    kv(
        &mut p2,
        MARGIN,
        y,
        "Received / gains",
        &g(r.juice.received + r.juice.gains),
    );
    kv(
        &mut p2,
        col2,
        y,
        "Losses (lees, pomace)",
        &g(r.juice.losses),
    );
    y -= 11.0;
    if !r.juice.in_fermenters.is_empty() {
        let list: Vec<String> = r
            .juice
            .in_fermenters
            .iter()
            .map(|(v, gal)| format!("{v} {}", g(*gal)))
            .collect();
        p2.text(
            MARGIN,
            y,
            7.2,
            Font::Italic,
            &fit(
                Font::Italic,
                7.2,
                &format!("In fermenters at end of period: {}", list.join(" · ")),
                PAGE_W - 2.0 * MARGIN,
            ),
            Align::Left,
            0.2,
        );
        y -= 11.0;
    }
    y -= 8.0;

    small_heading(&mut p2, &mut y, "FRUIT CRUSHED THIS PERIOD");
    if r.fruit.is_empty() {
        p2.text(
            MARGIN,
            y,
            7.5,
            Font::Italic,
            "No crush entries in this period.",
            Align::Left,
            0.4,
        );
        y -= 11.0;
    } else {
        for (i, f) in r.fruit.iter().enumerate() {
            let x = if i % 2 == 0 { MARGIN } else { MARGIN + 270.0 };
            p2.text(x, y, 7.5, Font::Regular, &f.variety, Align::Left, 0.1);
            p2.text(
                x + 170.0,
                y,
                7.5,
                Font::Bold,
                &format!("{:.2} tons", f.tons),
                Align::Right,
                0.0,
            );
            p2.text(
                x + 240.0,
                y,
                7.5,
                Font::Regular,
                &format!("{} gal juice", g(f.juice)),
                Align::Right,
                0.2,
            );
            if i % 2 == 1 || i + 1 == r.fruit.len() {
                y -= 11.0;
            }
        }
    }
    y -= 8.0;

    small_heading(&mut p2, &mut y, "RECONCILIATION");
    for c in r.checks.iter().take(8) {
        let mark = match c.level.as_str() {
            "ok" => "OK",
            "warn" => "!",
            _ => "X",
        };
        let color = match c.level.as_str() {
            "ok" => 0.25,
            _ => 0.0,
        };
        p2.text(MARGIN, y, 7.5, Font::Bold, mark, Align::Left, color);
        for (k, l) in wrap(Font::Regular, 7.2, &c.message, PAGE_W - 2.0 * MARGIN - 20.0)
            .iter()
            .enumerate()
        {
            p2.text(
                MARGIN + 16.0,
                y - k as f32 * 9.0,
                7.2,
                Font::Regular,
                l,
                Align::Left,
                color,
            );
            if k > 0 {
                y -= 9.0;
            }
        }
        y -= 11.0;
    }
    if let Some(f) = &r.opening_from_filing {
        p2.text(
            MARGIN,
            y,
            7.2,
            Font::Italic,
            &format!("Line 1 of each section is carried from the report filed for {f}."),
            Align::Left,
            0.3,
        );
        y -= 11.0;
    }
    y -= 10.0;

    // Signature block (the official form carries the legal declaration).
    let sig_y = y.clamp(52.0, 118.0);
    p2.rule(MARGIN, sig_y, MARGIN + 250.0, sig_y, 0.5, 0.3);
    p2.text(
        MARGIN,
        sig_y - 9.0,
        6.5,
        Font::Regular,
        &format!(
            "Prepared by{}",
            if r.winery.signer.is_empty() {
                String::new()
            } else {
                format!(" ({})", r.winery.signer)
            }
        ),
        Align::Left,
        0.35,
    );
    p2.rule(MARGIN + 290.0, sig_y, MARGIN + 400.0, sig_y, 0.5, 0.3);
    p2.text(
        MARGIN + 290.0,
        sig_y - 9.0,
        6.5,
        Font::Regular,
        "Date",
        Align::Left,
        0.35,
    );
    if let Some(f) = &r.filed {
        p2.text(
            MARGIN + 430.0,
            sig_y + 2.0,
            8.0,
            Font::Bold,
            &format!("Filed {}", f.filed_on),
            Align::Left,
            0.0,
        );
    }
    pages.push(p2);

    // Assemble.
    let n = pages.len();
    let catalog = Ref::new(1);
    let tree = Ref::new(2);
    let f1 = Ref::new(3);
    let f2 = Ref::new(4);
    let f3 = Ref::new(5);
    let info = Ref::new(6);
    let mut next = 7;
    let mut page_ids = Vec::new();
    let mut content_ids = Vec::new();
    for _ in 0..n {
        page_ids.push(Ref::new(next));
        content_ids.push(Ref::new(next + 1));
        next += 2;
    }
    let mut pdf = Pdf::new();
    pdf.catalog(catalog).pages(tree);
    pdf.pages(tree)
        .kids(page_ids.iter().copied())
        .count(n as i32);
    for (i, mut page) in pages.into_iter().enumerate() {
        footer(&mut page, r, i + 1, n);
        let mut pw = pdf.page(page_ids[i]);
        pw.media_box(Rect::new(0.0, 0.0, PAGE_W, PAGE_H));
        pw.parent(tree);
        pw.contents(content_ids[i]);
        {
            let mut res = pw.resources();
            let mut fonts = res.fonts();
            fonts.pair(Font::Regular.name(), f1);
            fonts.pair(Font::Bold.name(), f2);
            fonts.pair(Font::Italic.name(), f3);
        }
        pw.finish();
        pdf.stream(content_ids[i], &page.c.finish());
    }
    for (id, base) in [
        (f1, "Helvetica"),
        (f2, "Helvetica-Bold"),
        (f3, "Helvetica-Oblique"),
    ] {
        pdf.type1_font(id)
            .base_font(Name(base.as_bytes()))
            .encoding_predefined(Name(b"WinAnsiEncoding"));
    }
    let title = format!(
        "Form 5120.17 worksheet — {} — {}",
        r.winery.name, r.period.label
    );
    let producer = format!("Gallonbook {}", build_info::get().version);
    pdf.document_info(info)
        .title(TextStr(&title))
        .creator(TextStr("Gallonbook"))
        .producer(TextStr(&producer));
    pdf.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths_and_wrapping() {
        assert!((text_width(Font::Regular, 10.0, "0000") - 22.24).abs() < 0.01);
        let lines = wrap(Font::Regular, 6.0, "ARTIFICIALLY CARBONATED WINE", 52.0);
        assert!(lines.len() >= 2);
        let f = fit(
            Font::Regular,
            8.0,
            "A very long write-in description that will not fit",
            60.0,
        );
        assert!(f.ends_with("..."));
        assert!(text_width(Font::Regular, 8.0, &f) <= 60.0);
    }

    #[test]
    fn encodes_dashes() {
        assert_eq!(winansi("a—b"), vec![b'a', 0x97, b'b']);
        assert_eq!(winansi("≤16%"), b"<=16%".to_vec());
    }
}
