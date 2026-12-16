# Flat ShapeNode list with optional groupId instead of nested tree

All **ShapeNode** nodes—including `frame`—are stored in a single flat list inside **BoardDocument**, using an optional `groupId` string for grouping rather than nested `children` arrays.

- **Considered Options**: Nested `frame.children` tree structure; rejected because concurrent CRDT reparenting and nested tree moves in `loro` risk structural conflicts and complex merge resolution.
- **Consequences**: `zIndex` ordering and `groupId` membership are independent flat fields, making `ReorderLayer`, `Group`, and `Ungroup` commands CRDT-safe and straightforward to merge.
