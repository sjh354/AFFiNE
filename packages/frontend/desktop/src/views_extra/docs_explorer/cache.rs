use std::{
    borrow::Borrow,
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    ops::Deref,
    rc::Rc,
    sync::Arc,
};

use affine_store::directory::DocMode;
use ui_tokens::ThemeMode;

use super::{
    DocOrder, DocRowKey,
    grouping::{ExplorerGroup, build_grouped_row_keys, group_display_order, group_docs},
    order_docs,
};
use crate::{
    doc_store::{
        DesktopDocMeta, DesktopDocStore, DocViews, ExplorerGroupBy, ExplorerPropertySnapshot,
    },
    i18n::Locale,
};

thread_local! {
    static NEXT_REV: Cell<u64> = const { Cell::new(0) };
}

fn next_rev() -> u64 {
    NEXT_REV.with(|next| {
        let rev = next.get();
        next.set(rev + 1);
        rev
    })
}

/// A shared set of strings with a revision. A clone shares the set, and a change copies the set
/// only while a clone holds it. Each change takes a new revision from one counter, so two
/// different contents never have the same revision, also after a drop puts a new set at the
/// same address.
#[derive(Clone)]
pub(super) struct RevSet {
    set: Rc<BTreeSet<String>>,
    rev: u64,
}

impl Default for RevSet {
    fn default() -> Self {
        Self {
            set: Rc::default(),
            rev: next_rev(),
        }
    }
}

impl Deref for RevSet {
    type Target = BTreeSet<String>;

    fn deref(&self) -> &BTreeSet<String> {
        &self.set
    }
}

impl RevSet {
    pub(super) fn rev(&self) -> u64 {
        self.rev
    }

    pub(super) fn insert(&mut self, value: String) -> bool {
        if self.set.contains(&value) {
            return false;
        }
        self.rev = next_rev();
        Rc::make_mut(&mut self.set).insert(value)
    }

    pub(super) fn remove<Q: Ord + ?Sized>(&mut self, value: &Q) -> bool
    where
        String: Borrow<Q>,
    {
        if !self.set.contains(value) {
            return false;
        }
        self.rev = next_rev();
        Rc::make_mut(&mut self.set).remove(value)
    }

    pub(super) fn clear(&mut self) {
        if !self.set.is_empty() {
            self.replace(BTreeSet::new());
        }
    }

    pub(super) fn replace(&mut self, set: BTreeSet<String>) {
        self.set = Rc::new(set);
        self.rev = next_rev();
    }
}

#[derive(Clone)]
pub(super) struct CachedExplorerOrder {
    pub(super) order_ids: Rc<Vec<String>>,
    pub(super) row_keys: Rc<Vec<DocRowKey>>,
    pub(super) groups: Rc<Vec<ExplorerGroup>>,
    pub(super) props: Rc<ExplorerPropertySnapshot>,
    /// The number of rows in `order_ids` that the selection holds. It is 0 when no selection runs.
    pub(super) selected_count: usize,
}

pub(super) struct ExplorerOrderCache {
    views: Arc<DocViews>,
    props: Rc<ExplorerPropertySnapshot>,
    input_ids: Arc<[String]>,
    filter: Option<DocMode>,
    order: DocOrder,
    ascending: bool,
    group_by: Option<ExplorerGroupBy>,
    collapsed_rev: Option<u64>,
    selected_rev: Option<u64>,
    /// The selection revision and the selected rows of `order_ids` that it counted.
    selected_count: Option<(u64, usize)>,
    today_date: String,
    theme: ThemeMode,
    locale: Locale,
    order_ids: Rc<Vec<String>>,
    row_keys: Rc<Vec<DocRowKey>>,
    groups: Rc<Vec<ExplorerGroup>>,
}

impl ExplorerOrderCache {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn resolve(
        slot: &RefCell<Option<Self>>,
        store: &mut DesktopDocStore,
        input_ids: Arc<[String]>,
        filter: Option<DocMode>,
        order: DocOrder,
        ascending: bool,
        group_by: Option<ExplorerGroupBy>,
        collapsed: &RevSet,
        selecting: bool,
        selected: &RevSet,
        today_date: &str,
        theme: ThemeMode,
        locale: Locale,
    ) -> CachedExplorerOrder {
        let views = store.views();
        let selecting_grouped = group_by.is_some() && selecting;
        // Revisions key the cache, so a frame compares two integers and copies no set.
        let selected_rev = selecting_grouped.then(|| selected.rev());
        let collapsed_rev = group_by.is_some().then(|| collapsed.rev());
        let mut cached_props: Option<Rc<ExplorerPropertySnapshot>> = None;
        if let Some(cached) = slot.borrow_mut().as_mut()
            && Arc::ptr_eq(&cached.views, &views)
        {
            if cached.filter == filter
                && cached.order == order
                && cached.ascending == ascending
                && cached.group_by == group_by
                && cached.collapsed_rev == collapsed_rev
                && cached.selected_rev == selected_rev
                && cached.today_date == today_date
                && cached.theme == theme
                && cached.locale == locale
                && (Arc::ptr_eq(&cached.input_ids, &input_ids)
                    || cached.input_ids.as_ref() == input_ids.as_ref())
            {
                cached.input_ids = input_ids;
                let selected_count = cached.count_selected(selecting, selected);
                return CachedExplorerOrder {
                    order_ids: Rc::clone(&cached.order_ids),
                    row_keys: Rc::clone(&cached.row_keys),
                    groups: Rc::clone(&cached.groups),
                    props: Rc::clone(&cached.props),
                    selected_count,
                };
            }
            cached_props = Some(Rc::clone(&cached.props));
        }

        let props = cached_props.unwrap_or_else(|| Rc::new(store.explorer_property_snapshot()));
        let available: Vec<&DesktopDocMeta> = input_ids
            .iter()
            .filter_map(|id| store.get_doc(id).map(|entry| &entry.meta))
            .collect();
        let docs = order_docs(store, available, filter, order, ascending);

        let (groups, order_ids, row_keys) = if let Some(ref group_by) = group_by {
            let docs_by_id: BTreeMap<&str, &DesktopDocMeta> =
                docs.iter().map(|doc| (doc.id.as_str(), *doc)).collect();
            let groups = Rc::new(group_docs(
                group_by, &docs, store, &props, today_date, theme, locale,
            ));
            let order_ids = group_display_order(&groups);
            let row_keys = Rc::new(build_grouped_row_keys(
                &groups,
                &docs_by_id,
                &views,
                collapsed,
                (selecting_grouped, &**selected),
            ));
            (groups, order_ids, row_keys)
        } else {
            let order_ids = Rc::new(docs.iter().map(|doc| doc.id.clone()).collect::<Vec<_>>());
            let row_keys = Rc::new(
                docs.into_iter()
                    .map(|doc| DocRowKey::explorer(doc, &views))
                    .collect(),
            );
            (Rc::new(Vec::new()), order_ids, row_keys)
        };

        let mut fresh = Self {
            views,
            props: Rc::clone(&props),
            input_ids,
            filter,
            order,
            ascending,
            group_by,
            collapsed_rev,
            selected_rev,
            selected_count: None,
            today_date: today_date.to_owned(),
            theme,
            locale,
            order_ids: Rc::clone(&order_ids),
            row_keys: Rc::clone(&row_keys),
            groups: Rc::clone(&groups),
        };
        let selected_count = fresh.count_selected(selecting, selected);
        *slot.borrow_mut() = Some(fresh);

        CachedExplorerOrder {
            order_ids,
            row_keys,
            groups,
            props,
            selected_count,
        }
    }

    /// Counts the selected rows of `order_ids` once for each order and selection revision.
    fn count_selected(&mut self, selecting: bool, selected: &RevSet) -> usize {
        if !selecting {
            return 0;
        }
        if let Some((rev, count)) = self.selected_count
            && rev == selected.rev()
        {
            return count;
        }
        let count = self
            .order_ids
            .iter()
            .filter(|id| selected.contains(*id))
            .count();
        self.selected_count = Some((selected.rev(), count));
        count
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use affine_store::directory::DocMode;

    use super::*;
    use crate::doc_store::DesktopDocStore;

    fn resolve_visible(
        slot: &RefCell<Option<ExplorerOrderCache>>,
        store: &mut DesktopDocStore,
        filter: Option<DocMode>,
        order: DocOrder,
        ascending: bool,
    ) -> CachedExplorerOrder {
        let ids = Arc::clone(&store.views().visible);
        resolve_ids(slot, store, ids, filter, order, ascending)
    }

    fn resolve_ids(
        slot: &RefCell<Option<ExplorerOrderCache>>,
        store: &mut DesktopDocStore,
        ids: Arc<[String]>,
        filter: Option<DocMode>,
        order: DocOrder,
        ascending: bool,
    ) -> CachedExplorerOrder {
        let empty_set = RevSet::default();
        ExplorerOrderCache::resolve(
            slot,
            store,
            ids,
            filter,
            order,
            ascending,
            None,
            &empty_set,
            false,
            &empty_set,
            "2026-12-03",
            ThemeMode::Light,
            Locale::En,
        )
    }

    #[test]
    fn explorer_order_cache_adopts_equal_input_slices() {
        let mut store = DesktopDocStore::seed_showcase("2026-12-03");
        let slot = RefCell::new(None);
        let visible = Arc::clone(&store.views().visible);
        let initial = resolve_visible(&slot, &mut store, None, DocOrder::Updated, false);
        assert!(Arc::ptr_eq(
            &slot.borrow().as_ref().expect("order cache").input_ids,
            &visible,
        ));

        let equal: Arc<[String]> = visible.as_ref().into();
        assert!(!Arc::ptr_eq(&visible, &equal));
        for _ in 0..2 {
            let hit = resolve_ids(
                &slot,
                &mut store,
                Arc::clone(&equal),
                None,
                DocOrder::Updated,
                false,
            );
            assert!(Rc::ptr_eq(&initial.order_ids, &hit.order_ids));
            assert!(Rc::ptr_eq(&initial.row_keys, &hit.row_keys));
            assert!(Arc::ptr_eq(
                &slot.borrow().as_ref().expect("order cache").input_ids,
                &equal,
            ));
        }
    }

    #[test]
    fn explorer_order_cache_hits_on_unchanged_views_and_invalidates_on_every_input_change() {
        let mut store = DesktopDocStore::seed_showcase("2026-12-03");
        let a = store.create_doc("Alpha Note", DocMode::Page, None, 2_000_000_000_100);
        let b = store.create_doc("Beta Board", DocMode::Edgeless, None, 2_000_000_000_200);
        let slot = RefCell::new(None);

        let cold = resolve_visible(&slot, &mut store, None, DocOrder::Updated, false);
        assert_eq!(cold.order_ids[0], b);
        assert_eq!(cold.order_ids[1], a);

        // Repeated read at identical metadata revision hits via Rc::ptr_eq.
        let hit = resolve_visible(&slot, &mut store, None, DocOrder::Updated, false);
        assert!(Rc::ptr_eq(&cold.order_ids, &hit.order_ids));
        assert!(Rc::ptr_eq(&cold.row_keys, &hit.row_keys));

        // Sort order, direction, and filter each invalidate cleanly.
        let by_title = resolve_visible(&slot, &mut store, None, DocOrder::Title, true);
        assert!(!Rc::ptr_eq(&hit.order_ids, &by_title.order_ids));
        assert!(
            by_title.order_ids.iter().position(|id| id == &a)
                < by_title.order_ids.iter().position(|id| id == &b)
        );

        let by_title_desc = resolve_visible(&slot, &mut store, None, DocOrder::Title, false);
        assert!(!Rc::ptr_eq(&by_title.order_ids, &by_title_desc.order_ids));
        assert!(
            by_title_desc.order_ids.iter().position(|id| id == &b)
                < by_title_desc.order_ids.iter().position(|id| id == &a)
        );

        let by_created = resolve_visible(&slot, &mut store, None, DocOrder::Created, true);
        assert!(!Rc::ptr_eq(&by_title_desc.order_ids, &by_created.order_ids));

        let edgeless_only = resolve_visible(
            &slot,
            &mut store,
            Some(DocMode::Edgeless),
            DocOrder::Updated,
            false,
        );
        assert!(!Rc::ptr_eq(&hit.order_ids, &edgeless_only.order_ids));
        assert!(edgeless_only.order_ids.contains(&b));
        assert!(!edgeless_only.order_ids.contains(&a));

        // Re-establish Updated descending baseline before store mutations.
        let base = resolve_visible(&slot, &mut store, None, DocOrder::Updated, false);

        // Renaming a doc bumps meta_rev and reorders immediately.
        assert!(store.rename_doc(&a, "Zeta Note", 2_000_000_000_500));
        let after_rename = resolve_visible(&slot, &mut store, None, DocOrder::Updated, false);
        assert!(!Rc::ptr_eq(&base.order_ids, &after_rename.order_ids));
        assert_eq!(after_rename.order_ids[0], a);

        // Adding a tag to a doc invalidates row keys immediately.
        store
            .docs
            .get_mut(&b)
            .expect("doc b")
            .meta
            .tags
            .push("architecture".into());
        store.touch_meta();
        let after_tag_add = resolve_visible(&slot, &mut store, None, DocOrder::Updated, false);
        assert!(!Rc::ptr_eq(&after_rename.row_keys, &after_tag_add.row_keys));
        let key_before_tag_rename = after_tag_add
            .row_keys
            .iter()
            .find(|k| k.id == b)
            .expect("key b")
            .clone();

        // Renaming a workspace tag invalidates row keys via Arc<DocViews> pointer inequality.
        assert!(store.rename_tag("architecture", "Architecture v2"));
        let after_tag_rename = resolve_visible(&slot, &mut store, None, DocOrder::Updated, false);
        assert!(!Rc::ptr_eq(
            &after_tag_add.row_keys,
            &after_tag_rename.row_keys
        ));
        let key_after_tag_rename = after_tag_rename
            .row_keys
            .iter()
            .find(|k| k.id == b)
            .expect("key b")
            .clone();
        assert!(key_before_tag_rename != key_after_tag_rename);

        // Creating and trashing a doc each invalidate immediately.
        let c = store.create_doc("Gamma Doc", DocMode::Page, None, 2_000_000_000_900);
        let after_create = resolve_visible(&slot, &mut store, None, DocOrder::Updated, false);
        assert!(!Rc::ptr_eq(
            &after_tag_rename.order_ids,
            &after_create.order_ids
        ));
        assert_eq!(after_create.order_ids[0], c);

        assert!(store.trash_doc(&c, 2_000_000_000_950));
        let after_trash = resolve_visible(&slot, &mut store, None, DocOrder::Updated, false);
        assert!(!Rc::ptr_eq(&after_create.order_ids, &after_trash.order_ids));
        assert!(!after_trash.order_ids.contains(&c));

        // Changing input_ids without mutating store invalidates via input_ids check.
        let subset = resolve_ids(
            &slot,
            &mut store,
            Arc::from([a.clone(), b.clone()]),
            None,
            DocOrder::Updated,
            false,
        );
        assert!(!Rc::ptr_eq(&after_trash.order_ids, &subset.order_ids));
        assert_eq!(subset.order_ids.as_slice(), &[a, b]);
    }

    #[test]
    fn selected_count_follows_selection_revisions_order_changes_and_reused_sets() {
        let mut store = DesktopDocStore::seed_showcase("2026-12-03");
        let a = store.create_doc("Alpha Note", DocMode::Page, None, 2_000_000_000_100);
        let b = store.create_doc("Beta Board", DocMode::Edgeless, None, 2_000_000_000_200);
        let slot = RefCell::new(None);
        let collapsed = RevSet::default();
        let count = |store: &mut DesktopDocStore,
                     filter: Option<DocMode>,
                     selecting: bool,
                     selected: &RevSet| {
            let ids = Arc::clone(&store.views().visible);
            ExplorerOrderCache::resolve(
                &slot,
                store,
                ids,
                filter,
                DocOrder::Updated,
                false,
                None,
                &collapsed,
                selecting,
                selected,
                "2026-12-03",
                ThemeMode::Light,
                Locale::En,
            )
            .selected_count
        };
        let cached_count = || slot.borrow().as_ref().expect("order cache").selected_count;

        let mut selected = RevSet::default();
        assert_eq!(count(&mut store, None, true, &selected), 0);
        let empty_rev = selected.rev();
        assert!(selected.insert(a.clone()));
        let one_rev = selected.rev();
        assert!(one_rev > empty_rev);
        assert!(!selected.insert(a.clone()));
        assert!(!selected.remove("missing"));
        assert_eq!(selected.rev(), one_rev);
        assert!(selected.insert(b.clone()));
        assert_eq!(count(&mut store, None, true, &selected), 2);
        assert_eq!(cached_count(), Some((selected.rev(), 2)));
        assert_eq!(count(&mut store, None, false, &selected), 0);

        // A filter change builds a new order and counts it again.
        assert_eq!(
            count(&mut store, Some(DocMode::Edgeless), true, &selected),
            1
        );
        assert!(selected.remove(&b));
        assert_eq!(
            count(&mut store, Some(DocMode::Edgeless), true, &selected),
            0
        );

        // A trashed document leaves the order and the count.
        assert!(selected.insert(b.clone()));
        assert!(store.trash_doc(&a, 2_000_000_000_300));
        assert_eq!(count(&mut store, None, true, &selected), 1);

        // A new set never takes the revision of a dropped one, also at the same address.
        let dropped_rev = selected.rev();
        drop(selected);
        let mut reused = RevSet::default();
        reused.replace(BTreeSet::from(["missing".to_owned()]));
        assert_ne!(reused.rev(), dropped_rev);
        assert_eq!(count(&mut store, None, true, &reused), 0);

        // A change to a shared set copies it and leaves the clone as it was.
        let shared = reused.clone();
        assert!(reused.insert(b.clone()));
        assert_ne!(shared.rev(), reused.rev());
        assert!(!shared.contains(&b));
        assert_eq!(count(&mut store, None, true, &reused), 1);
        assert_eq!(count(&mut store, None, true, &shared), 0);
        reused.clear();
        assert_eq!(count(&mut store, None, true, &reused), 0);
    }

    #[test]
    fn favorite_change_adopts_equal_row_keys_for_the_next_frame() {
        use crate::views_extra::scroll::{RowGeometry, RowLayout, RowStyle};
        use ui::px;

        let mut store = DesktopDocStore::seed_showcase("2026-12-03");
        let id = store.create_doc("Alpha Note", DocMode::Page, None, 2_000_000_000_100);
        let slot = RefCell::new(None);
        let geometry = || RowGeometry {
            width: px(700.0),
            rem: px(16.0),
            scale: 1.0,
            text: Default::default(),
            style: RowStyle::List { selecting: false },
        };
        let mut layout = RowLayout::default();
        let initial = resolve_visible(&slot, &mut store, None, DocOrder::Title, true);
        layout.configure(Rc::clone(&initial.row_keys), geometry());

        assert!(store.toggle_favorite(&id));
        let changed = resolve_visible(&slot, &mut store, None, DocOrder::Title, true);
        assert!(!Rc::ptr_eq(&initial.row_keys, &changed.row_keys));
        assert!(initial.row_keys == changed.row_keys);
        layout.configure(Rc::clone(&changed.row_keys), geometry());
        assert!(layout.shares_documents(&changed.row_keys));

        let next = resolve_visible(&slot, &mut store, None, DocOrder::Title, true);
        assert!(layout.shares_documents(&next.row_keys));
        layout.configure(Rc::clone(&next.row_keys), geometry());
        assert!(layout.shares_documents(&next.row_keys));
    }
}
