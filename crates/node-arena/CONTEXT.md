# Module Context: node-arena

Management of sequential NodeId assignment and contiguous flat graph storage for the UI Introspection spanning tree.

## Purpose

The `node-arena` crate provides flat, index-addressed storage (`NodeArena<T>`) for UI elements discovered during tree traversal. Instead of heap-allocated, pointer-rich recursive structures (`Box<Node>` or `Rc<RefCell<Node>>`), nodes are stored contiguously in a `Vec`.

Parent-child relationships are represented using `usize` arena indices, providing:
1. **$O(1)$ lookup by index** with cache locality.
2. **Cycle safety and no stack overflow risk** during drops or traversals.
3. **Capacity pre-allocation and memory reuse** across tree snapshot requests.
4. **Fast translation** from platform node IDs to arena indices during traversal.

## Connections

- **Consumes:** Nodes emitted during traversal from `tree-walker` or `UiBackend`.
- **Produces:** Indexed arena nodes for downstream pipeline stages (`normalizer`, `pruner`, `addresser`, `query-engine`).

## Testing

```bash
cargo test -p node-arena
```
Tests verify allocation, key lookup, parent-child linking, traversal ordering, and memory clearance.
