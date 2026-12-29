use krilla::Document;
use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point, Rect};
use krilla::metadata::Metadata;
use krilla::page::PageSettings;
use krilla::paint::Fill;
use krilla::text::{Font, TextDirection};

use super::Block;
use super::layout::{Color, Face, Fonts, Op, PAGE, paginate};
use crate::error::{AppError, AppResult};

pub fn render(blocks: &[Block]) -> AppResult<Vec<u8>> {
    let pages = paginate(blocks, &Fonts::load()?);
    let fonts = Face::ALL
        .into_iter()
        .map(|face| {
            let font = Font::new(face.bytes().to_vec().into(), 0);
            font.map(|font| (face, font)).ok_or_else(|| AppError::Report("a bundled font is damaged".into()))
        })
        .collect::<AppResult<Vec<_>>>()?;

    let mut document = Document::new();
    let title =
        blocks.iter().find_map(|block| if let Block::Title(title) = block { Some(title.clone()) } else { None });
    document.set_metadata(Metadata::new().title(title.unwrap_or_default()).language("en".into()));
    for ops in pages {
        let settings = PageSettings::from_wh(PAGE.0, PAGE.1).ok_or_else(|| AppError::Report("bad page size".into()))?;
        let mut page = document.start_page_with(settings);
        let mut surface = page.surface();
        for op in ops {
            match op {
                Op::Text { x, y, face, size, color, text } => {
                    let Some((_, font)) = fonts.iter().find(|(f, _)| *f == face) else { continue };
                    surface.set_fill(Some(fill(color)));
                    surface.draw_text(Point::from_xy(x, y), font.clone(), size, &text, false, TextDirection::Auto);
                }
                Op::Rect { x, y, width, height, color } => {
                    let Some(rect) = Rect::from_xywh(x, y, width, height) else { continue };
                    let mut path = PathBuilder::new();
                    path.push_rect(rect);
                    if let Some(path) = path.finish() {
                        surface.set_fill(Some(fill(color)));
                        surface.draw_path(&path);
                    }
                }
            }
        }
        surface.finish();
        page.finish();
    }
    document.finish().map_err(|e| AppError::Report(format!("{e:?}")))
}

fn fill((red, green, blue): Color) -> Fill {
    Fill { paint: rgb::Color::new(red, green, blue).into(), ..Fill::default() }
}
