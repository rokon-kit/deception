//! Breaks blocks into positioned lines on A4 pages.

use skrifa::instance::{LocationRef, Size};
use skrifa::{FontRef, MetadataProvider};

use super::Block;
use crate::error::{AppError, AppResult};
use crate::model::Severity;

pub const PAGE: (f32, f32) = (595.0, 842.0);
const MARGIN: f32 = 52.0;
const WIDTH: f32 = PAGE.0 - 2.0 * MARGIN;
const BOTTOM: f32 = PAGE.1 - 60.0;
const LABEL_WIDTH: f32 = 112.0;
const CELL: f32 = 6.0;

pub type Color = (u8, u8, u8);
const INK: Color = (28, 32, 40);
const MUTED: Color = (96, 104, 118);
const LINE: Color = (214, 218, 226);
const PANEL: Color = (244, 245, 248);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Regular,
    Bold,
    Mono,
}

impl Face {
    pub const ALL: [Self; 3] = [Self::Regular, Self::Bold, Self::Mono];

    pub fn bytes(self) -> &'static [u8] {
        match self {
            Self::Regular => include_bytes!("../../fonts/LiberationSans-Regular.ttf"),
            Self::Bold => include_bytes!("../../fonts/LiberationSans-Bold.ttf"),
            Self::Mono => include_bytes!("../../fonts/LiberationMono-Regular.ttf"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    Text { x: f32, y: f32, face: Face, size: f32, color: Color, text: String },
    Rect { x: f32, y: f32, width: f32, height: f32, color: Color },
}

pub struct Fonts {
    faces: Vec<(Face, FontRef<'static>)>,
}

impl Fonts {
    pub fn load() -> AppResult<Self> {
        let faces = Face::ALL
            .into_iter()
            .map(|face| {
                let font = FontRef::new(face.bytes()).map_err(|e| AppError::Report(e.to_string()))?;
                Ok((face, font))
            })
            .collect::<AppResult<_>>()?;
        Ok(Self { faces })
    }

    fn width_of(&self, face: Face, size: f32) -> impl Fn(char) -> Option<f32> + '_ {
        let font = self.faces.iter().find(|(f, _)| *f == face).map(|(_, font)| font);
        let parts = font.map(|font| (font.charmap(), font.glyph_metrics(Size::new(size), LocationRef::default())));
        move |c| {
            let (charmap, metrics) = parts.as_ref()?;
            metrics.advance_width(charmap.map(c)?)
        }
    }

    /// Wraps text to `width`. Characters the font lacks become `?`, because the
    /// PDF would otherwise show an empty box.
    pub fn wrap(&self, text: &str, face: Face, size: f32, width: f32) -> Vec<String> {
        let measure = self.width_of(face, size);
        let space = measure(' ').unwrap_or(size / 4.0);
        let mut lines = Vec::new();
        for source in text.lines() {
            let indent: String = source
                .chars()
                .take_while(|c| *c == ' ' || *c == '\t')
                .flat_map(|c| if c == '\t' { "    ".chars() } else { " ".chars() })
                .collect();
            let mut line = if face == Face::Mono { indent } else { String::new() };
            let mut used = line.chars().count() as f32 * space;
            let mut empty = true;
            for word in source.split_whitespace() {
                let word: String = word.chars().map(|c| if measure(c).is_some() { c } else { '?' }).collect();
                let word_width: f32 = word.chars().filter_map(&measure).sum();
                if !empty && used + space + word_width > width {
                    lines.push(std::mem::take(&mut line));
                    used = 0.0;
                    empty = true;
                }
                if !empty {
                    line.push(' ');
                    used += space;
                }
                for c in word.chars() {
                    let advance = measure(c).unwrap_or(0.0);
                    // A word longer than the line, such as a URL, is split.
                    if used + advance > width && !line.is_empty() {
                        lines.push(std::mem::take(&mut line));
                        used = 0.0;
                    }
                    line.push(c);
                    used += advance;
                }
                empty = false;
            }
            lines.push(line);
        }
        lines
    }
}

pub fn severity_color(severity: Severity) -> Color {
    match severity {
        Severity::Critical => (185, 28, 28),
        Severity::High => (194, 65, 12),
        Severity::Medium => (146, 100, 0),
        Severity::Low => (29, 78, 216),
        Severity::Info => MUTED,
    }
}

struct Pages<'a> {
    fonts: &'a Fonts,
    pages: Vec<Vec<Op>>,
    y: f32,
}

pub fn paginate(blocks: &[Block], fonts: &Fonts) -> Vec<Vec<Op>> {
    let mut pages = Pages { fonts, pages: vec![Vec::new()], y: MARGIN };
    for block in blocks {
        pages.block(block);
    }
    let total = pages.pages.len();
    for (index, page) in pages.pages.iter_mut().enumerate() {
        page.push(Op::Text {
            x: MARGIN,
            y: PAGE.1 - 32.0,
            face: Face::Regular,
            size: 8.0,
            color: MUTED,
            text: format!("Confidential security report. Page {} of {total}", index + 1),
        });
    }
    pages.pages
}

impl Pages<'_> {
    fn push(&mut self, op: Op) {
        if let Some(page) = self.pages.last_mut() {
            page.push(op);
        }
    }

    /// Starts a new page unless `height` still fits.
    fn need(&mut self, height: f32) {
        if self.y + height > BOTTOM && self.y > MARGIN {
            self.pages.push(Vec::new());
            self.y = MARGIN;
        }
    }

    fn text(&mut self, x: f32, face: Face, size: f32, color: Color, text: String) {
        self.push(Op::Text { x, y: self.y + size, face, size, color, text });
    }

    fn lines(&mut self, text: &str, face: Face, size: f32, color: Color) {
        let leading = size * 1.45;
        for line in self.fonts.wrap(text, face, size, WIDTH) {
            self.need(leading);
            self.text(MARGIN, face, size, color, line);
            self.y += leading;
        }
    }

    fn block(&mut self, block: &Block) {
        match block {
            Block::Title(text) => {
                self.lines(text, Face::Bold, 20.0, INK);
                self.y += 10.0;
            }
            Block::Heading(text) => {
                self.y += 14.0;
                // Keep a heading together with what follows it.
                self.need(70.0);
                self.lines(text, Face::Bold, 14.0, INK);
                self.push(Op::Rect { x: MARGIN, y: self.y, width: WIDTH, height: 0.7, color: LINE });
                self.y += 9.0;
            }
            Block::Finding { severity, title } => {
                self.y += 8.0;
                self.need(70.0);
                self.lines(&severity.as_str().to_uppercase(), Face::Bold, 8.5, severity_color(*severity));
                self.lines(title, Face::Bold, 11.5, INK);
                self.y += 3.0;
            }
            Block::Label(text) => {
                self.y += 2.0;
                self.need(30.0);
                self.lines(text, Face::Bold, 9.0, MUTED);
                self.y += 1.0;
            }
            Block::Paragraph(text) => {
                self.lines(text, Face::Regular, 10.0, INK);
                self.y += 6.0;
            }
            Block::Note(text) => {
                self.lines(text, Face::Regular, 9.0, MUTED);
                self.y += 6.0;
            }
            Block::Fields(fields) => self.fields(fields),
            Block::Table { header, rows } => self.table(header, rows),
            Block::Code(text) => self.code(text),
        }
    }

    fn fields(&mut self, fields: &[(String, String)]) {
        const SIZE: f32 = 9.5;
        for (name, value) in fields {
            for (index, line) in
                self.fonts.wrap(value, Face::Regular, SIZE, WIDTH - LABEL_WIDTH).into_iter().enumerate()
            {
                self.need(SIZE * 1.5);
                if index == 0 {
                    self.text(MARGIN, Face::Regular, SIZE, MUTED, name.clone());
                }
                self.text(MARGIN + LABEL_WIDTH, Face::Regular, SIZE, INK, line);
                self.y += SIZE * 1.5;
            }
        }
        self.y += 6.0;
    }

    fn code(&mut self, text: &str) {
        const SIZE: f32 = 8.0;
        const LEADING: f32 = 11.0;
        self.y += 2.0;
        for line in self.fonts.wrap(text, Face::Mono, SIZE, WIDTH - 2.0 * CELL) {
            self.need(LEADING);
            // One strip per line, so that a block can continue on the next page.
            self.push(Op::Rect { x: MARGIN, y: self.y, width: WIDTH, height: LEADING + 0.2, color: PANEL });
            self.text(MARGIN + CELL, Face::Mono, SIZE, INK, line);
            self.y += LEADING;
        }
        self.y += 8.0;
    }

    fn table(&mut self, header: &[String], rows: &[Vec<String>]) {
        let shares: &[f32] = if header.len() == 4 { &[0.13, 0.42, 0.28, 0.17] } else { &[0.23, 0.17, 0.60] };
        self.row(header, shares, Face::Bold, true);
        for row in rows {
            self.row(row, shares, Face::Regular, false);
        }
        self.y += 8.0;
    }

    fn row(&mut self, cells: &[String], shares: &[f32], face: Face, is_header: bool) {
        const SIZE: f32 = 9.0;
        const LEADING: f32 = 12.5;
        let wrapped: Vec<_> = cells
            .iter()
            .zip(shares)
            .map(|(cell, share)| self.fonts.wrap(cell, face, SIZE, WIDTH * share - CELL))
            .collect();
        let height = wrapped.iter().map(Vec::len).max().unwrap_or(1) as f32 * LEADING + 7.0;
        self.need(height);
        let top = self.y;
        let mut x = MARGIN;
        for ((index, lines), share) in wrapped.into_iter().enumerate().zip(shares) {
            self.y = top + 3.0;
            for line in lines {
                let severity = Severity::parse(&line).filter(|_| index == 0 && !is_header);
                let color = severity.map_or(if is_header { MUTED } else { INK }, severity_color);
                self.text(x, if severity.is_some() { Face::Bold } else { face }, SIZE, color, line);
                self.y += LEADING;
            }
            x += WIDTH * share;
        }
        self.y = top + height;
        self.push(Op::Rect { x: MARGIN, y: self.y - 1.0, width: WIDTH, height: 0.5, color: LINE });
    }
}
