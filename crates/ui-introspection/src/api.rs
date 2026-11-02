//! The finalizer: orchestration over every pipeline stage.
//!
//! This module is the only place where the stage crates meet. It:
//!
//! 1. walks a backend with an explicit [`TreeBudget`] (counting skips),
//! 2. copies each [`UiNode`] into a `RawNode` arena,
//! 3. normalizes raw OS roles into the closed [`Role`] vocabulary,
//! 4. synthesizes [`NodeId`]s **before** pruning (R6.3),
//! 5. applies the pruner's shared predicate with child hoisting (R7),
//! 6. encodes the flat id graph (R14).
//!
//! It owns no I/O and no transport. The daemon calls it in-process; the MCP
//! server talks to the daemon. That keeps every stage testable with no display
//! and no socket.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use backend_trait::{UiBackend, UiNode};
use node_arena::{NodeArena, RawNode};
use normalizer::{NormalizedNode, Normalizer, Platform};
use query_engine::{Combinator, Selector};
use serde::{Deserialize, Serialize};
use tree_pruner::should_keep;
use tree_walker::{BoundedWalker, WalkEvent, WalkStats};

use crate::cache::TreeCache;
use crate::encode::encode_tree;
use crate::error::IntrospectionError;
use crate::tree::address::{Addresser, ContentHash, NodeId, StructuralPath};
use crate::tree::coords::{CoordSpace, DisplayRect, Origin, Rect};
use crate::tree::node::{NodeState, TreeNode, UITreeNode, WalkReport, WireNode};

pub use tree_walker::TreeBudget;

/// Options for one tree extraction.
#[derive(Debug, Clone, Default)]
pub struct ExtractOptions {
    /// `None` means the desktop root. `Some` scopes the walk to that subtree.
    ///
    /// The id is a structural path from a previous snapshot. The returned tree
    /// is rooted at the requested node, so its own ids start at `0` again.
    pub root_id: Option<NodeId>,

    /// Include children of collapsed containers. Default `false` (R8.2).
    pub include_collapsed: bool,

    /// Hard bound for this walk.
    pub budget: TreeBudget,
}

impl ExtractOptions {
    /// True when this is the exact default snapshot, the only shape the cache
    /// stores. Scoped or filtered walks must never poison the whole-tree entry.
    fn is_cacheable(&self) -> bool {
        self.root_id.is_none() && !self.include_collapsed && self.budget == TreeBudget::default()
    }
}

/// Result of `find_element`, matching `docs/protocol.md` §`find_element`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FindResult {
    /// Monotonic revision of this observation.
    pub revision: u64,
    /// Coordinate space for the returned nodes.
    pub coord: CoordSpace,
    /// Matched nodes **and their ancestor chain**.
    pub nodes: Vec<WireNode>,
    /// The ids of the matched nodes (a subset of `nodes`).
    pub matched: Vec<NodeId>,
    /// Walk diagnostic report.
    pub report: WalkReport,
}

/// One line of the `doctor` report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DoctorCheck {
    pub name: String,
    pub ok: bool,
    pub detail: String,
}

/// Result of `doctor`, matching `docs/protocol.md` §`doctor`.
///
/// `ok` is `true` when the diagnostic **ran**, not when every check passed.
/// The individual [`DoctorCheck::ok`] values carry the verdict.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DoctorReport {
    pub ok: bool,
    pub checks: Vec<DoctorCheck>,
}

/// The finalizer facade over one backend.
///
/// Cheap to keep alive for the process lifetime: the cache is the only mutable
/// state and the backend is held by value.
pub struct Introspector<B: UiBackend> {
    backend: B,
    backend_name: String,
    platform: Platform,
    cache: TreeCache,
}

impl<B: UiBackend> Introspector<B> {
    /// Builds an introspector over `backend`.
    pub fn new(backend: B, backend_name: impl Into<String>) -> Self {
        Self {
            backend,
            backend_name: backend_name.into(),
            platform: Platform::current(),
            cache: TreeCache::new(),
        }
    }

    /// Overrides the cache (useful for a deterministic TTL in tests).
    pub fn with_cache(mut self, cache: TreeCache) -> Self {
        self.cache = cache;
        self
    }

    /// Overrides the platform role tables (useful in tests on one host).
    pub fn with_platform(mut self, platform: Platform) -> Self {
        self.platform = platform;
        self
    }

    /// The backend this facade reads.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// The human-readable backend name reported by `doctor`.
    pub fn backend_name(&self) -> &str {
        &self.backend_name
    }

    /// The current revision counter without performing a walk.
    pub fn revision(&self) -> u64 {
        self.cache.revision()
    }

    /// `get_ui_tree`: a full or scoped snapshot.
    ///
    /// The default whole-tree snapshot is cached. A scoped or filtered walk is
    /// **not** cached (it must not poison the default entry) but still advances
    /// the revision, so its response is never mistaken for the cached tree.
    pub fn get_ui_tree(
        &self,
        options: &ExtractOptions,
    ) -> Result<Arc<UITreeNode>, IntrospectionError> {
        options
            .budget
            .validate()
            .map_err(IntrospectionError::InvalidArgument)?;

        if options.is_cacheable() {
            self.cache.get_or_try_fetch(|| self.extract(options, 0))
        } else {
            let mut tree = self.extract(options, 0)?;
            tree.revision = self.cache.tick();
            Ok(Arc::new(tree))
        }
    }

    /// `find_element`: parse a selector and return matches plus ancestors.
    ///
    /// An empty `nodes`/`matched` pair is a legitimate success: the query was
    /// valid and matched nothing. A syntax error is [`IntrospectionError::InvalidQuery`].
    ///
    /// `limit == 0` means unlimited; the protocol default (50) is applied by the
    /// transport layer.
    pub fn find_element(
        &self,
        query: &str,
        limit: usize,
        include_collapsed: bool,
        budget: TreeBudget,
    ) -> Result<FindResult, IntrospectionError> {
        self.find_element_scoped(query, limit, include_collapsed, budget, None)
    }

    /// `find_element` scoped to a subtree rooted at `scope`.
    pub fn find_element_scoped(
        &self,
        query: &str,
        limit: usize,
        include_collapsed: bool,
        budget: TreeBudget,
        scope: Option<NodeId>,
    ) -> Result<FindResult, IntrospectionError> {
        budget
            .validate()
            .map_err(IntrospectionError::InvalidArgument)?;

        let selector =
            query_engine::parse(query).map_err(|err| IntrospectionError::InvalidQuery {
                span: Some(err.span),
                near: Some(err.near),
            })?;

        let start_id = match scope {
            Some(target) => self.resolve_path(&target, include_collapsed, budget)?,
            None => self
                .backend
                .get_root()
                .map_err(IntrospectionError::from)?
                .id(),
        };

        let walked = self.walk(&start_id, include_collapsed, budget)?;
        if walked.arena.is_empty() {
            return Err(IntrospectionError::ElementStale(format!(
                "root node {start_id} was not readable"
            )));
        }

        // A find is a fresh observation even though it is not cached: advance
        // the revision before building the response.
        let revision = self.cache.tick();

        let mut matched_indices = Self::evaluate_selector(&walked.arena, &selector);
        if limit > 0 {
            matched_indices.truncate(limit);
        }
        let matched_set: HashSet<usize> = matched_indices.iter().copied().collect();

        if matched_indices.is_empty() {
            return Ok(FindResult {
                revision,
                coord: Self::coord_from_rects(std::iter::empty()),
                nodes: Vec::new(),
                matched: Vec::new(),
                report: Self::report_from_stats(&walked.stats, 0, 0),
            });
        }

        let paths = Self::paths_for_arena(&walked.arena);

        // Matches and every ancestor in the raw tree.
        let mut emitted_raw: BTreeSet<usize> = BTreeSet::new();
        for &index in &matched_indices {
            emitted_raw.insert(index);
            emitted_raw.extend(walked.arena.ancestors(index));
        }

        // Ancestors that the pruner would hoist away are removed from the
        // payload, but they still participated in selector matching above.
        // Matches themselves are always emitted, even if their role is noise.
        let mut emitted: BTreeSet<usize> = BTreeSet::new();
        for &index in &emitted_raw {
            let data = &walked.arena.get(index).expect("index from arena").data;
            let keep = index == 0
                || matched_set.contains(&index)
                || should_keep(data.role.as_str(), data.name.as_deref());
            if keep {
                emitted.insert(index);
            }
        }

        let pruned = walked
            .stats
            .pruned
            .saturating_add(emitted_raw.len().saturating_sub(emitted.len()));

        let mut ids: HashMap<usize, NodeId> = HashMap::with_capacity(emitted.len());
        for &index in &emitted {
            let data = &walked
                .arena
                .get(index)
                .expect("emitted index from arena")
                .data;
            let path = paths
                .get(&index)
                .cloned()
                .unwrap_or_else(StructuralPath::root);
            ids.insert(index, Addresser::assign_id(&path, &Self::leaf_node(data)));
        }

        let nodes: Vec<WireNode> = emitted
            .iter()
            .map(|&index| {
                let data = &walked
                    .arena
                    .get(index)
                    .expect("emitted index from arena")
                    .data;
                let children = Self::kept_children(&walked.arena, index, &emitted)
                    .into_iter()
                    .filter_map(|child| ids.get(&child).cloned())
                    .collect();
                WireNode {
                    id: ids[&index].clone(),
                    role: data.role,
                    name: data.name.clone(),
                    bounds: data.bounds.map(Rect::from_array),
                    state: Self::state_of(data),
                    children,
                    visible: data.visible.unwrap_or(true),
                    untrusted: data.name.is_some(),
                }
            })
            .collect();

        let matched: Vec<NodeId> = matched_indices
            .iter()
            .filter_map(|index| ids.get(index).cloned())
            .collect();

        let coord = Self::coord_from_rects(nodes.iter().filter_map(|node| node.bounds));

        Ok(FindResult {
            revision,
            coord,
            nodes,
            matched,
            report: Self::report_from_stats(&walked.stats, emitted.len(), pruned),
        })
    }

    /// `invalidate`: drop the cached snapshot and return the new revision.
    pub fn invalidate(&self) -> u64 {
        self.cache.invalidate()
    }

    /// `doctor`: report what the facade can reach.
    pub fn doctor(&self) -> DoctorReport {
        let mut checks = Vec::new();

        checks.push(DoctorCheck {
            name: "platform".to_string(),
            ok: true,
            detail: format!("{:?}", self.platform).to_lowercase(),
        });
        checks.push(DoctorCheck {
            name: "backend".to_string(),
            ok: true,
            detail: self.backend_name.clone(),
        });

        match self.backend.get_root() {
            Ok(root) => {
                checks.push(DoctorCheck {
                    name: "root".to_string(),
                    ok: true,
                    detail: format!("root id {:?}", root.id()),
                });
                match self.backend.get_child_ids(&root.id()) {
                    Ok(children) => checks.push(DoctorCheck {
                        name: "children".to_string(),
                        ok: true,
                        detail: format!("{} direct children", children.len()),
                    }),
                    Err(err) => checks.push(DoctorCheck {
                        name: "children".to_string(),
                        ok: false,
                        detail: err.to_string(),
                    }),
                }
            }
            Err(err) => checks.push(DoctorCheck {
                name: "root".to_string(),
                ok: false,
                detail: err.to_string(),
            }),
        }

        DoctorReport { ok: true, checks }
    }

    // -----------------------------------------------------------------------
    // Internals
    // -----------------------------------------------------------------------

    fn extract(
        &self,
        options: &ExtractOptions,
        revision: u64,
    ) -> Result<UITreeNode, IntrospectionError> {
        let start_id = self.resolve_start(options)?;
        let walked = self.walk(&start_id, options.include_collapsed, options.budget)?;

        if walked.arena.is_empty() {
            return Err(IntrospectionError::ElementStale(format!(
                "root node {start_id} was not readable"
            )));
        }

        let mut root = Self::tree_from_arena(&walked.arena, 0)?;
        // R6.1/R6.3: address the full normalized tree before pruning so ids do
        // not depend on what the pruner removes.
        Addresser::assign_ids_to_tree(&mut root);

        let mut pruned_by_filter = 0usize;
        let root = Self::prune_tree(root, &mut pruned_by_filter);

        let emitted = Self::count_nodes(&root);
        let mut rects = Vec::new();
        Self::collect_rects(&root, &mut rects);
        let coord = Self::coord_from_rects(rects);

        let report = WalkReport {
            visited: walked.stats.visited,
            emitted,
            pruned: walked.stats.pruned.saturating_add(pruned_by_filter),
            skipped: walked.stats.skipped,
            collapsed: walked.stats.collapsed,
            truncated: walked.stats.truncated,
            cutoff: walked.stats.cutoff.map(|c| c.as_str().to_string()),
            elapsed_ms: walked.stats.elapsed_ms,
        };

        encode_tree(&root, revision, coord, report).map_err(IntrospectionError::from)
    }

    fn resolve_start(&self, options: &ExtractOptions) -> Result<String, IntrospectionError> {
        match &options.root_id {
            None => Ok(self
                .backend
                .get_root()
                .map_err(IntrospectionError::from)?
                .id()),
            Some(target) => self.resolve_path(target, options.include_collapsed, options.budget),
        }
    }

    /// Resolves a structural path from a previous snapshot to a backend id.
    ///
    /// Uses the same bounded walk the snapshot used, so the path space matches.
    fn resolve_path(
        &self,
        target: &NodeId,
        include_collapsed: bool,
        budget: TreeBudget,
    ) -> Result<String, IntrospectionError> {
        let root = self.backend.get_root().map_err(IntrospectionError::from)?;
        let root_id = root.id();

        if target.path().is_root() {
            return Ok(root_id);
        }

        let walked = self.walk(&root_id, include_collapsed, budget)?;
        if walked.arena.is_empty() {
            return Err(IntrospectionError::ElementStale(format!(
                "root node {root_id} was not readable"
            )));
        }

        let paths = Self::paths_for_arena(&walked.arena);
        for (index, path) in &paths {
            if path != target.path() {
                continue;
            }
            let data = &walked
                .arena
                .get(*index)
                .expect("path index from arena")
                .data;
            if let Some(expected) = target.content_hash() {
                let live = ContentHash::compute_from_node(&Self::leaf_node(data));
                if live != expected {
                    return Err(IntrospectionError::InvalidArgument(format!(
                        "root_id {target} is from a different snapshot (content changed)"
                    )));
                }
            }
            return Ok(data.id.clone());
        }

        if walked.stats.truncated {
            return Err(IntrospectionError::BudgetExceeded(format!(
                "root_id {target} was not reachable within the walk budget"
            )));
        }
        Err(IntrospectionError::InvalidArgument(format!(
            "root_id {target} is not present in the current tree"
        )))
    }

    /// One bounded walk into a normalized arena.
    fn walk(
        &self,
        start_id: &str,
        include_collapsed: bool,
        budget: TreeBudget,
    ) -> Result<Walked, IntrospectionError> {
        let mut walker = BoundedWalker::new(&self.backend, start_id, include_collapsed, budget);
        let mut raw: NodeArena<RawNode> = NodeArena::with_capacity(budget.max_nodes.min(8192));

        for event in walker.by_ref() {
            let WalkEvent::Node(item) = event else {
                continue;
            };

            let parent = match item.parent.as_deref() {
                None => None,
                Some(parent_id) => Some(raw.id_of_key(parent_id).ok_or_else(|| {
                    IntrospectionError::Internal(format!(
                        "walker yielded {:?} before its parent {parent_id:?}",
                        item.node.id()
                    ))
                })?),
            };

            let mut data = RawNode::new(item.node.id(), item.node.role());
            data.name = item.node.name();
            data.bounds = item.node.bounds();
            data.enabled = item.node.enabled();
            data.focused = item.node.focused();
            data.checked = item.node.checked();
            data.selected = item.node.selected();
            data.expanded = item.node.expanded();
            data.visible = item.node.visible();

            raw.alloc(item.node.id(), data, parent).map_err(|err| {
                IntrospectionError::Internal(format!("arena allocation failed: {err}"))
            })?;
        }

        let stats = walker.stats();
        let arena = Normalizer::normalize_arena(&raw, self.platform);
        Ok(Walked { arena, stats })
    }

    fn tree_from_arena(
        arena: &NodeArena<NormalizedNode>,
        index: usize,
    ) -> Result<TreeNode, IntrospectionError> {
        let node = arena.get(index).ok_or_else(|| {
            IntrospectionError::Internal(format!("arena index {index} is out of bounds"))
        })?;

        let mut children = Vec::with_capacity(node.children.len());
        for &child in &node.children {
            children.push(Self::tree_from_arena(arena, child)?);
        }

        Ok(TreeNode::new(
            node.data.role,
            node.data.name.clone(),
            node.data.bounds.map(Rect::from_array),
            Self::state_of(&node.data),
            children,
            node.data.visible.unwrap_or(true),
            node.data.name.is_some(),
        ))
    }

    fn prune_tree(mut root: TreeNode, pruned: &mut usize) -> TreeNode {
        let children = std::mem::take(&mut root.children);
        root.children = Self::prune_children(children, pruned);
        root
    }

    fn prune_children(children: Vec<TreeNode>, pruned: &mut usize) -> Vec<TreeNode> {
        let mut kept = Vec::with_capacity(children.len());
        for mut child in children {
            let grandchildren = std::mem::take(&mut child.children);
            let kept_grandchildren = Self::prune_children(grandchildren, pruned);

            if should_keep(child.role.as_str(), child.name.as_deref()) {
                child.children = kept_grandchildren;
                kept.push(child);
            } else {
                // Hoist: dropping a layout container never drops its actions.
                *pruned += 1;
                kept.extend(kept_grandchildren);
            }
        }
        kept
    }

    fn count_nodes(node: &TreeNode) -> usize {
        1 + node.children.iter().map(Self::count_nodes).sum::<usize>()
    }

    fn collect_rects(node: &TreeNode, out: &mut Vec<Rect>) {
        if let Some(bounds) = node.bounds {
            out.push(bounds);
        }
        for child in &node.children {
            Self::collect_rects(child, out);
        }
    }

    fn coord_from_rects(rects: impl IntoIterator<Item = Rect>) -> CoordSpace {
        let mut min_x = f64::INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        let mut any = false;

        for rect in rects {
            if rect.width <= 0.0 || rect.height <= 0.0 {
                continue;
            }
            any = true;
            min_x = min_x.min(rect.x);
            min_y = min_y.min(rect.y);
            max_x = max_x.max(rect.x + rect.width);
            max_y = max_y.max(rect.y + rect.height);
        }

        let bounds = if any {
            Rect::new(min_x, min_y, max_x - min_x, max_y - min_y)
        } else {
            Rect::new(0.0, 0.0, 1920.0, 1080.0)
        };

        CoordSpace::new(Origin::TopLeft, 1.0, DisplayRect::from(bounds), bounds)
    }

    fn state_of(node: &NormalizedNode) -> NodeState {
        NodeState::new(
            node.enabled,
            node.focused,
            node.checked,
            node.selected,
            node.expanded,
        )
    }

    fn leaf_node(node: &NormalizedNode) -> TreeNode {
        TreeNode::new(
            node.role,
            node.name.clone(),
            node.bounds.map(Rect::from_array),
            Self::state_of(node),
            Vec::new(),
            node.visible.unwrap_or(true),
            node.name.is_some(),
        )
    }

    /// Structural path for every arena index, in walk order.
    fn paths_for_arena(arena: &NodeArena<NormalizedNode>) -> HashMap<usize, StructuralPath> {
        let mut paths = HashMap::with_capacity(arena.len());
        if arena.is_empty() {
            return paths;
        }

        paths.insert(0, StructuralPath::root());
        if let Ok(order) = arena.dfs_preorder(0) {
            for index in order {
                let Some(path) = paths.get(&index).cloned() else {
                    continue;
                };
                if let Ok(children) = arena.children_of(index) {
                    for (child_index, &child) in children.iter().enumerate() {
                        paths.insert(child, path.child(child_index));
                    }
                }
            }
        }
        paths
    }

    fn evaluate_selector(arena: &NodeArena<NormalizedNode>, selector: &Selector) -> Vec<usize> {
        let Some(last_step) = selector.steps.len().checked_sub(1) else {
            return Vec::new();
        };

        let mut matches = Vec::new();
        for index in 0..arena.len() {
            let data = &arena.get(index).expect("index from arena").data;
            if !selector.steps[last_step].matches_parts(
                &data.id,
                data.role.as_str(),
                data.name.as_deref(),
            ) {
                continue;
            }
            if Self::chain_matches(arena, selector, last_step, index) {
                matches.push(index);
            }
        }

        match selector.nth {
            Some(n) if n > 0 && n <= matches.len() => vec![matches[n - 1]],
            Some(_) => Vec::new(),
            None => matches,
        }
    }

    fn chain_matches(
        arena: &NodeArena<NormalizedNode>,
        selector: &Selector,
        step: usize,
        index: usize,
    ) -> bool {
        if step == 0 {
            return true;
        }

        let previous = step - 1;
        let relation = selector.relations[previous];
        let mut current = arena.parent_of(index).ok().flatten();

        match relation {
            Combinator::Child => match current {
                Some(parent) => {
                    let data = &arena.get(parent).expect("parent from arena").data;
                    Self::step_matches(&selector.steps[previous], data)
                        && Self::chain_matches(arena, selector, previous, parent)
                }
                None => false,
            },
            Combinator::Descendant => {
                while let Some(parent) = current {
                    let data = &arena.get(parent).expect("parent from arena").data;
                    if Self::step_matches(&selector.steps[previous], data)
                        && Self::chain_matches(arena, selector, previous, parent)
                    {
                        return true;
                    }
                    current = arena.parent_of(parent).ok().flatten();
                }
                false
            }
        }
    }

    fn step_matches(query: &query_engine::Query, data: &NormalizedNode) -> bool {
        query.matches_parts(&data.id, data.role.as_str(), data.name.as_deref())
    }

    /// Direct emitted children, descending through pruned containers.
    fn kept_children(
        arena: &NodeArena<NormalizedNode>,
        index: usize,
        emitted: &BTreeSet<usize>,
    ) -> Vec<usize> {
        let mut out = Vec::new();
        if let Ok(children) = arena.children_of(index) {
            for &child in children {
                if emitted.contains(&child) {
                    out.push(child);
                } else {
                    out.extend(Self::kept_children(arena, child, emitted));
                }
            }
        }
        out
    }

    fn report_from_stats(stats: &WalkStats, emitted: usize, pruned: usize) -> WalkReport {
        WalkReport {
            visited: stats.visited,
            emitted,
            pruned,
            skipped: stats.skipped,
            collapsed: stats.collapsed,
            truncated: stats.truncated,
            cutoff: stats.cutoff.map(|c| c.as_str().to_string()),
            elapsed_ms: stats.elapsed_ms,
        }
    }
}

struct Walked {
    arena: NodeArena<NormalizedNode>,
    stats: WalkStats,
}

/// A convenience constructor for the default cache TTL.
pub fn default_cache() -> TreeCache {
    TreeCache::with_ttl(Duration::from_millis(50))
}

#[cfg(test)]
mod tests {
    use super::*;
    use backend_fixture::demo_tree;

    fn introspector() -> Introspector<backend_fixture::FixtureBackend> {
        Introspector::new(demo_tree(), "fixture")
            .with_platform(Platform::Linux)
            .with_cache(TreeCache::with_ttl(Duration::from_secs(60)))
    }

    fn names(tree: &UITreeNode) -> Vec<String> {
        tree.nodes
            .iter()
            .filter_map(|node| node.name.clone())
            .collect()
    }

    #[test]
    fn full_tree_is_pruned_and_addressed() {
        let introspector = introspector();
        let tree = introspector
            .get_ui_tree(&ExtractOptions::default())
            .expect("fixture walk");

        let names = names(&tree);
        assert!(names.iter().any(|n| n == "Demo Desktop"));
        assert!(names.iter().any(|n| n == "Save"));
        assert!(names.iter().any(|n| n == "Search"));
        assert!(names.iter().any(|n| n == "Welcome"));
        assert!(names.iter().any(|n| n == "Files"));
        assert!(!names.iter().any(|n| n == "report.txt"));
        assert!(!names.iter().any(|n| n == "offscreen"));

        assert_eq!(tree.root.path().to_string(), "0");
        assert!(tree.report.emitted >= 6);
        assert_eq!(tree.report.skipped, 0);
        assert!(!tree.report.truncated);
        assert_eq!(tree.report.collapsed, 1);
        assert_eq!(tree.report.cutoff, None);
    }

    #[test]
    fn cache_hit_returns_the_same_revision() {
        let introspector = introspector();
        let first = introspector
            .get_ui_tree(&ExtractOptions::default())
            .unwrap();
        let second = introspector
            .get_ui_tree(&ExtractOptions::default())
            .unwrap();
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(first.revision, second.revision);
    }

    #[test]
    fn scoped_walk_is_not_cached_and_advances_revision() {
        let introspector = introspector();
        let first = introspector
            .get_ui_tree(&ExtractOptions::default())
            .unwrap();
        let cached_revision = first.revision;

        let scoped = introspector
            .get_ui_tree(&ExtractOptions {
                root_id: Some("0.0.2".parse().unwrap()),
                ..ExtractOptions::default()
            })
            .expect("scoped walk");
        assert!(scoped.revision > cached_revision);
        assert!(scoped.root.to_string().starts_with("0@"));
        assert!(names(&scoped).iter().any(|n| n == "Save"));

        // The default entry is still the original snapshot and is still served.
        let again = introspector
            .get_ui_tree(&ExtractOptions::default())
            .unwrap();
        assert_eq!(again.revision, cached_revision);
    }

    #[test]
    fn invalidate_drops_the_cache() {
        let introspector = introspector();
        let first = introspector
            .get_ui_tree(&ExtractOptions::default())
            .unwrap();
        let revision = introspector.invalidate();
        assert!(revision > first.revision);
        let second = introspector
            .get_ui_tree(&ExtractOptions::default())
            .unwrap();
        assert!(second.revision > revision);
    }

    #[test]
    fn find_returns_matches_with_ancestors() {
        let introspector = introspector();
        let result = introspector
            .find_element("button[name='Save']", 0, false, TreeBudget::default())
            .expect("valid query");

        assert_eq!(result.matched.len(), 1);
        let save = result
            .nodes
            .iter()
            .find(|n| result.matched.contains(&n.id))
            .expect("match present");
        assert_eq!(save.name.as_deref(), Some("Save"));

        // The ancestor chain includes the window and the desktop root.
        let roles: Vec<_> = result.nodes.iter().map(|n| n.role).collect();
        assert!(roles.contains(&crate::Role::Window));
        assert!(roles.contains(&crate::Role::Application));
    }

    #[test]
    fn find_with_no_matches_is_a_success() {
        let introspector = introspector();
        let result = introspector
            .find_element("button[name='Nope']", 0, false, TreeBudget::default())
            .expect("valid query");
        assert!(result.nodes.is_empty());
        assert!(result.matched.is_empty());
        assert_eq!(result.report.emitted, 0);
    }

    #[test]
    fn find_rejects_invalid_syntax_loudly() {
        let introspector = introspector();
        let err = introspector
            .find_element("button[name=", 0, false, TreeBudget::default())
            .unwrap_err();
        assert_eq!(err.code(), "InvalidQuery");
    }

    #[test]
    fn find_respects_the_limit() {
        let introspector = introspector();
        let result = introspector
            .find_element("button", 1, false, TreeBudget::default())
            .expect("valid query");
        assert_eq!(result.matched.len(), 1);
    }

    #[test]
    fn find_applies_nth() {
        let introspector = introspector();
        let result = introspector
            .find_element("button:nth(2)", 0, false, TreeBudget::default())
            .expect("valid query");
        assert_eq!(result.matched.len(), 1);
        let node = result
            .nodes
            .iter()
            .find(|n| n.id == result.matched[0])
            .unwrap();
        assert_eq!(node.name.as_deref(), Some("Save"));
    }

    #[test]
    fn doctor_reports_the_fixture() {
        let introspector = introspector();
        let report = introspector.doctor();
        assert!(report.ok);
        let backend = report.checks.iter().find(|c| c.name == "backend").unwrap();
        assert_eq!(backend.detail, "fixture");
        assert!(report.checks.iter().all(|c| c.ok));
    }

    #[test]
    fn zero_budget_is_rejected_with_a_typed_error() {
        let introspector = introspector();
        let err = introspector
            .get_ui_tree(&ExtractOptions {
                budget: TreeBudget {
                    max_nodes: 0,
                    ..TreeBudget::default()
                },
                ..ExtractOptions::default()
            })
            .unwrap_err();
        assert_eq!(err.code(), "InvalidArgument");
    }
}
