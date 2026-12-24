//! What an SVG may cost before blik draws it (D-447).
//!
//! usvg stops at a million elements and has no other limit, and a few hundred bytes can ask for far
//! more: a marker is copied once per corner of a line, `<use>` copies what it names, a pattern is
//! painted into a picture of its own at the size it declares, a half-transparent group gets a layer.
//! blik counts all of it twice: in the text, before usvg copies anything ([`parse`]), and in the tree,
//! before resvg makes a layer ([`check_layers`]). Both limits follow `[perf] decode_max_mb`.
//!
//! The counts are upper bounds from measurements on usvg 0.44: about 75 bytes for a node of the text,
//! 70 for an attribute, 4 for each character of a drawn path, 27 while the path is read.

use crate::DecodeError;
use resvg::usvg::{self, roxmltree};
use std::collections::HashMap;

const MIB: u64 = 1024 * 1024;

/// The most a picture's layers and patterns may add up to, one after the other, in pixels: about 20 s of
/// painting.
const MOST_PAINTED: u64 = 4_000_000_000;

/// How deep usvg follows elements inside elements.
const DEEPEST: u32 = 1024;

/// What one drawn element counts as, in characters of path.
const ELEMENT: u64 = 50;

/// What the text may hold, for a picture that may take `decode_max_mb`.
pub(crate) struct Limits {
    pub text: usize,
    nodes: u32,
    attributes: usize,
    /// Characters of path, and [`ELEMENT`] an element, once every copy is made.
    pub drawn: u64,
}

impl Limits {
    pub fn new(max_mb: usize) -> Self {
        Limits {
            text: (max_mb / 32).max(1).saturating_mul(1024 * 1024),
            nodes: u32::try_from(max_mb.saturating_mul(1500))
                .map_or(3_000_000, |n| n.min(3_000_000)),
            attributes: max_mb.saturating_mul(4096),
            drawn: (max_mb as u64).saturating_mul(64 * 1024),
        }
    }
}

fn bad(what: &str) -> DecodeError {
    DecodeError::Format(format!("svg: {what}"))
}

/// The text read as XML, and what drawing it costs (see [`Limits::drawn`]). Refused when either is past
/// its limit.
pub(crate) fn parse<'a>(
    text: &'a str,
    limits: &Limits,
) -> Result<(roxmltree::Document<'a>, u64), DecodeError> {
    if text.len() > limits.text {
        return Err(bad(&format!(
            "the text is more than {} MB",
            limits.text as u64 / MIB
        )));
    }
    let count = |c: u8| text.bytes().filter(|b| *b == c).count();
    if count(b'=') > limits.attributes {
        return Err(bad("too many attributes"));
    }
    // roxmltree makes room for two nodes a `<` before it reads one
    if count(b'<') > limits.nodes as usize {
        return Err(bad("too many elements"));
    }
    if entities(text) > limits.text as u64 {
        return Err(bad("its entities unfold to too much text"));
    }
    let how = roxmltree::ParsingOptions {
        allow_dtd: true,
        nodes_limit: limits.nodes,
    };
    let doc =
        roxmltree::Document::parse_with_options(text, how).map_err(|e| bad(&e.to_string()))?;
    let drawn = Scales::new(&doc).weigh(doc.root_element(), 0);
    if drawn > limits.drawn {
        return Err(bad("its copies (use, marker, pattern) add up to too much"));
    }
    Ok((doc, drawn))
}

/// The most text the entities of a DOCTYPE can unfold to: roxmltree follows any number of references,
/// and 255 more inside each.
fn entities(text: &str) -> u64 {
    let mut longest = 0;
    let mut nested = false;
    for part in text.split("<!ENTITY").skip(1) {
        let is_quote = |c: &char| matches!(c, '"' | '\'');
        let value = part.chars().find(is_quote).and_then(|quote| {
            let (_, rest) = part.split_once(quote)?;
            rest.split(quote).next()
        });
        let value = value.unwrap_or_default();
        longest = longest.max(value.len() as u64);
        nested |= named_references(value) > 0;
    }
    if longest == 0 {
        return 0;
    }
    named_references(text)
        .saturating_mul(longest)
        .saturating_mul(if nested { 256 } else { 1 })
}

/// `&name;` in `text`, without XML's own five and the characters by number.
fn named_references(text: &str) -> u64 {
    let own = ["#", "amp;", "lt;", "gt;", "quot;", "apos;"];
    let mut n = 0;
    for part in text.split('&').skip(1) {
        n += u64::from(!own.iter().any(|o| part.starts_with(o)));
    }
    n
}

/// Every `url(#id)` in `value` with the property before it (`fill:url(#a);marker-mid:url(#b)`), or
/// `name` when there is none: the value of an attribute.
fn urls<'v>(name: &'v str, value: &'v str) -> Vec<(&'v str, &'v str)> {
    let mut found = Vec::new();
    let mut parts = value.split("url(");
    let mut before = parts.next().unwrap_or_default();
    for part in parts {
        let declared = before.rsplit([';', '{']).next().unwrap_or_default();
        let property = declared.split_once(':').map_or(name, |(p, _)| p.trim());
        let id = part.trim_start_matches([' ', '"', '\'']);
        if let Some(id) = id.strip_prefix('#') {
            let id = id.split([')', '"', '\'']).next().unwrap_or_default();
            found.push((property, id.trim()));
        }
        before = part;
    }
    found
}

/// A property that goes on from a group to everything in it.
fn is_inherited(property: &str) -> bool {
    matches!(property, "fill" | "stroke") || property.starts_with("marker")
}

/// Painted at every corner of a line, not once.
fn at_every_corner(property: &str) -> bool {
    matches!(property, "marker" | "marker-mid")
}

type Node<'a, 'i> = roxmltree::Node<'a, 'i>;

/// Weighs elements with everything usvg copies for them.
struct Scales<'a, 'i> {
    ids: HashMap<&'a str, Node<'a, 'i>>,
    /// Targets of a style sheet or of a group: any shape may draw them. True: at every corner.
    anywhere: Vec<(bool, Node<'a, 'i>)>,
    /// Zero while the element is being weighed: one that names itself is not drawn by usvg either.
    known: HashMap<roxmltree::NodeId, u64>,
}

impl<'a, 'i> Scales<'a, 'i> {
    fn new(doc: &'a roxmltree::Document<'i>) -> Self {
        let mut s = Scales {
            ids: HashMap::new(),
            anywhere: Vec::new(),
            known: HashMap::new(),
        };
        let elements = || doc.descendants().filter(Node::is_element);
        for n in elements() {
            if let Some(id) = n.attribute("id") {
                s.ids.entry(id).or_insert(n);
            }
        }
        for n in elements() {
            let text = if n.tag_name().name() == "style" {
                n.text().unwrap_or_default()
            } else {
                ""
            };
            let sheet = urls("", text);
            let group = own_urls(n).into_iter().filter(|_| n.has_children());
            let group = group.filter(|(p, _)| is_inherited(p));
            for (property, id) in sheet.into_iter().chain(group) {
                if let Some(target) = s.copied(id) {
                    s.anywhere.push((at_every_corner(property), target));
                }
            }
        }
        s
    }

    /// The element `id` when usvg makes a copy of it for each use. A gradient is never copied; a clip
    /// path only when it is sized by what it clips.
    fn copied(&self, id: &str) -> Option<Node<'a, 'i>> {
        let n = *self.ids.get(id)?;
        match n.tag_name().name() {
            "marker" | "pattern" | "mask" | "filter" => Some(n),
            "clipPath" => (n.attribute("clipPathUnits") == Some("objectBoundingBox")).then_some(n),
            _ => None,
        }
    }

    fn weigh(&mut self, n: Node<'a, 'i>, depth: u32) -> u64 {
        if depth > DEEPEST {
            return 0; // usvg refuses the file for it
        }
        if let Some(known) = self.known.get(&n.id()) {
            return *known;
        }
        self.known.insert(n.id(), 0);
        let name = n.tag_name().name();
        let line = n.attribute("d").or_else(|| n.attribute("points"));
        let line = line.map_or(0, |d| d.len() as u64);
        // the shortest corner is two characters: `h1`
        let corners = line / 2 + 2;
        let mut sum = ELEMENT + line;
        for (property, id) in own_urls(n) {
            if let Some(target) = self.copied(id) {
                let times = if at_every_corner(property) {
                    corners
                } else {
                    1
                };
                sum = sum.saturating_add(self.weigh(target, depth + 1).saturating_mul(times));
            }
        }
        if is_shape(name) && !self.anywhere.is_empty() {
            sum = sum.saturating_add(self.weigh_anywhere(corners, depth));
        }
        if matches!(name, "use" | "pattern" | "feImage" | "filter") {
            if let Some(target) = href(n).and_then(|id| self.ids.get(id).copied()) {
                sum = sum.saturating_add(self.weigh(target, depth + 1));
            }
        }
        for child in n.children().filter(Node::is_element) {
            sum = sum.saturating_add(self.weigh(child, depth + 1));
        }
        self.known.insert(n.id(), sum);
        sum
    }

    /// What a style sheet or a group may add to one shape: the heaviest target at every corner, the
    /// heaviest other one for each of the six properties that can name one.
    fn weigh_anywhere(&mut self, corners: u64, depth: u32) -> u64 {
        let (mut every, mut once) = (0, 0);
        for i in 0..self.anywhere.len() {
            let (corner, target) = self.anywhere[i];
            let w = self.weigh(target, depth + 1);
            let most = if corner { &mut every } else { &mut once };
            *most = w.max(*most);
        }
        every
            .saturating_mul(corners)
            .saturating_add(once.saturating_mul(6))
    }
}

fn is_shape(name: &str) -> bool {
    matches!(
        name,
        "path" | "line" | "polyline" | "polygon" | "rect" | "circle" | "ellipse"
    )
}

fn own_urls<'a>(n: Node<'a, '_>) -> Vec<(&'a str, &'a str)> {
    let with = n.attributes().filter(|a| a.value().contains("url("));
    with.flat_map(|a| urls(a.name(), a.value())).collect()
}

fn href<'a>(n: Node<'a, '_>) -> Option<&'a str> {
    let link = n
        .attribute(("http://www.w3.org/1999/xlink", "href"))
        .or_else(|| n.attribute("href"))?;
    link.trim().strip_prefix('#')
}

/// The layers and patterns resvg will paint `tree` with, refused when those alive at one time are more
/// than `max_mb`, or all together more than [`MOST_PAINTED`]. An allocation that fails inside resvg ends
/// the whole program, so it is counted first.
pub(crate) fn check_layers(
    tree: &usvg::Tree,
    canvas: (u32, u32),
    scale: f32,
    max_mb: usize,
) -> Result<(), DecodeError> {
    let mut layers = Layers {
        canvas: (canvas.0 as f32, canvas.1 as f32),
        most: 0,
        painted: 0,
    };
    let ts = usvg::Transform::from_scale(scale, scale);
    layers.group(tree.root(), ts, 0);
    if layers.most.saturating_mul(4) > (max_mb as u64).saturating_mul(MIB) {
        return Err(bad(&format!(
            "its patterns and layers need {} MB at once, more than {max_mb}",
            layers.most / (MIB / 4)
        )));
    }
    if layers.painted > MOST_PAINTED {
        return Err(bad("its patterns and layers are too many to paint"));
    }
    Ok(())
}

struct Layers {
    canvas: (f32, f32),
    /// The most pixels alive at one time.
    most: u64,
    painted: u64,
}

impl Layers {
    /// `held` pixels are alive while this group is painted.
    fn group(&mut self, group: &usvg::Group, ts: usvg::Transform, held: u64) {
        for node in group.children() {
            match node {
                usvg::Node::Group(g) => {
                    let ts = ts.pre_concat(g.transform());
                    let layer = if g.should_isolate() {
                        self.layer(g, ts)
                    } else {
                        0
                    };
                    let held = self.hold(held, layer);
                    self.group(g, ts, held);
                    if let Some(m) = g.mask() {
                        self.mask(m, ts, layer, held);
                    }
                    let mut clip = g.clip_path();
                    let mut clips = held;
                    while let Some(c) = clip {
                        clips = self.hold(clips, layer);
                        clip = c.clip_path();
                    }
                }
                usvg::Node::Path(p) => {
                    let fill = p.fill().map(usvg::Fill::paint);
                    let stroke = p.stroke().map(usvg::Stroke::paint);
                    for paint in [fill, stroke].into_iter().flatten() {
                        if let usvg::Paint::Pattern(pattern) = paint {
                            self.pattern(pattern, ts, held);
                        }
                    }
                }
                usvg::Node::Image(image) => {
                    if let usvg::ImageKind::SVG(tree) = image.kind() {
                        let layer = self.pixels(self.canvas.0, self.canvas.1);
                        let held = self.hold(held, layer);
                        self.group(tree.root(), ts, held);
                    }
                }
                usvg::Node::Text(_) => {}
            }
        }
    }

    fn mask(&mut self, mask: &usvg::Mask, ts: usvg::Transform, layer: u64, held: u64) {
        let held = self.hold(held, layer);
        self.group(mask.root(), ts, held);
        if let Some(m) = mask.mask() {
            self.mask(m, ts, layer, held);
        }
    }

    /// A pattern is painted into a picture of its own, at its declared size times the scale, whatever
    /// of it shows.
    fn pattern(&mut self, pattern: &usvg::Pattern, ts: usvg::Transform, held: u64) {
        let (sx, sy) = ts.pre_concat(pattern.transform()).get_scale();
        let r = pattern.rect();
        let px = (f64::from(r.width() * sx) * f64::from(r.height() * sy)).ceil() as u64;
        let held = self.hold(held, px);
        self.group(pattern.root(), usvg::Transform::from_scale(sx, sy), held);
    }

    /// The pixels of a group's own layer; resvg cuts one at five times the canvas each way. A filter
    /// paints as large a picture for each of its steps.
    fn layer(&mut self, g: &usvg::Group, ts: usvg::Transform) -> u64 {
        let Some(b) = g.layer_bounding_box().transform(ts) else {
            return 0;
        };
        let px = self.pixels(b.width() + 4.0, b.height() + 4.0);
        let steps: usize = g.filters().iter().map(|f| f.primitives().len()).sum();
        self.painted = self.painted.saturating_add(px.saturating_mul(steps as u64));
        if steps > 0 {
            px.saturating_mul(3)
        } else {
            px
        }
    }

    fn pixels(&self, w: f32, h: f32) -> u64 {
        let (w, h) = (w.min(self.canvas.0 * 5.0), h.min(self.canvas.1 * 5.0));
        (f64::from(w) * f64::from(h)).ceil() as u64
    }

    fn hold(&mut self, held: u64, px: u64) -> u64 {
        let held = held.saturating_add(px);
        self.most = self.most.max(held);
        self.painted = self.painted.saturating_add(px);
        held
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn svg(inside: &str) -> String {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="64" height="64">{inside}</svg>"#
        )
    }

    fn cost(inside: &str) -> u64 {
        parse(&svg(inside), &Limits::new(2048)).unwrap().1
    }

    fn refused(text: &str, max_mb: usize) -> String {
        parse(text, &Limits::new(max_mb)).unwrap_err().to_string()
    }

    /// What `decode_svg` does with the file, without painting it.
    fn layers(inside: &str, max_mb: usize) -> Result<(), DecodeError> {
        let tree = usvg::Tree::from_str(&svg(inside), &usvg::Options::default()).unwrap();
        check_layers(&tree, (64, 64), 1.0, max_mb)
    }

    /// auditer 079baba7: the text's own size, its elements and its attributes, a plain SVG's as well.
    #[test]
    fn the_text_of_an_svg_has_limits() {
        let long = svg(&" ".repeat(1024 * 1024));
        assert!(refused(&long, 1).contains("more than 1 MB"));
        assert!(parse(&long, &Limits::new(64)).is_ok());
        assert!(refused(&svg(&"<g/>".repeat(2000)), 1).contains("too many elements"));
        // 60 MB of `<` made roxmltree ask for 4.7 GB before it read one element
        assert!(refused(&"<".repeat(3_000_001), 2048).contains("too many elements"));
        assert!(refused(&svg(&"<g a=\"\" b=\"\"/>".repeat(2100)), 1).contains("attributes"));
    }

    #[test]
    fn entities_unfold_up_to_a_limit() {
        let with = |entity: &str, inside: &str| {
            format!("<!DOCTYPE svg [<!ENTITY a \"{entity}\">]>{}", svg(inside))
        };
        // an Illustrator file: a short entity named a few times
        let own = with(
            "http://ns.example/",
            "<g x=\"&a;\"/><desc>&amp;&#10;&lt;</desc>",
        );
        assert_eq!(entities(&own), 18);
        assert!(parse(&own, &Limits::new(1)).is_ok());
        let bomb = with(
            &"x".repeat(10_000),
            &format!("<desc>{}</desc>", "&a;".repeat(200)),
        );
        assert!(refused(&bomb, 1).contains("entities"));
        assert_eq!(
            entities("<!DOCTYPE s [<!ENTITY a '&b;'><!ENTITY b 'yy'>]>&a;"),
            2 * 3 * 256
        );
    }

    /// usvg copies a marker for each corner of a line, and what a `use` names for each `use`.
    #[test]
    fn copies_are_counted_before_they_are_made() {
        let line = "h1v1".repeat(50);
        let arrow = format!("<marker id=\"m\"><path d=\"{line}\"/></marker>");
        let with = |property: &str| cost(&format!("{arrow}<path {property} d=\"{line}\"/>"));
        let plain = with("");
        let marker = 2 * ELEMENT + 200;
        assert_eq!(with("marker-end=\"url(#m)\"") - plain, marker);
        for every in [
            "marker-mid=\"url(#m)\"",
            "marker=\"url('#m')\"",
            "style=\"fill:red; marker-mid : url(#m)\"",
        ] {
            assert_eq!(with(every) - plain, 102 * marker, "{every}");
        }
        // named by a style sheet, or by the group around the line
        let sheet = "<style>.a{fill:red} path{marker-mid:url(#m)}</style>";
        assert!(cost(&format!("{sheet}{arrow}<path d=\"{line}\"/>")) > 102 * marker);
        let group = format!("{arrow}<g marker-mid=\"url(#m)\"><path d=\"{line}\"/></g>");
        assert!(cost(&group) > 102 * marker);
        // a chain of uses doubles at each step
        let mut chain = "<g id=\"u0\"><rect/></g>".to_string();
        for i in 1..40 {
            let u = format!("<use xlink:href=\"#u{}\"/>", i - 1);
            chain += &format!("<g id=\"u{i}\">{u}{u}</g>");
        }
        assert!(refused(&svg(&chain), 2048).contains("copies"));
        // an element that names itself is no endless loop
        assert!(cost("<g id=\"x\"><use href=\"#x\"/></g>") < 10 * ELEMENT);
    }

    /// Gradients are shared, never copied: a chart with a thousand of them stays cheap.
    #[test]
    fn a_gradient_costs_nothing_for_each_use() {
        let gradient = "<linearGradient id=\"g\"><stop/><stop/></linearGradient>";
        let shapes = "<rect fill=\"url(#g)\"/>".repeat(100);
        assert_eq!(
            cost(&format!("{gradient}{shapes}")),
            ELEMENT * (1 + 3 + 100)
        );
    }

    /// A pattern is painted at its declared size: 200,000 x 200,000 pixels asked for 160 GB and ended
    /// the program.
    #[test]
    fn a_pattern_and_its_layers_have_a_ceiling() {
        let pattern = |side: u32| {
            format!(
                "<pattern id=\"p\" width=\"{side}\" height=\"{side}\" patternUnits=\"userSpaceOnUse\"><rect width=\"9\" height=\"9\" fill=\"red\"/></pattern><rect width=\"64\" height=\"64\" fill=\"url(#p)\"/>"
            )
        };
        assert!(layers(&pattern(500), 1).is_ok());
        assert!(layers(&pattern(600), 1).is_err());
        assert!(layers(&pattern(200_000), 2048).is_err());
        let nested = |n: usize| {
            let (open, close) = ("<g opacity=\".5\">".repeat(n), "</g>".repeat(n));
            format!("{open}<rect width=\"64\" height=\"64\" fill=\"red\"/>{close}")
        };
        // a layer is 68 x 68: 56 of them are 1 MB
        assert!(layers(&nested(50), 1).is_ok());
        assert!(layers(&nested(60), 1).is_err());
    }
}
