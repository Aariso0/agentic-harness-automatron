use node_arena::{ArenaError, NodeArena, RawNode};

#[test]
fn test_alloc_and_parent_child_indexing() {
    let mut arena = NodeArena::with_capacity(16);

    let root_raw = RawNode::new("/org/a11y/root", "frame");
    let root_idx = arena.alloc("/org/a11y/root", root_raw, None).unwrap();
    assert_eq!(root_idx, 0);

    let child1_raw = RawNode::new("/org/a11y/pane1", "panel");
    let child1_idx = arena
        .alloc("/org/a11y/pane1", child1_raw, Some(root_idx))
        .unwrap();
    assert_eq!(child1_idx, 1);

    let child2_raw = RawNode::new("/org/a11y/btn1", "push button");
    let child2_idx = arena
        .alloc("/org/a11y/btn1", child2_raw, Some(root_idx))
        .unwrap();
    assert_eq!(child2_idx, 2);

    let grandchild_raw = RawNode::new("/org/a11y/txt1", "static text");
    let gc_idx = arena
        .alloc("/org/a11y/txt1", grandchild_raw, Some(child1_idx))
        .unwrap();
    assert_eq!(gc_idx, 3);

    // Verify lengths and lookups
    assert_eq!(arena.len(), 4);
    assert_eq!(arena.children_of(root_idx).unwrap(), &[1, 2]);
    assert_eq!(arena.children_of(child1_idx).unwrap(), &[3]);
    assert_eq!(arena.children_of(child2_idx).unwrap(), &[]);
    assert_eq!(arena.parent_of(child1_idx).unwrap(), Some(0));
    assert_eq!(arena.parent_of(gc_idx).unwrap(), Some(1));
    assert_eq!(arena.parent_of(root_idx).unwrap(), None);

    // Key lookup
    let found = arena.get_by_key("/org/a11y/btn1").unwrap();
    assert_eq!(found.id, child2_idx);
    assert_eq!(found.data.role, "push button");

    // Preorder traversal
    let dfs = arena.dfs_preorder(root_idx).unwrap();
    assert_eq!(dfs, vec![0, 1, 3, 2]);

    // Ancestor chain
    let ancestors: Vec<usize> = arena.ancestors(gc_idx).collect();
    assert_eq!(ancestors, vec![1, 0]);
}

#[test]
fn test_clear_preserves_capacity() {
    let mut arena = NodeArena::with_capacity(32);
    let initial_cap = arena.capacity();
    assert!(initial_cap >= 32);

    for i in 0..10 {
        arena.alloc(format!("node_{i}"), i, None).unwrap();
    }
    assert_eq!(arena.len(), 10);

    arena.clear();
    assert_eq!(arena.len(), 0);
    assert!(arena.is_empty());
    assert_eq!(arena.capacity(), initial_cap);
}

#[test]
fn test_cycle_detection_guard() {
    let mut arena = NodeArena::new();
    let n0 = arena.alloc("0", "root", None).unwrap();
    let n1 = arena.alloc("1", "child", Some(n0)).unwrap();
    let n2 = arena.alloc("2", "grandchild", Some(n1)).unwrap();

    // Attempt to make n0 a child of n2 (would create cycle: n0 -> n1 -> n2 -> n0)
    let res = arena.add_child(n2, n0);
    assert_eq!(res, Err(ArenaError::CycleDetected(n0)));
}

#[test]
fn test_arena_map_transformation() {
    let mut arena = NodeArena::new();
    let r = arena.alloc("root", "ROOT_STR".to_string(), None).unwrap();
    let c = arena
        .alloc("child", "CHILD_STR".to_string(), Some(r))
        .unwrap();

    let mapped = arena.map(|s| s.len());
    assert_eq!(mapped.get(r).unwrap().data, 8);
    assert_eq!(mapped.get(c).unwrap().data, 9);
    assert_eq!(mapped.children_of(r).unwrap(), &[c]);
}
