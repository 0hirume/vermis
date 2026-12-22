//! Deeply nested source.

use std::thread;

use vermis::tree::{Tag, Tree};

use crate::support::{accepted, check, fields, first, messages};

const LIMIT: &str = "syntax nesting limit exceeded";

fn exceeds_limit(tree: &Tree<'_>) -> bool {
    messages(tree).contains(&LIMIT)
}

/// Returns `inner` within `depth` repetitions of `opening` and `closing`.
fn nested(opening: &str, inner: &str, closing: &str, depth: usize) -> String {
    format!("{}{inner}{}", opening.repeat(depth), closing.repeat(depth))
}

#[test]
fn blocks_nest_up_to_the_limit() {
    for depth in [255, 256] {
        accepted(nested("do ", "", "end ", depth).as_bytes());
    }

    assert!(exceeds_limit(&check(
        nested("do ", "", "end ", 257).as_bytes()
    )));
}

#[test]
fn expressions_and_types_nest_up_to_the_limit() {
    for depth in [96, 160, 256, 512] {
        for prefix in ["return ", "type Value = "] {
            let source = prefix.to_owned() + &nested("(", "value", ")", depth);

            assert_eq!(
                exceeds_limit(&check(source.as_bytes())),
                depth > 96,
                "{prefix}{depth}"
            );
        }
    }
}

#[test]
fn deep_syntax_fits_a_small_stack() {
    let parse = || {
        for (prefix, opening, inner, closing) in [
            ("", "do ", "", "end "),
            ("return ", "(", "value", ")"),
            ("return ", "if ready then value else ", "value", ""),
            ("return ", "function() return ", "1", " end"),
            ("type Value = ", "{field: ", "number", "}"),
            ("type Value = ", "(", "number", ")"),
            ("type Value = ", "Box<", "number", ">"),
            ("type Value = ", "() -> ", "number", ""),
        ] {
            let source = prefix.to_owned() + &nested(opening, inner, closing, 1000);
            assert!(exceeds_limit(&check(source.as_bytes())), "{opening}");
        }
    };

    thread::Builder::new()
        .stack_size(1024 * 1024)
        .spawn(parse)
        .expect("parser thread to start")
        .join()
        .expect("parser thread to finish");
}

#[test]
fn postfix_chains_do_not_nest() {
    let count = 4096;
    let source = format!("return value{}", "()".repeat(count));
    let tree = accepted(source.as_bytes());

    assert_eq!(tree.nodes().len(), 4 + count * 2);
    assert_eq!(tree.tokens.len(), 3 + count * 2);
    assert_eq!(tree.text(first(&tree, Tag::Name)), b"value");

    let arguments = fields!(tree, first(&tree, Tag::Call), Call { arguments });
    let closing = fields!(tree, arguments, Arguments { closing }).expect("closing parenthesis");
    assert_eq!(closing.get(), tree.tokens.len() - 2);

    accepted(format!("return value{}", ".field".repeat(1000)).as_bytes());
}

#[test]
fn syntax_beyond_the_limit_is_recovered() {
    for (inner, tag) in [("f{}", Tag::Call), ("if elseif", Tag::Missing)] {
        let source = "return ".to_owned() + &nested("(", inner, ")", 254);
        let tree = check(source.as_bytes());

        assert!(exceeds_limit(&tree), "{inner}");
        first(&tree, tag);
    }
}

#[test]
fn functions_beyond_the_limit_leave_no_detached_nodes() {
    for (depth, declaration) in [
        (255, "function f"),
        (255, "local function f"),
        (255, "type function f"),
        (255, "export function f"),
        (255, "@native function f"),
        (255, "@native"),
        (254, "class C function f"),
    ] {
        let source = "do ".repeat(depth) + declaration;

        assert!(exceeds_limit(&check(source.as_bytes())), "{declaration}");
    }
}
