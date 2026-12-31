//! Rightmost-key rule index, Cascade Level 5 layer ranking table, and
//! ancestor/sibling combinator dependency tracking for O(1) dirty pruning.

use crate::layer::{scope_layer_path, LayerPath, LayerRegistry, UNLAYERED_RANK};
use crate::media::MediaQueryList;
use crate::parser::{Declaration, FontFaceRule, KeyframesRule, StyleRule, Stylesheet};
use crate::selector::{
    Combinator, ComplexSelector, CompoundSelector, PseudoClass, PseudoElement, PseudoState,
    RuleBucketKey, SimpleSelector,
};
use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::Arc;

/// Collected features from non-rightmost compounds used for O(1) dirty pruning.
#[derive(Debug, Default, Clone)]
pub(crate) struct CombinatorDeps {
    pub ancestor_pseudos: PseudoState,
    pub ancestor_classes: FxHashSet<String>,
    pub ancestor_ids: FxHashSet<String>,
    pub ancestor_attrs: FxHashSet<String>,
    pub sibling_pseudos: PseudoState,
    pub sibling_classes: FxHashSet<String>,
    pub sibling_ids: FxHashSet<String>,
    pub sibling_attrs: FxHashSet<String>,
    /// True if any selector combines a sibling combinator (`+`/`~`) with a later
    /// descendant/child combinator (e.g. `.a:hover + .b .c`), meaning a sibling
    /// invalidation must dirty that sibling's subtree too.
    pub sibling_propagates_to_subtree: bool,
    pub has_pseudos: PseudoState,
    pub has_classes: FxHashSet<String>,
    pub has_ids: FxHashSet<String>,
    pub has_attrs: FxHashSet<String>,
    pub has_structural_pseudos: bool,
}

impl CombinatorDeps {
    pub fn clear(&mut self) {
        self.ancestor_pseudos = PseudoState::empty();
        self.ancestor_classes.clear();
        self.ancestor_ids.clear();
        self.ancestor_attrs.clear();
        self.sibling_pseudos = PseudoState::empty();
        self.sibling_classes.clear();
        self.sibling_ids.clear();
        self.sibling_attrs.clear();
        self.sibling_propagates_to_subtree = false;
        self.has_pseudos = PseudoState::empty();
        self.has_classes.clear();
        self.has_ids.clear();
        self.has_attrs.clear();
        self.has_structural_pseudos = false;
    }

    /// Record ancestor, sibling, and `:has()` dependencies from `selector`.
    pub fn record_selector(&mut self, selector: &ComplexSelector) {
        self.scan_compound_for_has_and_structural(&selector.head);
        for (_, comp) in &selector.tail {
            self.scan_compound_for_has_and_structural(comp);
        }

        if selector.tail.is_empty() {
            return;
        }

        let n_combs = selector.tail.len();
        for idx in 0..n_combs {
            let compound = if idx == 0 {
                &selector.head
            } else {
                &selector.tail[idx - 1].1
            };
            let comb = selector.tail[idx].0;
            match comb {
                Combinator::Descendant | Combinator::Child => {
                    collect_compound_features(
                        compound,
                        &mut self.ancestor_pseudos,
                        &mut self.ancestor_classes,
                        &mut self.ancestor_ids,
                        &mut self.ancestor_attrs,
                    );
                }
                Combinator::NextSibling | Combinator::SubsequentSibling => {
                    collect_compound_features(
                        compound,
                        &mut self.sibling_pseudos,
                        &mut self.sibling_classes,
                        &mut self.sibling_ids,
                        &mut self.sibling_attrs,
                    );
                    if selector.tail[idx + 1..]
                        .iter()
                        .any(|(c, _)| matches!(c, Combinator::Descendant | Combinator::Child))
                    {
                        self.sibling_propagates_to_subtree = true;
                    }
                }
            }
        }
    }

    fn scan_compound_for_has_and_structural(&mut self, compound: &CompoundSelector) {
        for simple in &compound.simples {
            if let SimpleSelector::PseudoClass(pc) = simple {
                match pc {
                    PseudoClass::Empty
                    | PseudoClass::FirstChild
                    | PseudoClass::LastChild
                    | PseudoClass::OnlyChild
                    | PseudoClass::FirstOfType
                    | PseudoClass::LastOfType
                    | PseudoClass::OnlyOfType
                    | PseudoClass::NthChild(_)
                    | PseudoClass::NthLastChild(_) => {
                        self.has_structural_pseudos = true;
                    }
                    PseudoClass::Not(list) | PseudoClass::Is(list) | PseudoClass::Where(list) => {
                        for sub in list {
                            self.record_selector(sub);
                        }
                    }
                    PseudoClass::Has(rels) => {
                        for rel in rels {
                            collect_complex_features(
                                &rel.selector,
                                &mut self.has_pseudos,
                                &mut self.has_classes,
                                &mut self.has_ids,
                                &mut self.has_attrs,
                            );
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

fn collect_complex_features(
    sel: &ComplexSelector,
    pseudos: &mut PseudoState,
    classes: &mut FxHashSet<String>,
    ids: &mut FxHashSet<String>,
    attrs: &mut FxHashSet<String>,
) {
    collect_compound_features(&sel.head, pseudos, classes, ids, attrs);
    for (_, comp) in &sel.tail {
        collect_compound_features(comp, pseudos, classes, ids, attrs);
    }
}

fn collect_compound_features(
    compound: &CompoundSelector,
    pseudos: &mut PseudoState,
    classes: &mut FxHashSet<String>,
    ids: &mut FxHashSet<String>,
    attrs: &mut FxHashSet<String>,
) {
    for simple in &compound.simples {
        match simple {
            SimpleSelector::Class(c) => {
                classes.insert(c.clone());
            }
            SimpleSelector::Id(id) => {
                ids.insert(id.clone());
            }
            SimpleSelector::Attribute { name, .. } => {
                attrs.insert(name.clone());
            }
            SimpleSelector::PseudoClass(pc) => match pc {
                PseudoClass::Hover => *pseudos |= PseudoState::HOVER,
                PseudoClass::Focus => *pseudos |= PseudoState::FOCUS,
                PseudoClass::FocusWithin => {
                    *pseudos |= PseudoState::FOCUS_WITHIN | PseudoState::FOCUS;
                }
                PseudoClass::FocusVisible => *pseudos |= PseudoState::FOCUS_VISIBLE,
                PseudoClass::Active => *pseudos |= PseudoState::ACTIVE,
                PseudoClass::Disabled | PseudoClass::Enabled => {
                    *pseudos |= PseudoState::DISABLED;
                    attrs.insert("disabled".to_string());
                }
                PseudoClass::Checked => *pseudos |= PseudoState::CHECKED,
                PseudoClass::ReadOnly => *pseudos |= PseudoState::READ_ONLY,
                PseudoClass::PlaceholderShown => *pseudos |= PseudoState::PLACEHOLDER_SHOWN,
                PseudoClass::Link => *pseudos |= PseudoState::LINK,
                PseudoClass::Visited => *pseudos |= PseudoState::VISITED,
                PseudoClass::Not(list) | PseudoClass::Is(list) | PseudoClass::Where(list) => {
                    for sub in list {
                        collect_complex_features(sub, pseudos, classes, ids, attrs);
                    }
                }
                _ => {}
            },
            SimpleSelector::Universal | SimpleSelector::Tag(_) => {}
        }
    }
}

/// One indexed selector entry pointing back to its rule's declarations, media queries,
/// source order, and precomputed Cascade Level 5 layer rank.
#[derive(Debug, Clone)]
pub(crate) struct IndexedSelector {
    pub sheet_order: u32,
    pub rule_order: u32,
    pub layer_rank: u32,
    pub selector: ComplexSelector,
    pub declarations: Arc<Vec<Declaration>>,
    pub media: Arc<Vec<MediaQueryList>>,
}

/// Stored stylesheet entry in document order.
pub(crate) struct StoredSheet {
    pub id: String,
    pub order: u32,
    pub sheet: Stylesheet,
}

/// Compiled rule lookup index rebuilt lazily after stylesheet mutations.
#[derive(Debug, Default)]
pub(crate) struct RuleIndex {
    pub by_id: FxHashMap<String, Vec<IndexedSelector>>,
    pub by_class: FxHashMap<String, Vec<IndexedSelector>>,
    pub by_tag: FxHashMap<String, Vec<IndexedSelector>>,
    pub universal: Vec<IndexedSelector>,
    pub pseudo_elements: FxHashMap<PseudoElement, Vec<IndexedSelector>>,
    pub keyframes: FxHashMap<String, KeyframesRule>,
    pub font_faces: Vec<FontFaceRule>,
    pub combinators: CombinatorDeps,
    pub layer_ranks: FxHashMap<LayerPath, u32>,
}

impl RuleIndex {
    pub fn clear(&mut self) {
        self.by_id.clear();
        self.by_class.clear();
        self.by_tag.clear();
        self.universal.clear();
        self.pseudo_elements.clear();
        self.keyframes.clear();
        self.font_faces.clear();
        self.combinators.clear();
        self.layer_ranks.clear();
    }

    /// Rebuild the entire index from `sheets` (in document sheet order),
    /// computing global Cascade Level 5 post-order layer ranks and combinator
    /// dirty-pruning tables.
    pub fn rebuild(&mut self, sheets: &[StoredSheet]) {
        self.clear();

        // 1. Register all declared layers in document order across all stylesheets.
        let mut registry = LayerRegistry::new();
        for stored in sheets {
            for decl_path in &stored.sheet.layer_decls {
                let scoped = scope_layer_path(stored.order, decl_path);
                registry.register(&scoped);
            }
            for rule in &stored.sheet.rules {
                if !rule.layer.is_empty() {
                    let scoped = scope_layer_path(stored.order, &rule.layer);
                    registry.register(&scoped);
                }
            }
        }
        self.layer_ranks = registry.compute_ranks();

        // 2. Insert all rules into rightmost-key buckets + combinator dependency sets.
        for stored in sheets {
            for (r_idx, rule) in stored.sheet.rules.iter().enumerate() {
                let layer_rank = if rule.layer.is_empty() {
                    UNLAYERED_RANK
                } else {
                    let scoped = scope_layer_path(stored.order, &rule.layer);
                    self.layer_ranks
                        .get(&scoped)
                        .copied()
                        .unwrap_or(UNLAYERED_RANK)
                };
                self.insert_rule(stored.order, r_idx as u32, layer_rank, rule);
            }
            for kf in &stored.sheet.keyframes {
                self.keyframes.insert(kf.name.clone(), kf.clone());
            }
            self.font_faces
                .extend(stored.sheet.font_faces.iter().cloned());
        }
    }

    fn insert_rule(
        &mut self,
        sheet_order: u32,
        rule_order: u32,
        layer_rank: u32,
        rule: &StyleRule,
    ) {
        let decls = Arc::new(rule.declarations.clone());
        let media = Arc::new(rule.media.clone());
        for sel in &rule.selectors {
            self.combinators.record_selector(sel);
            let entry = IndexedSelector {
                sheet_order,
                rule_order,
                layer_rank,
                selector: sel.clone(),
                declarations: Arc::clone(&decls),
                media: Arc::clone(&media),
            };
            if let Some(pe) = &sel.pseudo_element {
                self.pseudo_elements
                    .entry(pe.clone())
                    .or_default()
                    .push(entry);
                continue;
            }
            match sel.bucket_key() {
                RuleBucketKey::Id(id) => self.by_id.entry(id).or_default().push(entry),
                RuleBucketKey::Class(c) => self.by_class.entry(c).or_default().push(entry),
                RuleBucketKey::Tag(t) => self.by_tag.entry(t).or_default().push(entry),
                RuleBucketKey::Universal => self.universal.push(entry),
            }
        }
    }
}
