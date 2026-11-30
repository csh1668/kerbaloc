use kerbaloc_core::cfg::{parse, parse_source, serialize, SourceWarning};

#[test]
fn eof_keeps_nested_source_nodes_but_strict_output_still_fails() {
    let text = "Localization\n{\nen-us\n{\n#name = Example\n}\n";
    let source = parse_source(text);
    assert_eq!(
        source.root.children[0].children[0].values,
        [("#name".into(), "Example".into())]
    );
    assert_eq!(
        source.warnings,
        [SourceWarning::UnclosedNode {
            line: 2,
            name: "Localization".into()
        }]
    );
    assert!(parse(text).is_err());
    assert_eq!(parse(&serialize(&source.root)).unwrap(), source.root);
}

#[test]
fn nested_unclosed_nodes_preserve_values_and_duplicate_children() {
    let source = parse_source("N { k = first\nk = second\nC { x = one } C { x = two");
    let node = &source.root.children[0];
    assert_eq!(
        node.values,
        [("k".into(), "first".into()), ("k".into(), "second".into())]
    );
    assert_eq!(node.children.len(), 2);
    assert_eq!(node.children[1].values, [("x".into(), "two".into())]);
    assert_eq!(source.warnings.len(), 2);
}

#[test]
fn unmatched_root_close_stops_before_later_nodes() {
    let text = "N { k = kept }\n}\nN { k = ignored }";
    let source = parse_source(text);
    assert_eq!(source.root.children.len(), 1);
    assert_eq!(source.root.children[0].values[0].1, "kept");
    assert_eq!(
        source.warnings,
        [SourceWarning::UnexpectedClosingBrace { line: 2 }]
    );
    assert!(parse(text).is_err());
}

#[test]
fn stray_tokens_do_not_name_nodes_after_intervening_values() {
    let source = parse_source("discarded\nk = value\n{ child = yes }\n]");
    assert_eq!(source.root.values, [("k".into(), "value".into())]);
    assert_eq!(source.root.children[0].name, "");
    assert_eq!(
        source.warnings,
        [
            SourceWarning::IgnoredToken {
                line: 1,
                token: "discarded".into()
            },
            SourceWarning::IgnoredToken {
                line: 4,
                token: "]".into()
            },
        ]
    );
}

#[test]
fn braces_split_values_before_equals_and_empty_values_survive() {
    let source =
        parse_source("N { x = first { nested = yes } tail = kept\n=\nempty=\n=v\nx=a=b\n}");
    let node = &source.root.children[0];
    assert_eq!(
        node.values,
        [
            ("x".into(), "first".into()),
            ("tail".into(), "kept".into()),
            ("".into(), "".into()),
            ("empty".into(), "".into()),
            ("".into(), "v".into()),
            ("x".into(), "a=b".into()),
        ]
    );
    assert_eq!(node.children[0].name, "");
    assert_eq!(node.children[0].values[0].1, "yes");
    assert!(source.warnings.is_empty());
}

#[test]
fn comments_and_file_bom_follow_config_node_file_loading() {
    let source =
        parse_source("\u{feff}N // node\n{\nurl = https://example.test\nq = \"left//right\"\n}");
    assert_eq!(source.root.children[0].name, "N");
    assert_eq!(
        source.root.children[0].values,
        [
            ("url".into(), "https:".into()),
            ("q".into(), "\"left".into())
        ]
    );
}

#[test]
fn all_line_endings_keep_physical_warning_lines() {
    for ending in ["\n", "\r\n", "\r"] {
        let text = ["N", "{", "x = y", "]"].join(ending);
        let source = parse_source(&text);
        assert_eq!(
            source.warnings,
            [
                SourceWarning::IgnoredToken {
                    line: 4,
                    token: "]".into()
                },
                SourceWarning::UnclosedNode {
                    line: 2,
                    name: "N".into()
                },
            ]
        );
    }
}

#[test]
fn normal_supported_cfg_agrees_with_strict_parser() {
    for text in [
        "",
        "N { key = v }",
        "A\n{\nkey = a = b\nB { k = v }\n}\nA { x = y }",
    ] {
        let source = parse_source(text);
        assert_eq!(source.root, parse(text).unwrap());
        assert!(source.warnings.is_empty());
    }
}
