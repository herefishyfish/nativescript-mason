//! W3C CSS stylesheet parser built on `cssparser = 0.36`.
//!
//! Handles style rules, CSS Nesting (`&`), Media Queries Level 4 (`@media`),
//! Cascade Level 5 layers (`@layer` statements, named/dot-nested/anonymous blocks),
//! `@supports`, `@keyframes`, `@font-face`, declarations with `!important`, and
//! `--*` custom properties.

use crate::layer::{anon_segment, parse_layer_prelude, LayerPath, LayerPrelude};
use crate::media::{parse_media_query_list, MediaQueryList};
use crate::selector::{
    parse_selector_list_from_parser, Combinator, ComplexSelector, CompoundSelector, SimpleSelector,
    Specificity,
};
use cssparser::{
    AtRuleParser, CowRcStr, DeclarationParser, ParseError, Parser, ParserInput, ParserState,
    QualifiedRuleParser, RuleBodyItemParser, RuleBodyParser, StyleSheetParser, Token,
};

/// A single parsed CSS declaration (`property: raw_value [!important]`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Declaration {
    pub property: String,
    pub value: String,
    pub important: bool,
    pub is_custom: bool,
}

/// A parsed CSS style rule (selector list + declarations + media conditions + cascade layer path).
#[derive(Debug, Clone, PartialEq)]
pub struct StyleRule {
    pub selectors: Vec<ComplexSelector>,
    pub declarations: Vec<Declaration>,
    pub media: Vec<MediaQueryList>,
    /// Cascade Level 5 layer path (empty = unlayered).
    pub layer: LayerPath,
}

/// One stop inside `@keyframes` (e.g. `0%`, `50%`, `100%`).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct KeyframeStop {
    pub offset: f32,
    pub declarations: Vec<Declaration>,
}

/// Parsed `@keyframes <name>` rule.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct KeyframesRule {
    pub name: String,
    pub stops: Vec<KeyframeStop>,
}

/// Parsed `@font-face` rule.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct FontFaceRule {
    pub font_family: String,
    pub src: String,
    pub font_weight: Option<String>,
    pub font_style: Option<String>,
}

/// Complete parsed stylesheet.
#[derive(Debug, Clone, Default)]
pub struct Stylesheet {
    pub rules: Vec<StyleRule>,
    /// Layer paths declared in exact encounter order (statements & blocks).
    pub layer_decls: Vec<LayerPath>,
    pub keyframes: Vec<KeyframesRule>,
    pub font_faces: Vec<FontFaceRule>,
    /// Number of rules skipped due to unparseable syntax.
    pub parse_errors: usize,
}

/// Parse a complete CSS stylesheet string (never panics on malformed input).
pub fn parse_stylesheet(css: &str) -> Stylesheet {
    let mut sheet = Stylesheet::default();
    let mut input = ParserInput::new(css);
    let mut parser = Parser::new(&mut input);
    let mut anon_counter = 0usize;
    let mut rule_parser = TopLevelParser {
        media: Vec::new(),
        layer_prefix: Vec::new(),
        anon_counter: &mut anon_counter,
    };
    let iter = StyleSheetParser::new(&mut parser, &mut rule_parser);
    for item in iter {
        match item {
            Ok(ParsedItem::Rules(rules)) => sheet.rules.extend(rules),
            Ok(ParsedItem::LayerDecls(decls)) => sheet.layer_decls.extend(decls),
            Ok(ParsedItem::Keyframes(kf)) => sheet.keyframes.push(kf),
            Ok(ParsedItem::FontFace(ff)) => sheet.font_faces.push(ff),
            Ok(ParsedItem::Bundle {
                rules,
                layer_decls,
                keyframes,
                font_faces,
            }) => {
                sheet.rules.extend(rules);
                sheet.layer_decls.extend(layer_decls);
                sheet.keyframes.extend(keyframes);
                sheet.font_faces.extend(font_faces);
            }
            Ok(ParsedItem::Ignored) => {}
            Err(_) => {
                sheet.parse_errors += 1;
            }
        }
    }
    sheet
}

/// Parse a single CSS declaration list (e.g. inline `element.style.cssText`).
pub fn parse_inline_declarations(css: &str) -> Vec<Declaration> {
    let mut input = ParserInput::new(css);
    let mut parser = Parser::new(&mut input);
    let mut decl_parser = DeclAndNestedParser;
    let mut out = Vec::new();
    for item in RuleBodyParser::new(&mut parser, &mut decl_parser) {
        if let Ok(BodyItem::Decl(d)) = item {
            out.push(d);
        }
    }
    out
}

enum ParsedItem {
    Rules(Vec<StyleRule>),
    LayerDecls(Vec<LayerPath>),
    Keyframes(KeyframesRule),
    FontFace(FontFaceRule),
    Bundle {
        rules: Vec<StyleRule>,
        layer_decls: Vec<LayerPath>,
        keyframes: Vec<KeyframesRule>,
        font_faces: Vec<FontFaceRule>,
    },
    Ignored,
}

enum TopPrelude {
    Media(MediaQueryList),
    Supports,
    Layer(LayerPrelude),
    Keyframes(String),
    FontFace,
    Ignore,
}

struct TopLevelParser<'a> {
    media: Vec<MediaQueryList>,
    layer_prefix: LayerPath,
    anon_counter: &'a mut usize,
}

impl<'a> TopLevelParser<'a> {
    fn parse_nested_stylesheet<'i, 't>(
        media: Vec<MediaQueryList>,
        layer_prefix: LayerPath,
        anon_counter: &mut usize,
        input: &mut Parser<'i, 't>,
        initial_layer_decls: Vec<LayerPath>,
    ) -> ParsedItem {
        let mut sub = TopLevelParser {
            media,
            layer_prefix,
            anon_counter,
        };
        let mut rules = Vec::new();
        let mut layer_decls = initial_layer_decls;
        let mut keyframes = Vec::new();
        let mut font_faces = Vec::new();
        for item in StyleSheetParser::new(input, &mut sub) {
            match item {
                Ok(ParsedItem::Rules(r)) => rules.extend(r),
                Ok(ParsedItem::LayerDecls(ld)) => layer_decls.extend(ld),
                Ok(ParsedItem::Keyframes(k)) => keyframes.push(k),
                Ok(ParsedItem::FontFace(f)) => font_faces.push(f),
                Ok(ParsedItem::Bundle {
                    rules: r,
                    layer_decls: ld,
                    keyframes: k,
                    font_faces: f,
                }) => {
                    rules.extend(r);
                    layer_decls.extend(ld);
                    keyframes.extend(k);
                    font_faces.extend(f);
                }
                _ => {}
            }
        }
        ParsedItem::Bundle {
            rules,
            layer_decls,
            keyframes,
            font_faces,
        }
    }
}

impl<'i> QualifiedRuleParser<'i> for TopLevelParser<'_> {
    type Prelude = Vec<ComplexSelector>;
    type QualifiedRule = ParsedItem;
    type Error = ();

    fn parse_prelude<'t>(
        &mut self,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::Prelude, ParseError<'i, ()>> {
        parse_selector_list_from_parser(input)
    }

    fn parse_block<'t>(
        &mut self,
        prelude: Self::Prelude,
        _start: &ParserState,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::QualifiedRule, ParseError<'i, ()>> {
        let mut decls = Vec::new();
        let mut nested_rules = Vec::new();
        let mut nested_keyframes = Vec::new();
        let mut body_parser = DeclAndNestedParser;
        for item in RuleBodyParser::new(input, &mut body_parser) {
            match item {
                Ok(BodyItem::Decl(d)) => decls.push(d),
                Ok(BodyItem::Nested(mut sub, kfs)) => {
                    for sr in &mut sub {
                        sr.selectors = expand_nested_selectors(&prelude, &sr.selectors);
                        sr.media.extend(self.media.iter().cloned());
                        if sr.layer.is_empty() && !self.layer_prefix.is_empty() {
                            sr.layer = self.layer_prefix.clone();
                        }
                    }
                    nested_rules.extend(sub);
                    nested_keyframes.extend(kfs);
                }
                Ok(BodyItem::Keyframes(kf)) => nested_keyframes.push(kf),
                Err(_) => {}
            }
        }
        let mut rules = Vec::with_capacity(1 + nested_rules.len());
        if !decls.is_empty() {
            rules.push(StyleRule {
                selectors: prelude,
                declarations: decls,
                media: self.media.clone(),
                layer: self.layer_prefix.clone(),
            });
        }
        rules.extend(nested_rules);
        if nested_keyframes.is_empty() {
            Ok(ParsedItem::Rules(rules))
        } else {
            Ok(ParsedItem::Bundle {
                rules,
                layer_decls: Vec::new(),
                keyframes: nested_keyframes,
                font_faces: Vec::new(),
            })
        }
    }
}

impl<'i> AtRuleParser<'i> for TopLevelParser<'_> {
    type Prelude = TopPrelude;
    type AtRule = ParsedItem;
    type Error = ();

    fn parse_prelude<'t>(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::Prelude, ParseError<'i, ()>> {
        let lower = name.to_ascii_lowercase();
        match lower.as_str() {
            "media" => {
                let raw = consume_to_end(input);
                Ok(TopPrelude::Media(parse_media_query_list(&raw)))
            }
            "supports" => {
                let _ = consume_to_end(input);
                Ok(TopPrelude::Supports)
            }
            "layer" => {
                let raw = consume_to_end(input);
                Ok(TopPrelude::Layer(parse_layer_prelude(&raw)))
            }
            "keyframes" | "-webkit-keyframes" | "-moz-keyframes" => {
                let kf_name = match input.next()?.clone() {
                    Token::Ident(s) | Token::QuotedString(s) => s.to_string(),
                    _ => return Err(input.new_custom_error(())),
                };
                Ok(TopPrelude::Keyframes(kf_name))
            }
            "font-face" => Ok(TopPrelude::FontFace),
            _ => {
                let _ = consume_to_end(input);
                Ok(TopPrelude::Ignore)
            }
        }
    }

    fn rule_without_block(
        &mut self,
        prelude: Self::Prelude,
        _start: &ParserState,
    ) -> Result<Self::AtRule, ()> {
        match prelude {
            TopPrelude::Layer(LayerPrelude::Single(rel)) => {
                let mut full = self.layer_prefix.clone();
                full.extend(rel);
                Ok(ParsedItem::LayerDecls(vec![full]))
            }
            TopPrelude::Layer(LayerPrelude::List(list)) => {
                let decls = list
                    .into_iter()
                    .map(|rel| {
                        let mut full = self.layer_prefix.clone();
                        full.extend(rel);
                        full
                    })
                    .collect();
                Ok(ParsedItem::LayerDecls(decls))
            }
            _ => Ok(ParsedItem::Ignored),
        }
    }

    fn parse_block<'t>(
        &mut self,
        prelude: Self::Prelude,
        _start: &ParserState,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::AtRule, ParseError<'i, ()>> {
        match prelude {
            TopPrelude::Media(mql) => {
                let mut combined_media = self.media.clone();
                combined_media.push(mql);
                Ok(Self::parse_nested_stylesheet(
                    combined_media,
                    self.layer_prefix.clone(),
                    self.anon_counter,
                    input,
                    Vec::new(),
                ))
            }
            TopPrelude::Supports => Ok(Self::parse_nested_stylesheet(
                self.media.clone(),
                self.layer_prefix.clone(),
                self.anon_counter,
                input,
                Vec::new(),
            )),
            TopPrelude::Layer(layer_prelude) => {
                let mut full_layer = self.layer_prefix.clone();
                match layer_prelude {
                    LayerPrelude::Anonymous => {
                        let idx = *self.anon_counter;
                        *self.anon_counter += 1;
                        full_layer.push(anon_segment(idx));
                    }
                    LayerPrelude::Single(rel) => {
                        full_layer.extend(rel);
                    }
                    // `@layer a, b { ... }` or invalid prelude is invalid per CSS Cascade L5.
                    LayerPrelude::List(_) | LayerPrelude::Invalid => {
                        while input.next().is_ok() {}
                        return Ok(ParsedItem::Ignored);
                    }
                }
                let initial_decl = vec![full_layer.clone()];
                Ok(Self::parse_nested_stylesheet(
                    self.media.clone(),
                    full_layer,
                    self.anon_counter,
                    input,
                    initial_decl,
                ))
            }
            TopPrelude::Keyframes(name) => {
                let mut kf_parser = KeyframeStopParser;
                let mut stops = Vec::new();
                for mut s in StyleSheetParser::new(input, &mut kf_parser).flatten() {
                    stops.append(&mut s);
                }
                Ok(ParsedItem::Keyframes(KeyframesRule { name, stops }))
            }
            TopPrelude::FontFace => {
                let mut body = DeclAndNestedParser;
                let mut font_family = String::new();
                let mut src = String::new();
                let mut font_weight = None;
                let mut font_style = None;
                for item in RuleBodyParser::new(input, &mut body) {
                    if let Ok(BodyItem::Decl(d)) = item {
                        match d.property.as_str() {
                            "font-family" => {
                                font_family = d.value.trim_matches(&['"', '\''][..]).to_string();
                            }
                            "src" => src = d.value,
                            "font-weight" => font_weight = Some(d.value),
                            "font-style" => font_style = Some(d.value),
                            _ => {}
                        }
                    }
                }
                Ok(ParsedItem::FontFace(FontFaceRule {
                    font_family,
                    src,
                    font_weight,
                    font_style,
                }))
            }
            TopPrelude::Ignore => {
                while input.next().is_ok() {}
                Ok(ParsedItem::Ignored)
            }
        }
    }
}

enum BodyItem {
    Decl(Declaration),
    Nested(Vec<StyleRule>, Vec<KeyframesRule>),
    Keyframes(KeyframesRule),
}

struct DeclAndNestedParser;

impl<'i> DeclarationParser<'i> for DeclAndNestedParser {
    type Declaration = BodyItem;
    type Error = ();

    fn parse_value<'t>(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i, 't>,
        _state: &ParserState,
    ) -> Result<Self::Declaration, ParseError<'i, ()>> {
        let is_custom = name.starts_with("--");
        let property = if is_custom {
            name.to_string()
        } else {
            name.to_ascii_lowercase()
        };
        let start_pos = input.position();
        let mut important = false;
        let mut important_cut = None;
        loop {
            let before = input.position();
            match input.next() {
                Ok(Token::Delim('!')) => {
                    let saved = input.state();
                    if let Ok(ident) = input.expect_ident() {
                        if ident.eq_ignore_ascii_case("important") && input.is_exhausted() {
                            important = true;
                            important_cut = Some(before);
                            break;
                        }
                    }
                    input.reset(&saved);
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
        let raw = if let Some(cut) = important_cut {
            input.slice(start_pos..cut)
        } else {
            input.slice_from(start_pos)
        }
        .trim()
        .to_string();
        Ok(BodyItem::Decl(Declaration {
            property,
            value: raw,
            important,
            is_custom,
        }))
    }
}

impl<'i> QualifiedRuleParser<'i> for DeclAndNestedParser {
    type Prelude = Vec<ComplexSelector>;
    type QualifiedRule = BodyItem;
    type Error = ();

    fn parse_prelude<'t>(
        &mut self,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::Prelude, ParseError<'i, ()>> {
        parse_selector_list_from_parser(input)
    }

    fn parse_block<'t>(
        &mut self,
        prelude: Self::Prelude,
        _start: &ParserState,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::QualifiedRule, ParseError<'i, ()>> {
        let mut decls = Vec::new();
        let mut nested = Vec::new();
        let mut kfs = Vec::new();
        let mut sub_parser = DeclAndNestedParser;
        for item in RuleBodyParser::new(input, &mut sub_parser) {
            match item {
                Ok(BodyItem::Decl(d)) => decls.push(d),
                Ok(BodyItem::Nested(mut sub, sub_kfs)) => {
                    for sr in &mut sub {
                        sr.selectors = expand_nested_selectors(&prelude, &sr.selectors);
                    }
                    nested.extend(sub);
                    kfs.extend(sub_kfs);
                }
                Ok(BodyItem::Keyframes(kf)) => kfs.push(kf),
                Err(_) => {}
            }
        }
        let mut rules = Vec::new();
        if !decls.is_empty() {
            rules.push(StyleRule {
                selectors: prelude,
                declarations: decls,
                media: Vec::new(),
                layer: Vec::new(),
            });
        }
        rules.extend(nested);
        Ok(BodyItem::Nested(rules, kfs))
    }
}

enum NestedAtPrelude {
    Keyframes(String),
    Media(MediaQueryList),
    Ignore,
}

impl<'i> AtRuleParser<'i> for DeclAndNestedParser {
    type Prelude = NestedAtPrelude;
    type AtRule = BodyItem;
    type Error = ();

    fn parse_prelude<'t>(
        &mut self,
        name: CowRcStr<'i>,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::Prelude, ParseError<'i, ()>> {
        let lower = name.to_ascii_lowercase();
        match lower.as_str() {
            "keyframes" | "-webkit-keyframes" | "-moz-keyframes" => {
                let kf_name = match input.next()?.clone() {
                    Token::Ident(s) | Token::QuotedString(s) => s.to_string(),
                    _ => return Err(input.new_custom_error(())),
                };
                Ok(NestedAtPrelude::Keyframes(kf_name))
            }
            "media" => {
                let raw = consume_to_end(input);
                Ok(NestedAtPrelude::Media(parse_media_query_list(&raw)))
            }
            _ => {
                let _ = consume_to_end(input);
                Ok(NestedAtPrelude::Ignore)
            }
        }
    }

    fn parse_block<'t>(
        &mut self,
        prelude: Self::Prelude,
        _start: &ParserState,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::AtRule, ParseError<'i, ()>> {
        match prelude {
            NestedAtPrelude::Keyframes(name) => {
                let mut kf_parser = KeyframeStopParser;
                let mut stops = Vec::new();
                for mut s in StyleSheetParser::new(input, &mut kf_parser).flatten() {
                    stops.append(&mut s);
                }
                Ok(BodyItem::Keyframes(KeyframesRule { name, stops }))
            }
            NestedAtPrelude::Media(mql) => {
                let mut decls = Vec::new();
                let mut nested = Vec::new();
                let mut kfs = Vec::new();
                let mut sub = DeclAndNestedParser;
                for item in RuleBodyParser::new(input, &mut sub) {
                    match item {
                        Ok(BodyItem::Decl(d)) => decls.push(d),
                        Ok(BodyItem::Nested(mut rules, sub_kfs)) => {
                            for r in &mut rules {
                                r.media.push(mql.clone());
                            }
                            nested.extend(rules);
                            kfs.extend(sub_kfs);
                        }
                        Ok(BodyItem::Keyframes(kf)) => kfs.push(kf),
                        Err(_) => {}
                    }
                }
                if !decls.is_empty() {
                    nested.push(StyleRule {
                        selectors: vec![ComplexSelector {
                            head: CompoundSelector {
                                simples: smallvec::smallvec![SimpleSelector::Universal],
                            },
                            tail: smallvec::SmallVec::new(),
                            pseudo_element: None,
                            specificity: Specificity::zero(),
                        }],
                        declarations: decls,
                        media: vec![mql],
                        layer: Vec::new(),
                    });
                }
                Ok(BodyItem::Nested(nested, kfs))
            }
            NestedAtPrelude::Ignore => {
                while input.next().is_ok() {}
                Ok(BodyItem::Nested(Vec::new(), Vec::new()))
            }
        }
    }
}

impl<'i> RuleBodyItemParser<'i, BodyItem, ()> for DeclAndNestedParser {
    fn parse_declarations(&self) -> bool {
        true
    }
    fn parse_qualified(&self) -> bool {
        true
    }
}

struct KeyframeStopParser;

impl<'i> QualifiedRuleParser<'i> for KeyframeStopParser {
    type Prelude = Vec<f32>;
    type QualifiedRule = Vec<KeyframeStop>;
    type Error = ();

    fn parse_prelude<'t>(
        &mut self,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::Prelude, ParseError<'i, ()>> {
        let mut offsets = Vec::new();
        loop {
            match input.next()?.clone() {
                Token::Ident(s) if s.eq_ignore_ascii_case("from") => offsets.push(0.0),
                Token::Ident(s) if s.eq_ignore_ascii_case("to") => offsets.push(1.0),
                Token::Percentage { unit_value, .. } => offsets.push(unit_value.clamp(0.0, 1.0)),
                _ => return Err(input.new_custom_error(())),
            }
            if input.try_parse(Parser::expect_comma).is_err() {
                break;
            }
        }
        Ok(offsets)
    }

    fn parse_block<'t>(
        &mut self,
        prelude: Self::Prelude,
        _start: &ParserState,
        input: &mut Parser<'i, 't>,
    ) -> Result<Self::QualifiedRule, ParseError<'i, ()>> {
        let mut decls = Vec::new();
        let mut body = DeclAndNestedParser;
        for item in RuleBodyParser::new(input, &mut body) {
            if let Ok(BodyItem::Decl(d)) = item {
                decls.push(d);
            }
        }
        Ok(prelude
            .into_iter()
            .map(|offset| KeyframeStop {
                offset,
                declarations: decls.clone(),
            })
            .collect())
    }
}

impl<'i> AtRuleParser<'i> for KeyframeStopParser {
    type Prelude = ();
    type AtRule = Vec<KeyframeStop>;
    type Error = ();
}

fn consume_to_end<'i, 't>(input: &mut Parser<'i, 't>) -> String {
    let start = input.position();
    while input.next().is_ok() {}
    input.slice_from(start).trim().to_string()
}

/// Expand CSS nesting (`& .child`, `&.active`, or implicit descendant `.child`) against parent selectors.
fn expand_nested_selectors(
    parents: &[ComplexSelector],
    children: &[ComplexSelector],
) -> Vec<ComplexSelector> {
    let mut out = Vec::with_capacity(parents.len() * children.len());
    for p in parents {
        for c in children {
            let mut combined = p.clone();
            let starts_with_amp = c
                .head
                .simples
                .first()
                .map(|s| matches!(s, SimpleSelector::Universal))
                .unwrap_or(false);
            if starts_with_amp {
                let extra: Vec<SimpleSelector> = c.head.simples.iter().skip(1).cloned().collect();
                if let Some((_, last)) = combined.tail.last_mut() {
                    last.simples.extend(extra);
                } else {
                    combined.head.simples.extend(extra);
                }
                combined.tail.extend(c.tail.iter().cloned());
            } else {
                combined.tail.push((Combinator::Descendant, c.head.clone()));
                combined.tail.extend(c.tail.iter().cloned());
            }
            if c.pseudo_element.is_some() {
                combined.pseudo_element = c.pseudo_element.clone();
            }
            combined.specificity = combined.compute_specificity();
            out.push(combined);
        }
    }
    out
}
