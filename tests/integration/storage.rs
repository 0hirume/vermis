//! Indexed storage tests.

use vermis::tree::{Buffers, Tag};
use vermis::{parse, parse_with};

use crate::support::{accepted, fields, first, fixture};

#[test]
fn wide_siblings_keep_source_order() {
    let statements: Vec<_> = (0..4096)
        .map(|number| format!("local value{number} = {number}"))
        .collect();

    let source = statements.join("\n");
    let tree = accepted(source.as_bytes());
    let entries = fields!(tree, first(&tree, Tag::Block), Block { statements });
    assert_eq!(entries.len(), statements.len());

    for (entry, statement) in tree.list(entries).iter().zip(&statements) {
        assert_eq!(tree.node(entry.node).tag(), Tag::Local);
        assert_eq!(tree.text(entry.node), statement.as_bytes());
    }
}

#[test]
fn reused_buffers_leave_no_trace_of_earlier_sources() {
    let sources = [
        fixture!("emitter/program"),
        fixture!("recovery/repetition"),
        fixture!("lexer/comments"),
        fixture!("lexer/empty"),
        fixture!("emitter/program"),
    ];

    let mut buffers = Buffers::default();

    for source in sources {
        let tree = parse_with(source, buffers);
        assert_eq!(format!("{tree:?}"), format!("{:?}", parse(source)));
        buffers = tree.into_buffers();
    }
}
