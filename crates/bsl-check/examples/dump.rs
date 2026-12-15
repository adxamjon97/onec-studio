//! Print the syntax tree of a BSL module: `cargo run --example dump -- file.bsl`.
fn main() {
    let path = std::env::args().nth(1).expect("file.bsl");
    let text = std::fs::read_to_string(&path).expect("read");
    let m = bsl_check::Module::parse(path, &text);
    fn walk(m: &bsl_check::Module, n: tree_sitter::Node, depth: usize, field: Option<&str>) {
        let (s, e) = (n.start_position(), n.end_position());
        let leaf = n.child_count() == 0;
        println!(
            "{}{}{}{} [{}:{}-{}:{}]{}",
            "  ".repeat(depth),
            field.map(|f| format!("{f}: ")).unwrap_or_default(),
            if n.is_named() { "" } else { "'" },
            n.kind(),
            s.row,
            s.column,
            e.row,
            e.column,
            if leaf {
                format!(" {:?}", m.src(n))
            } else {
                String::new()
            }
        );
        let mut c = n.walk();
        for (i, k) in n.children(&mut c).enumerate() {
            walk(m, k, depth + 1, n.field_name_for_child(i as u32));
        }
    }
    walk(&m, m.tree.root_node(), 0, None);
}
