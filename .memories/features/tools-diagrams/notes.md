# tools-diagrams: Notes

> crates/tools/src/diagram/{mod,layout,render}.rs.

- Layered layout: DFS breaks back edges, then nodes are assigned to layers. Direction right or down. Labels wrap to 3 lines.
- Edges are [from, to] or [from, to, "label"] by node index.
