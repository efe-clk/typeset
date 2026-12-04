//! Text styles (KR-5, step 7.4): how a run of text differs from the page's
//! outside styles becomes HTML around it. Bold is `<b>` and italic `<i>`,
//! which survive in feeds and reader views; colour, size, font family, other
//! weights and the language go on a `<span>`.
//!
//! Sizes are written in `em`, relative to the outside size, so the theme's
//! base size still scales the text. Adjacent runs with the same look share
//! one wrapper.
//!
//! Blocks (paragraphs, headings, table cells) get `text-align` the same way
//! (7.5).

use std::fmt::Write;

use tfw_html::{Element, Node};
use typst_library::World;
use typst_library::foundations::Smart;
use typst_library::foundations::StyleChain;
use typst_library::layout::{Abs, AlignElem, Corners, HAlignment, Length, Rel, Sides};
use typst_library::model::ParElem;
use typst_library::text::{
    FontBook, FontFlags, FontList, FontStyle, Lang, Region, TextElem, variant,
};
use typst_library::visualize::{Paint, Stroke};
use typst_utils::Numeric;

use super::Converter;

/// The text style of the page outside its content: what needs no markup.
pub(super) struct TextBase {
    weight: u16,
    italic: bool,
    fill: Paint,
    size: Abs,
    font: FontList,
    lang: Lang,
    region: Option<Region>,
    align: HAlignment,
    justify: bool,
}

impl TextBase {
    pub(super) fn new(styles: StyleChain<'_>) -> Self {
        let variant = variant(styles);
        Self {
            weight: variant.weight.to_number(),
            italic: variant.style != FontStyle::Normal,
            fill: styles.get_cloned(TextElem::fill),
            size: styles.resolve(TextElem::size),
            font: styles.get_cloned(TextElem::font),
            lang: styles.get(TextElem::lang),
            region: styles.get(TextElem::region),
            align: styles
                .get(AlignElem::alignment)
                .x()
                .unwrap_or(HAlignment::Start),
            justify: styles.get(ParElem::justify),
        }
    }

    /// `text-align` for a block in `styles`, if it differs.
    pub(super) fn block_style(&self, styles: StyleChain<'_>) -> Option<String> {
        let align = styles.get(AlignElem::alignment).x().unwrap_or(self.align);
        if align != self.align {
            Some(text_align(align))
        } else if styles.get(ParElem::justify) && !self.justify {
            Some("text-align: justify".into())
        } else {
            None
        }
    }

    /// The wrappers a run of text in `styles` needs, outermost first.
    fn wrappers(&self, styles: StyleChain<'_>, book: &FontBook) -> Vec<Element> {
        let variant = variant(styles);
        let weight = variant.weight.to_number();
        let bold = weight >= 600 && self.weight < 600;
        let italic = variant.style != FontStyle::Normal && !self.italic;

        let mut css = String::new();
        if weight != self.weight && !(bold && weight == 700) {
            write!(css, "font-weight: {weight}; ").unwrap();
        }
        let fill = styles.get_ref(TextElem::fill);
        if *fill != self.fill
            && let Paint::Solid(color) = fill
        {
            write!(css, "color: {}; ", color.to_hex()).unwrap();
        }
        let size = styles.resolve(TextElem::size);
        if size != self.size && self.size > Abs::zero() {
            write!(css, "font-size: {}em; ", number(size / self.size)).unwrap();
        }
        let font = styles.get_ref(TextElem::font);
        if *font != self.font {
            write!(css, "font-family: {}; ", font_family(font, book)).unwrap();
        }

        let lang = styles.get(TextElem::lang);
        let region = styles.get(TextElem::region);
        let lang = (lang != self.lang || region != self.region).then(|| match region {
            Some(region) => format!("{}-{}", lang.as_str(), region.as_str()),
            None => lang.as_str().to_owned(),
        });

        let mut wrappers = Vec::new();
        if bold {
            wrappers.push(Element::new("b"));
        }
        if italic {
            wrappers.push(Element::new("i"));
        }
        if !css.is_empty() || lang.is_some() {
            let mut span = Element::new("span");
            if let Some(lang) = lang {
                span = span.attr("lang", lang);
            }
            if !css.is_empty() {
                span = span.attr("style", css.trim_end().trim_end_matches(';'));
            }
            wrappers.push(span);
        }
        wrappers
    }
}

impl Converter<'_, '_> {
    /// `text-align` for a block in `styles`, if it differs from the page's.
    pub(super) fn block_style(&self, styles: StyleChain<'_>) -> Option<String> {
        self.bases
            .last()
            .expect("the root base is never removed")
            .block_style(styles)
    }

    /// Appends text in its style, joining the run before it if that has the
    /// same look.
    pub(super) fn styled_text(&mut self, out: &mut Vec<Node>, text: &str, styles: StyleChain<'_>) {
        let base = self.bases.last().expect("the root base is never removed");
        let wrappers = base.wrappers(styles, self.engine.world.book());
        if wrappers.is_empty() {
            self.text(out, text);
        } else if let Some(run) = same_run(out, &wrappers) {
            self.text(run, text);
        } else if let Some(last) = text.chars().next_back() {
            self.last_char = Some(last);
            let mut node = Node::Text(text.to_owned());
            for wrapper in wrappers.into_iter().rev() {
                node = wrapper.child(node).into();
            }
            out.push(node);
        }
    }
}

/// `text-align` for a horizontal alignment.
pub(super) fn text_align(align: HAlignment) -> String {
    let value = match align {
        HAlignment::Start => "start",
        HAlignment::Left => "left",
        HAlignment::Center => "center",
        HAlignment::Right => "right",
        HAlignment::End => "end",
    };
    format!("text-align: {value}")
}

/// The children of the last run in `out` if it has exactly these wrappers.
fn same_run<'a>(out: &'a mut Vec<Node>, wrappers: &[Element]) -> Option<&'a mut Vec<Node>> {
    let Some((first, rest)) = wrappers.split_first() else {
        return Some(out);
    };
    match out.last_mut() {
        Some(Node::Element(element))
            if element.tag() == first.tag() && element.attrs() == first.attrs() =>
        {
            same_run(element.child_nodes_mut(), rest)
        }
        _ => None,
    }
}

/// A CSS `font-family` list: the fonts' own names, then the generic family
/// of the first one where it is known, for readers without these fonts.
fn font_family(font: &FontList, book: &FontBook) -> String {
    let mut generic = None;
    let mut names = Vec::new();
    for (i, family) in font.into_iter().enumerate() {
        let info = book
            .select_family(family.as_str())
            .next()
            .and_then(|index| book.info(index));
        let name = info.map_or(family.as_str(), |info| info.family.as_str());
        names.push(format!("'{}'", name.replace(['\'', '\\'], "")));
        if i == 0 {
            // Many serif fonts do not declare themselves serif: say nothing
            // rather than something wrong.
            let flags = info.map_or(FontFlags::empty(), |info| info.flags);
            let lower = family.as_str();
            generic = if flags.contains(FontFlags::MONOSPACE) || lower.contains("mono") {
                Some("monospace")
            } else if flags.contains(FontFlags::SERIF) {
                Some("serif")
            } else if lower.contains("sans") {
                Some("sans-serif")
            } else {
                None
            };
        }
    }
    names.extend(generic.map(str::to_owned));
    names.join(", ")
}

/// A number with at most three decimals and no trailing zeros.
fn number(value: f64) -> String {
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".into()
    } else {
        text.into()
    }
}

/// The look of a `block` or `box` (7.5): background, border, corner radius,
/// inner padding and size, as CSS declarations. Empty if it has none.
pub(super) struct BoxLook<'a> {
    pub fill: &'a Option<Paint>,
    pub stroke: &'a Sides<Option<Option<Stroke>>>,
    pub radius: &'a Corners<Option<Rel<Length>>>,
    pub inset: &'a Sides<Option<Rel<Length>>>,
    pub width: Option<Rel<Length>>,
    pub height: Option<Rel<Length>>,
}

impl BoxLook<'_> {
    pub(super) fn css(&self) -> String {
        let mut css = Vec::new();
        if let Some(Paint::Solid(color)) = self.fill {
            css.push(format!("background-color: {}", color.to_hex()));
        }
        let sides = [
            ("top", &self.stroke.top),
            ("right", &self.stroke.right),
            ("bottom", &self.stroke.bottom),
            ("left", &self.stroke.left),
        ];
        let borders: Vec<_> = sides
            .iter()
            .map(|(side, stroke)| (side, stroke.as_ref().and_then(|s| s.as_ref()).map(border)))
            .collect();
        if borders.iter().all(|(_, border)| *border == borders[0].1) {
            if let Some(border) = &borders[0].1 {
                css.push(format!("border: {border}"));
            }
        } else {
            for (side, border) in borders {
                if let Some(border) = border {
                    css.push(format!("border-{side}: {border}"));
                }
            }
        }
        let corners = [
            &self.radius.top_left,
            &self.radius.top_right,
            &self.radius.bottom_right,
            &self.radius.bottom_left,
        ];
        if corners
            .iter()
            .any(|corner| corner.is_some_and(|c| !c.is_zero()))
        {
            let values: Vec<_> = corners
                .iter()
                .map(|corner| rel(corner.unwrap_or_default()))
                .collect();
            css.push(format!("border-radius: {}", shorthand(&values)));
        }
        let insets = [
            &self.inset.top,
            &self.inset.right,
            &self.inset.bottom,
            &self.inset.left,
        ];
        if insets
            .iter()
            .any(|inset| inset.is_some_and(|i| !i.is_zero()))
        {
            let values: Vec<_> = insets
                .iter()
                .map(|inset| rel(inset.unwrap_or_default()))
                .collect();
            css.push(format!("padding: {}", shorthand(&values)));
        }
        if let Some(width) = self.width {
            css.push(format!("width: {}", rel(width)));
        }
        if let Some(height) = self.height {
            css.push(format!("height: {}", rel(height)));
        }
        css.join("; ")
    }
}

/// `padding` for four sides (top, right, bottom, left), if any is set.
pub(super) fn padding(sides: [Rel<Length>; 4]) -> Option<String> {
    sides
        .iter()
        .any(|side| !side.is_zero())
        .then(|| format!("padding: {}", shorthand(&sides.map(rel))))
}

/// A CSS border for a Typst stroke. Black becomes `currentColor`, like in
/// drawings, so the border follows the theme's text colour (dark mode).
fn border(stroke: &Stroke) -> String {
    let thickness = stroke
        .thickness
        .custom()
        .unwrap_or(Length::from(Abs::pt(1.0)));
    let style = match stroke.dash {
        Smart::Custom(Some(_)) => "dashed",
        _ => "solid",
    };
    let color = match &stroke.paint {
        Smart::Custom(Paint::Solid(color)) if color.to_hex() != "#000000" => color.to_hex().into(),
        _ => "currentColor".to_owned(),
    };
    format!("{} {style} {color}", length(thickness))
}

/// The shortest CSS form of four side values (top, right, bottom, left).
fn shorthand(values: &[String]) -> String {
    match values {
        [a, b, c, d] if a == b && b == c && c == d => a.clone(),
        [a, b, c, d] if a == c && b == d => format!("{a} {b}"),
        _ => values.join(" "),
    }
}

/// A Typst length in CSS: points, `em` or both.
pub(super) fn length(length: Length) -> String {
    let pt = length.abs.to_pt();
    let em = length.em.get();
    match (pt != 0.0, em != 0.0) {
        (false, false) => "0".into(),
        (true, false) => format!("{}pt", number(pt)),
        (false, true) => format!("{}em", number(em)),
        (true, true) => format!("calc({}pt + {}em)", number(pt), number(em)),
    }
}

/// A Typst relative length in CSS: a percentage, a length or both.
pub(super) fn rel(rel: Rel<Length>) -> String {
    let percent = rel.rel.get() * 100.0;
    if rel.abs.is_zero() && percent != 0.0 {
        format!("{}%", number(percent))
    } else if percent == 0.0 {
        length(rel.abs)
    } else {
        let abs = length(rel.abs);
        let abs = abs
            .strip_prefix("calc(")
            .and_then(|a| a.strip_suffix(')'))
            .unwrap_or(&abs);
        format!("calc({}% + {abs})", number(percent))
    }
}
