//! Equations as MathML Core (architecture decision KR-6).
//!
//! Typst resolves an equation's body into its math IR
//! ([`resolve_equation`]): symbols with their math class and styled letters
//! (`x` → `𝑥`), fractions, roots, scripts, delimiters, matrices and the
//! spacing between items. This module writes that IR as MathML, so the
//! browser lays the equation out with a math font: the text can be
//! selected, found, zoomed and read aloud.
//!
//! - Operators (`mo`) only carry what differs from the MathML operator
//!   dictionary (form, spacing, stretching), like Typst's own HTML export.
//! - `displaystyle` and `scriptlevel` are written only where Typst's size
//!   differs from what the browser derives (e.g. `display()`).
//! - Alignment and the gaps in multiline equations and matrices are
//!   `style` attributes. What is the same everywhere is in typeset's math
//!   stylesheet (see `typeset-site`), which pages with math load.
//! - The equation is resolved for the paged target, so `strong`, `emph`,
//!   `underline`, `highlight` and friends become text styles, like in the
//!   PDF; they are CSS on the MathML elements (`style.rs`).
//! - Non-math content inside an equation (boxes, links, shapes) is converted
//!   like outside it and embedded in an `<mtext>`, which may hold HTML.
//! - A skewed fraction is its parts with the slash between them.
//! - An `html.elem` inside an equation shows its content, as in the PDF
//!   (`rules.rs`).
//! - MathML Core cannot draw cancel lines: such an equation is shown as SVG.
//!   The equation is first written without converting embedded content, so
//!   nothing is converted twice when it turns out to need SVG.

use std::fmt::Write as _;

use ecow::EcoVec;

use typeset_html::{Element, Node};
use typst_assets::mathml::{
    Form, OperatorInfo, Properties, is_fence, is_separator, is_stretch_axis_inline,
    will_auto_transform,
};
use typst_library::diag::SourceDiagnostic;
use typst_library::diag::SourceResult;
use typst_library::foundations::{Content, NativeElement, Packed, StyleChain, Target, TargetElem};
use typst_library::introspection::{Locator, Tag};
use typst_library::layout::{Axis, BlockBody, BlockElem, Em, FixedAlignment, Length};
use typst_library::math::ir::{
    AccentItem, FencedItem, FractionItem, GlyphItem, MathItem, MathKind, MathProperties,
    MultilineItem, PRIME_CHAR, Position, RadicalItem, ScriptsItem, Stretch, TableItem,
};
use typst_library::math::{EquationElem, LeftRightAlternator, MathSize, ir::resolve_equation};
use typst_library::model::{Destination, LinkElem, LinkMarker, LinkTarget};
use typst_library::routines::Arenas;
use typst_library::text::TextElem;
use typst_syntax::Span;
use typst_utils::Numeric;
use unicode_math_class::MathClass;

use super::style::TextBase;
use super::{Converter, Mode};

/// The width Typst gives a space in math.
const SPACE_WIDTH: f64 = 4.0 / 18.0;
/// The gap between the lines of a multiline equation.
const ROW_GAP: &str = "0.5em";

impl Converter<'_, '_> {
    /// The `<math>` element of an equation, or `None` if MathML cannot show
    /// it (then it becomes SVG).
    pub(super) fn mathml(
        &mut self,
        elem: &Packed<EquationElem>,
        styles: StyleChain<'_>,
        block: bool,
    ) -> SourceResult<Option<Element>> {
        let Some(location) = elem.location() else {
            return Ok(None);
        };
        let arenas = Arenas::default();
        let paged = TargetElem::target.set(Target::Paged).wrap();
        let item = resolve_equation(
            elem,
            self.engine,
            Locator::synthesize(location),
            &arenas,
            styles.chain(&paged),
        )?;
        // A dry run first: embedded content is only converted once the
        // whole equation is known to fit MathML.
        if Writer::new(block, styles, None).nodes(&item, None).is_err() {
            return Ok(None);
        }
        let mut writer = Writer::new(block, styles, Some(self));
        let nodes = writer.nodes(&item, None);
        if let Some(error) = writer.error {
            return Err(error);
        }
        let Ok(nodes) = nodes else {
            return Ok(None);
        };
        let tags = writer.tags;
        for tag in &tags {
            self.introspector.discover_tag(tag, ());
        }
        let mut math = Element::new("math").children(nodes);
        if block {
            math = math.attr("display", "block");
        }
        if let Some(css) = self.math_css(styles) {
            math = math.attr("style", css);
        }
        Ok(Some(math))
    }
}

/// Whether `content` is a block that lays itself out (what the paged rules
/// make of shapes and images): it can only be drawn.
fn is_drawn(content: &Content, styles: StyleChain<'_>) -> bool {
    content.to_packed::<BlockElem>().is_some_and(|block| {
        !matches!(
            block.body.get_ref(styles),
            None | Some(BlockBody::Content(_))
        )
    })
}

/// Something MathML Core cannot show.
struct Unsupported;

type Written<T> = Result<T, Unsupported>;

/// Where an item sits among its siblings; decides the default form of an
/// operator.
#[derive(Copy, Clone)]
enum Place {
    Start,
    Middle,
    End,
    /// The only item, with the form it should have if any.
    Only(Option<Form>),
}

impl Place {
    fn form(self) -> Form {
        match self {
            Self::Start => Form::Prefix,
            Self::Middle => Form::Infix,
            Self::End => Form::Postfix,
            Self::Only(form) => form.unwrap_or(Form::Infix),
        }
    }
}

/// The spacing and place of an embellished operator (an operator with
/// scripts or an accent), handed down to the `mo` at its core.
struct Embellishment {
    lspace: Option<Em>,
    rspace: Option<Em>,
    place: Place,
    limits: bool,
}

/// The MathML Core CSS math properties in effect, so that attributes are
/// only written where Typst differs from what the browser applies.
#[derive(Copy, Clone, PartialEq)]
struct Style {
    /// `math-style: normal` (display) rather than `compact`.
    display: bool,
    /// `math-shift: compact` (cramped).
    cramped: bool,
    /// `math-depth`: the script level.
    depth: u32,
}

impl Style {
    fn of(size: MathSize, cramped: bool) -> Self {
        let (display, depth) = match size {
            MathSize::Display => (true, 0),
            MathSize::Text => (false, 0),
            MathSize::Script => (false, 1),
            MathSize::ScriptScript => (false, 2),
        };
        Self {
            display,
            cramped,
            depth,
        }
    }

    /// `math-depth: auto-add`: one deeper in compact style.
    fn auto_add(self) -> Self {
        Self {
            depth: self.depth + u32::from(!self.display),
            ..self
        }
    }

    fn add(self, levels: u32) -> Self {
        Self {
            depth: self.depth + levels,
            ..self
        }
    }

    fn compact(self) -> Self {
        Self {
            display: false,
            ..self
        }
    }

    fn cramped(self) -> Self {
        Self {
            cramped: true,
            ..self
        }
    }
}

struct Writer<'c, 'a, 'e> {
    style: Style,
    embellishment: Option<Embellishment>,
    /// Introspection tags inside the equation.
    tags: Vec<Tag>,
    /// The equation's text style: what its tokens need no CSS for.
    base: TextBase,
    /// The link the equation is in, if any.
    link: Option<Destination>,
    /// Converts embedded content; `None` in the dry run.
    converter: Option<&'c mut Converter<'a, 'e>>,
    /// The first error converting embedded content.
    error: Option<EcoVec<SourceDiagnostic>>,
}

impl<'c, 'a, 'e> Writer<'c, 'a, 'e> {
    fn new(
        block: bool,
        styles: StyleChain<'_>,
        converter: Option<&'c mut Converter<'a, 'e>>,
    ) -> Self {
        Self {
            style: Style {
                display: block,
                cramped: false,
                depth: 0,
            },
            embellishment: None,
            tags: Vec::new(),
            base: TextBase::new(styles),
            link: styles.get_cloned(LinkElem::current),
            converter,
            error: None,
        }
    }

    /// `token` with its text in a link to `dest` (tokens may hold HTML).
    fn link(&mut self, mut token: Element, dest: Destination, span: Span) -> Element {
        let Some(converter) = self.converter.as_deref_mut() else {
            return token;
        };
        let a = match dest {
            Destination::Url(url) => Element::new("a").attr("href", url.as_str()),
            Destination::Location(location) => converter.internal_link(location, span),
            Destination::Position(_) => return token,
        };
        let text = std::mem::take(token.child_nodes_mut());
        token.child_nodes_mut().push(a.children(text).into());
        token
    }

    /// Non-math content inside the equation, converted like outside it (for
    /// the HTML target again) into an `<mtext>`.
    fn embed(
        &mut self,
        content: &Content,
        locator: Locator<'_>,
        styles: StyleChain<'_>,
    ) -> Written<Element> {
        Ok(Element::new("mtext").children(self.converted(content, locator, styles)?))
    }

    /// `content` converted like outside the equation: the content of an
    /// `<mtext>` or other token, which may hold HTML. Nothing in the dry run.
    fn converted(
        &mut self,
        content: &Content,
        locator: Locator<'_>,
        styles: StyleChain<'_>,
    ) -> Written<Vec<Node>> {
        let Some(converter) = self.converter.as_deref_mut() else {
            return Ok(Vec::new());
        };
        let outer = std::mem::replace(&mut converter.inline, true);
        let children = if is_drawn(content, styles) {
            // Already shown by a paged rule (a shape): only drawing is left.
            let label = content.plain_text();
            converter
                .svg(&mut locator.split(), content, styles, Some(&label), true)
                .map(|svg| svg.into_iter().map(Node::from).collect())
        } else {
            let html = TargetElem::target.set(Target::Html).wrap();
            converter.children(locator, content, styles.chain(&html), Mode::Fragment)
        };
        converter.inline = outer;
        match children {
            Ok(children) => Ok(children),
            Err(error) => {
                self.error.get_or_insert(error);
                Err(Unsupported)
            }
        }
    }

    fn with_style<T>(&mut self, style: Style, f: impl FnOnce(&mut Self) -> T) -> T {
        let previous = std::mem::replace(&mut self.style, style);
        let result = f(self);
        self.style = previous;
        result
    }

    /// The nodes of `item`: of each item if it is a group. `only` is the
    /// form of a lone operator.
    fn nodes(&mut self, item: &MathItem<'_>, only: Option<Form>) -> Written<Vec<Node>> {
        let items = item.as_slice();
        let count = items.len();
        let mut out = Vec::new();
        for (i, item) in items.iter().enumerate() {
            let place = if count == 1 {
                Place::Only(only)
            } else if i == 0 {
                Place::Start
            } else if i + 1 == count {
                Place::End
            } else {
                Place::Middle
            };
            self.item(item, place, &mut out)?;
        }
        Ok(out)
    }

    /// `item` as one node: several are wrapped in an `<mrow>`.
    fn node(&mut self, item: &MathItem<'_>) -> Written<Node> {
        Ok(row(self.nodes(item, None)?))
    }

    /// A script or accent mark: a lone operator there has no form or
    /// spacing of its own (MathML Core would make it postfix and ignore
    /// the spacing).
    fn lone(&mut self, item: &MathItem<'_>) -> Written<Node> {
        let node = row(self.nodes(item, Some(Form::Postfix))?);
        Ok(match node {
            Node::Element(element) if element.tag().as_str() == "mo" => {
                without(&element, &["form", "lspace", "rspace"]).into()
            }
            node => node,
        })
    }

    fn item(&mut self, item: &MathItem<'_>, place: Place, out: &mut Vec<Node>) -> Written<()> {
        let component = match item {
            MathItem::Component(component) => component,
            MathItem::Spacing(amount, _, _) => {
                out.push(Element::new("mspace").attr("width", length(*amount)).into());
                return Ok(());
            }
            MathItem::Space => {
                out.push(space(SPACE_WIDTH, None).into());
                return Ok(());
            }
            MathItem::Tag(tag) => {
                self.tags.push(tag.clone());
                return Ok(());
            }
        };
        let props = &component.props;
        let embellished = is_embellished_operator(item);

        let target = Style::of(props.size, props.cramped);
        // The browser never goes deeper than 2 by itself.
        let scriptlevel = (target.depth != self.style.depth.min(2)).then_some(target.depth);
        let displaystyle = (target.display != self.style.display).then_some(target.display);
        let shift = (target.cramped != self.style.cramped).then_some(target.cramped);

        if !embellished
            && !props.align_form_infix
            && let Some(lspace) = props.lspace.filter(|space| !space.is_zero())
        {
            out.push(space(lspace.get(), scriptlevel).into());
        }
        if embellished
            && !matches!(component.kind, MathKind::Glyph(_) | MathKind::Text(_))
            && self.embellishment.is_none()
            && !props.align_form_infix
        {
            self.embellishment = Some(Embellishment {
                lspace: props.lspace,
                rspace: props.rspace,
                place,
                limits: has_limits(item),
            });
        }

        let style = if target != self.style {
            target
        } else {
            self.style
        };
        let node = self.with_style(style, |writer| -> Written<Node> {
            Ok(match &component.kind {
                MathKind::Group(_) => writer.node(item)?,
                MathKind::Glyph(glyph) => writer.glyph(glyph, props, place).into(),
                MathKind::Text(text) => {
                    if props.class() == MathClass::Large {
                        writer
                            .operator(
                                &text.text,
                                props,
                                place,
                                Some(Form::Prefix),
                                Flags::default(),
                            )
                            .into()
                    } else {
                        Element::new("mtext").text(text.text.as_str()).into()
                    }
                }
                MathKind::Number(number) => Element::new("mn").text(number.text.as_str()).into(),
                MathKind::Primes(primes) => {
                    let text: String = std::iter::repeat_n(PRIME_CHAR, primes.count).collect();
                    writer
                        .operator(&text, props, place, Some(Form::Postfix), Flags::default())
                        .into()
                }
                MathKind::Fraction(fraction) => writer.fraction(fraction)?.into(),
                MathKind::Radical(radical) => writer.radical(radical)?.into(),
                MathKind::Scripts(scripts) => writer.scripts(scripts)?,
                MathKind::Accent(accent) => writer.accent(accent)?.into(),
                MathKind::Fenced(fenced) => writer.fenced(fenced)?.into(),
                MathKind::Table(table) => writer.table(table, component.styles)?.into(),
                MathKind::Multiline(multiline) => writer.multiline(multiline)?.into(),
                MathKind::Line(line) => {
                    // An overline is drawn like an accent (and its base is
                    // cramped, like in the browser).
                    let (tag, mark, accent, style) = match line.position {
                        Position::Above => ("mover", "\u{203E}", "accent", writer.style.cramped()),
                        Position::Below => ("munder", "_", "accentunder", writer.style),
                    };
                    let base = writer.with_style(style, |w| w.node(&line.base))?;
                    let mark = Element::new("mo").attr("stretchy", "true").text(mark);
                    Element::new(tag)
                        .attr(accent, "true")
                        .child(base)
                        .child(mark)
                        .into()
                }
                MathKind::SkewedFraction(fraction) => {
                    let numerator = writer.node(&fraction.numerator)?;
                    // Typst grows the slash with the parts; text-sized parts
                    // need none.
                    let slash = match writer.lone(&fraction.slash)? {
                        Node::Element(slash) => without(&slash, &["stretchy", "symmetric"]).into(),
                        node => node,
                    };
                    let denominator = writer.node(&fraction.denominator)?;
                    Element::new("mrow")
                        .child(numerator)
                        .child(slash)
                        .child(denominator)
                        .into()
                }
                MathKind::Box(item) => writer
                    .embed(
                        &item.elem.clone().pack(),
                        item.locator.relayout(),
                        component.styles,
                    )?
                    .into(),
                MathKind::External(item) => {
                    // The paged rule made a link a marker; a link again, it
                    // becomes `<a>`.
                    let content = match (
                        item.content.to_packed::<LinkMarker>(),
                        component.styles.get_cloned(LinkElem::current),
                    ) {
                        (Some(marker), Some(dest)) => {
                            LinkElem::new(LinkTarget::Dest(dest), marker.body.clone())
                                .pack()
                                .spanned(marker.span())
                        }
                        _ => item.content.clone(),
                    };
                    writer
                        .embed(&content, item.locator.relayout(), component.styles)?
                        .into()
                }
                // `html.elem` MathML elements: the equation is resolved
                // for the paged target, where they show their content.
                MathKind::Cancel(_) | MathKind::Mathml(_) => return Err(Unsupported),
            })
        })?;
        // Text styles of a token (`strong`, `#text(fill: ..)`) as CSS.
        let node = match (node, &component.kind) {
            (
                Node::Element(element),
                MathKind::Glyph(_) | MathKind::Text(_) | MathKind::Number(_) | MathKind::Primes(_),
            ) => {
                let text = element.tag().as_str() == "mtext";
                let mut element = match self.base.math_css(component.styles, text) {
                    Some(css) => add_style(element, &css),
                    None => element,
                };
                // A link inside the equation (`#link(..)[$x$]` or text in it).
                let link = component.styles.get_cloned(LinkElem::current);
                if let Some(dest) = link
                    && Some(&dest) != self.link.as_ref()
                {
                    element = self.link(element, dest, props.span);
                }
                element.into()
            }
            (node, _) => node,
        };

        let node = match node {
            Node::Element(mut element) => {
                if let Some(level) = scriptlevel {
                    element = element.attr("scriptlevel", level.to_string());
                }
                if let Some(display) = displaystyle {
                    element = element.attr("displaystyle", display.to_string());
                }
                if let Some(cramped) = shift {
                    let value = if cramped { "compact" } else { "normal" };
                    element = add_style(element, &format!("math-shift: {value}"));
                }
                element.into()
            }
            node => node,
        };
        out.push(node);

        if !embellished && let Some(rspace) = props.rspace.filter(|space| !space.is_zero()) {
            out.push(space(rspace.get(), scriptlevel).into());
        }
        Ok(())
    }

    fn glyph(&mut self, glyph: &GlyphItem, props: &MathProperties, place: Place) -> Element {
        let text = glyph.text.as_str();
        // Primes and `!` have the class Normal but are postfix operators,
        // unless the class was set explicitly.
        if props.class() == MathClass::Normal && (is_prime(text) || text == "!") {
            return self.operator(text, props, place, Some(Form::Postfix), Flags::default());
        }
        let mut flags = Flags::default();
        let form = match props.class() {
            MathClass::Normal
            | MathClass::Alphabetic
            | MathClass::Special
            | MathClass::GlyphPart
            | MathClass::Space => {
                // A single letter would be made italic by the browser; Typst
                // already chose the letter's style.
                let mut mi = Element::new("mi").text(text);
                if will_auto_transform(text) {
                    mi = mi.attr("mathvariant", "normal");
                }
                return mi;
            }
            MathClass::Diacritic => Some(Form::Postfix),
            MathClass::Binary | MathClass::Relation => Some(Form::Infix),
            MathClass::Vary | MathClass::Unary => Some(Form::Prefix),
            MathClass::Punctuation => {
                flags.separator = true;
                None
            }
            MathClass::Fence => {
                flags.fence = true;
                None
            }
            MathClass::Large => {
                flags.largeop = glyph.class == MathClass::Large;
                Some(Form::Prefix)
            }
            MathClass::Opening => {
                flags.fence = true;
                Some(Form::Prefix)
            }
            MathClass::Closing => {
                flags.fence = true;
                Some(Form::Postfix)
            }
        };
        flags.stretch = Some(glyph.stretch.get());
        self.operator(text, props, place, form, flags)
    }

    /// An `<mo>` with the attributes that differ from the operator
    /// dictionary.
    fn operator(
        &mut self,
        text: &str,
        props: &MathProperties,
        place: Place,
        mut form: Option<Form>,
        flags: Flags,
    ) -> Element {
        let (mut lspace, rspace, place, limits) = self
            .embellishment
            .take()
            .map(|e| (e.lspace, e.rspace, e.place, e.limits))
            .unwrap_or((props.lspace, props.rspace, place, false));
        if props.align_form_infix {
            form = Some(Form::Infix);
            // Infix spacing is symmetric.
            lspace = rspace;
        }
        let default_form = place.form();
        let effective = form.unwrap_or(default_form);
        let info = OperatorInfo::of(text, effective, form.is_some_and(|f| f != default_form));

        let mut mo = Element::new("mo").text(text);
        if let Some(form) = form.filter(|f| *f != default_form) {
            let name = match form {
                Form::Prefix => "prefix",
                Form::Infix => "infix",
                Form::Postfix => "postfix",
            };
            mo = mo.attr("form", name);
        }
        if flags.fence != is_fence(text) {
            mo = mo.attr("fence", flags.fence.to_string());
        }
        if flags.separator != is_separator(text) {
            mo = mo.attr("separator", flags.separator.to_string());
        }
        // Browsers put spacing around a fraction slash, which their operator
        // dictionaries still list as an operator with spacing.
        let force = text == "/" && effective == Form::Infix;
        let lspace = lspace.unwrap_or(Em::zero()).get();
        if force || lspace != info.lspace {
            mo = mo.attr("lspace", em(lspace));
        }
        let rspace = rspace.unwrap_or(Em::zero()).get();
        if force || rspace != info.rspace {
            mo = mo.attr("rspace", em(rspace));
        }
        if flags.largeop != info.properties.contains(Properties::LARGEOP) {
            mo = mo.attr("largeop", flags.largeop.to_string());
        }
        // In compact style browsers move limits to the side.
        if limits && !self.style.display && info.properties.contains(Properties::MOVABLELIMITS) {
            mo = mo.attr("movablelimits", "false");
        }

        let mut chars = text.chars();
        let axis = match (chars.next(), chars.next()) {
            (Some(c), None) if is_stretch_axis_inline(c) => Axis::X,
            _ => Axis::Y,
        };
        let explicit = flags
            .stretch
            .is_some_and(|stretch| stretch.is_explicit(axis));
        if explicit != info.properties.contains(Properties::STRETCHY) {
            mo = mo.attr("stretchy", explicit.to_string());
        }
        if explicit {
            if axis == Axis::Y && !info.properties.contains(Properties::SYMMETRIC) {
                mo = mo.attr("symmetric", "true");
            }
            if let Some(target) = flags
                .stretch
                .and_then(|stretch| stretch.resolve_requested(axis))
            {
                let mut size = String::new();
                if !target.rel.is_zero() {
                    let _ = write!(size, "{}%", number(target.rel.get() * 100.0));
                }
                if !target.abs.is_zero() {
                    if !size.is_empty() {
                        size = format!("calc({size} + {})", length(target.abs));
                    } else {
                        size = length(target.abs);
                    }
                }
                if !size.is_empty() {
                    mo = mo.attr("minsize", size);
                }
            }
        }
        mo
    }

    fn fraction(&mut self, fraction: &FractionItem<'_>) -> Written<Element> {
        let numerator = self.with_style(self.style.auto_add().compact(), |w| {
            w.node(&fraction.numerator)
        })?;
        let denominator = self.with_style(self.style.auto_add().compact().cramped(), |w| {
            w.node(&fraction.denominator)
        })?;
        let mut frac = Element::new("mfrac").child(numerator).child(denominator);
        if !fraction.line {
            frac = frac.attr("linethickness", "0");
        }
        Ok(frac)
    }

    fn radical(&mut self, radical: &RadicalItem<'_>) -> Written<Element> {
        let radicand =
            self.with_style(self.style.cramped(), |w| w.nodes(&radical.radicand, None))?;
        Ok(match &radical.index {
            None => Element::new("msqrt").children(radicand),
            Some(index) => {
                let index =
                    self.with_style(self.style.add(2).compact().cramped(), |w| w.node(index))?;
                Element::new("mroot").child(row(radicand)).child(index)
            }
        })
    }

    fn accent(&mut self, accent: &AccentItem<'_>) -> Written<Element> {
        let (tag, attr, style) = match accent.position {
            Position::Below => ("munder", "accentunder", self.style),
            Position::Above => ("mover", "accent", self.style.cramped()),
        };
        let base = self.with_style(style, |w| w.node(&accent.base))?;
        let mark = self.lone(&accent.accent)?;
        Ok(Element::new(tag).attr(attr, "true").child(base).child(mark))
    }

    fn scripts(&mut self, scripts: &ScriptsItem<'_>) -> Written<Node> {
        let mut base = self.node(&scripts.base)?;
        let sup = self.style.add(1).compact();
        let sub = sup.cramped();
        let mut attach = |item: &Option<MathItem<'_>>, style: Style| -> Written<Option<Node>> {
            item.as_ref()
                .map(|item| self.with_style(style, |w| w.lone(item)))
                .transpose()
        };
        let top = attach(&scripts.top, sup)?;
        let top_right = attach(&scripts.top_right, sup)?;
        let top_left = attach(&scripts.top_left, sup)?;
        let bottom = attach(&scripts.bottom, sub)?;
        let bottom_right = attach(&scripts.bottom_right, sub)?;
        let bottom_left = attach(&scripts.bottom_left, sub)?;

        let side = match (top_left, top_right, bottom_left, bottom_right) {
            (None, None, None, None) => None,
            (None, None, None, Some(br)) => Some(("msub", vec![br])),
            (None, Some(tr), None, None) => Some(("msup", vec![tr])),
            (None, Some(tr), None, Some(br)) => Some(("msubsup", vec![br, tr])),
            (tl, tr, bl, br) => {
                let or_empty =
                    |node: Option<Node>| node.unwrap_or_else(|| Element::new("mrow").into());
                Some((
                    "mmultiscripts",
                    vec![
                        or_empty(br),
                        or_empty(tr),
                        Element::new("mprescripts").into(),
                        or_empty(bl),
                        or_empty(tl),
                    ],
                ))
            }
        };
        if let Some((tag, rest)) = side {
            base = Element::new(tag).child(base).children(rest).into();
        }
        let limits = match (top, bottom) {
            (None, None) => None,
            (Some(t), None) => Some(("mover", vec![t])),
            (None, Some(b)) => Some(("munder", vec![b])),
            (Some(t), Some(b)) => Some(("munderover", vec![b, t])),
        };
        if let Some((tag, rest)) = limits {
            base = Element::new(tag).child(base).children(rest).into();
        }
        Ok(base)
    }

    fn fenced(&mut self, fenced: &FencedItem<'_>) -> Written<Element> {
        let mut children = Vec::new();
        if let Some(open) = &fenced.open {
            children.push(row(self.nodes(open, Some(Form::Prefix))?));
        }
        children.push(self.node(&fenced.body)?);
        if let Some(close) = &fenced.close {
            children.push(row(self.nodes(close, Some(Form::Postfix))?));
        }
        // Always an `<mrow>`: browsers would otherwise stretch the
        // delimiters to the wrong height in some places.
        Ok(Element::new("mrow").children(children))
    }

    /// A multiline equation: one table row per line, columns at `&`
    /// (alternately aligned right and left).
    fn multiline(&mut self, multiline: &MultilineItem<'_>) -> Written<Element> {
        let aligned = multiline.rows.first().is_some_and(|row| row.len() > 1);
        let count = multiline.rows.len();
        let mut rows = Vec::new();
        for (r, cells) in multiline.rows.iter().enumerate() {
            let mut tr = Element::new("mtr");
            for (c, cell) in cells.iter().enumerate() {
                let mut css = String::new();
                if r + 1 < count {
                    let _ = write!(css, "padding-bottom: {ROW_GAP}");
                }
                let side = if aligned {
                    Some(if c % 2 == 0 { Side::End } else { Side::Start })
                } else if !self.style.display {
                    Some(Side::Start)
                } else {
                    None
                };
                if let Some(side) = side {
                    css.push_str(side.css());
                }
                let css = css.trim_start_matches("; ");
                let nodes = self.nodes(cell, None)?;
                let mut td = Element::new("mtd").children(nodes);
                if !css.is_empty() {
                    td = td.attr("style", css);
                }
                tr = tr.child(td);
            }
            rows.push(tr.into());
        }
        Ok(Element::new("mtable")
            .attr("class", "typeset-lines")
            .children(rows))
    }

    /// A matrix, vector or `cases`. The gaps between cells are Typst's
    /// (`mat(gap: ..)`); the browser's own cell padding is replaced.
    fn table(&mut self, table: &TableItem<'_>, styles: StyleChain<'_>) -> Written<Element> {
        let first = table.cells.first();
        let columns = first.map_or(0, |row| row.len());
        let sub_columns = first.is_some_and(|row| row.iter().any(|cell| cell.len() > 1));
        let align = match (table.alternator, table.align) {
            // `cases`.
            (LeftRightAlternator::None, _) if columns == 1 => Some(Side::Start),
            (LeftRightAlternator::Right, _) if columns == 1 && sub_columns => None,
            (_, FixedAlignment::Start) => Some(Side::Start),
            (_, FixedAlignment::End) => Some(Side::End),
            (_, FixedAlignment::Center) => None,
        };
        let size = styles.resolve(TextElem::size);
        let half = |gap: typst_library::layout::Rel<typst_library::layout::Abs>| {
            if size.is_zero() {
                0.0
            } else {
                gap.abs / size / 2.0
            }
        };
        let (column_gap, row_gap) = (half(table.gap.x), half(table.gap.y));
        let row_count = table.cells.len();
        let style = self.style.auto_add().compact().cramped();
        let mut rows = Vec::new();
        for (r, cells) in table.cells.iter().enumerate() {
            let parts: Vec<(usize, usize, &MathItem<'_>)> = cells
                .iter()
                .flat_map(|cell| {
                    let count = cell.len();
                    cell.iter()
                        .enumerate()
                        .map(move |(i, part)| (i, count, part))
                })
                .collect();
            let last = parts.len().saturating_sub(1);
            let mut tr = Element::new("mtr");
            for (c, (i, count, part)) in parts.into_iter().enumerate() {
                // Parts of one cell split by `&` alternate right and left
                // and touch each other.
                let alternate = count > 1 && matches!(table.alternator, LeftRightAlternator::Right);
                let side = if alternate {
                    Some(if i % 2 == 0 { Side::End } else { Side::Start })
                } else {
                    align
                };
                let left = if c == 0 || (alternate && i > 0) {
                    0.0
                } else {
                    column_gap
                };
                let right = if c == last || (alternate && i + 1 < count) {
                    0.0
                } else {
                    column_gap
                };
                let top = if r == 0 { 0.0 } else { row_gap };
                let bottom = if r + 1 == row_count { 0.0 } else { row_gap };
                let mut css = format!(
                    "padding: {} {} {} {}",
                    em(top),
                    em(right),
                    em(bottom),
                    em(left)
                );
                if let Some(side) = side {
                    css.push_str(side.css());
                }
                let nodes = self.with_style(style, |w| w.nodes(part, None))?;
                tr = tr.child(Element::new("mtd").attr("style", css).children(nodes));
            }
            rows.push(tr.into());
        }
        Ok(Element::new("mtable").children(rows))
    }
}

/// How a cell is aligned.
#[derive(Clone, Copy)]
enum Side {
    Start,
    End,
}

impl Side {
    /// `justify-items` is the MathML Core way; `text-align` is for browsers
    /// that do not support it in tables yet.
    fn css(self) -> &'static str {
        match self {
            Self::Start => "; justify-items: start; text-align: left",
            Self::End => "; justify-items: end; text-align: right",
        }
    }
}

/// How an operator differs from a plain one.
#[derive(Default, Clone, Copy)]
struct Flags {
    fence: bool,
    separator: bool,
    largeop: bool,
    stretch: Option<Stretch>,
}

/// One node: several are wrapped in an `<mrow>`.
fn row(mut nodes: Vec<Node>) -> Node {
    if nodes.len() == 1 {
        nodes.pop().expect("one node")
    } else {
        Element::new("mrow").children(nodes).into()
    }
}

/// `element` without the attributes `names`.
fn without(element: &Element, names: &[&str]) -> Element {
    let mut copy = Element::with_tag(element.tag().clone());
    for (name, value) in element.attrs() {
        if !names.contains(&name.as_str()) {
            copy.set_attr(name.clone(), value.clone());
        }
    }
    copy.children(element.child_nodes().to_vec())
}

/// Adds a CSS declaration to `element`'s `style` attribute.
fn add_style(element: Element, declaration: &str) -> Element {
    let style = match element.get_attr("style") {
        Some(style) => format!("{style}; {declaration}"),
        None => declaration.to_owned(),
    };
    let mut element = without(&element, &["style"]);
    element = element.attr("style", style);
    element
}

/// An `<mspace>` of `width` em.
fn space(width: f64, scriptlevel: Option<u32>) -> Element {
    let mut space = Element::new("mspace").attr("width", em(width));
    if let Some(level) = scriptlevel {
        space = space.attr("scriptlevel", level.to_string());
    }
    space
}

fn em(value: f64) -> String {
    format!("{}em", number(value))
}

/// A Typst length in CSS: `0.5em`, `2pt`, or `calc(0.5em + 2pt)`.
fn length(length: Length) -> String {
    let relative = (!length.em.is_zero()).then(|| em(length.em.get()));
    let fixed = (!length.abs.is_zero()).then(|| format!("{}pt", number(length.abs.to_pt())));
    match (relative, fixed) {
        (Some(relative), Some(fixed)) => format!("calc({relative} + {fixed})"),
        (Some(value), None) | (None, Some(value)) => value,
        (None, None) => "0em".into(),
    }
}

/// A number with at most four decimals and no trailing zeros.
fn number(value: f64) -> String {
    let rounded = (value * 10_000.0).round() / 10_000.0;
    let text = format!("{rounded:.4}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".into()
    } else {
        text.into()
    }
}

/// Whether the text is one of the Unicode prime characters.
fn is_prime(text: &str) -> bool {
    let mut chars = text.chars();
    matches!(
        (chars.next(), chars.next()),
        (Some('′' | '″' | '‴' | '⁗'), None)
    )
}

/// Whether MathML Core treats `item` as an embellished operator: an
/// operator, possibly with scripts, an accent or as a fraction's numerator.
fn is_embellished_operator(item: &MathItem<'_>) -> bool {
    let MathItem::Component(component) = item else {
        return false;
    };
    match &component.kind {
        MathKind::Glyph(_) => !matches!(
            component.props.class(),
            MathClass::Normal
                | MathClass::Alphabetic
                | MathClass::Special
                | MathClass::GlyphPart
                | MathClass::Space
        ),
        MathKind::Text(_) => component.props.class() == MathClass::Large,
        MathKind::Scripts(scripts) => is_embellished_operator(&scripts.base),
        MathKind::Accent(accent) => is_embellished_operator(&accent.base),
        MathKind::Fraction(fraction) => is_embellished_operator(&fraction.numerator),
        MathKind::Group(group) => {
            let mut items = group
                .items
                .iter()
                .filter(|item| !item.is_ignorant() && !is_space_like(item));
            items.next().is_some_and(is_embellished_operator) && items.next().is_none()
        }
        _ => false,
    }
}

/// Whether MathML Core treats `item` as space-like.
fn is_space_like(item: &MathItem<'_>) -> bool {
    match item {
        MathItem::Spacing(..) | MathItem::Space => true,
        MathItem::Component(component) => match &component.kind {
            MathKind::Text(_) => component.props.class() != MathClass::Large,
            MathKind::Group(group) => group
                .items
                .iter()
                .filter(|item| !item.is_ignorant())
                .all(is_space_like),
            _ => false,
        },
        MathItem::Tag(_) => false,
    }
}

/// Whether an embellished operator has limits (top or bottom attachments)
/// somewhere.
fn has_limits(item: &MathItem<'_>) -> bool {
    let MathItem::Component(component) = item else {
        return false;
    };
    match &component.kind {
        MathKind::Scripts(scripts) => {
            scripts.top.is_some() || scripts.bottom.is_some() || has_limits(&scripts.base)
        }
        MathKind::Accent(accent) => has_limits(&accent.base),
        MathKind::Fraction(fraction) => has_limits(&fraction.numerator),
        MathKind::Group(group) => group.items.iter().any(has_limits),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::number;

    #[test]
    fn numbers_are_short() {
        assert_eq!(number(0.2222222), "0.2222");
        assert_eq!(number(0.5), "0.5");
        assert_eq!(number(2.0), "2");
        assert_eq!(number(-0.00001), "0");
    }
}
