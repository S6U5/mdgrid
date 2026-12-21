//! [ai.body-edit-command][ai.body-edit-frontmatter][cli.check-template] 本文の直しと見出しの照合(mdgrid::body)。

use crate::body::{
    apply, headings, template_headings, template_problems, BodyEdit, BodyError, TemplateProblem,
};

fn replace(old: &str, new: &str) -> BodyEdit {
    BodyEdit::Replace {
        old: old.into(),
        new: new.into(),
    }
}

fn append(text: &str, under: Option<&str>) -> BodyEdit {
    BodyEdit::Append {
        text: text.into(),
        under: under.map(Into::into),
    }
}

#[test]
fn crlf_notes_keep_crlf() {
    // [utest -> req~ai.body-edit-command~1] CRLF のノートに LF の文字で足す・置き換える → CRLF のまま書く。
    let note = b"---\r\na: 1\r\n---\r\n## Log\r\nx\r\n";
    let out = apply(
        note,
        &[append("y\nz", Some("## Log")), replace("x\n", "w\n")],
    )
    .unwrap();
    assert_eq!(out, b"---\r\na: 1\r\n---\r\n## Log\r\nw\r\ny\r\nz\r\n");
}

#[test]
fn append_to_a_body_without_a_last_newline() {
    // [utest -> req~ai.body-edit-command~1] 本文の最後に改行が無い → 改行を足してから行を足す。
    assert_eq!(apply(b"a", &[append("b", None)]).unwrap(), b"a\nb\n");
}

#[test]
fn under_matches_the_title_or_the_heading_line() {
    // [utest -> req~ai.body-edit-command~1] under は見出しの行(深さも比べる)か、`#` の無い見出しの文字。閉じの `#` は除く。
    let note = b"# Log #\nx\n## Log\ny\n";
    assert_eq!(
        apply(note, &[append("z", Some("## Log"))]).unwrap(),
        b"# Log #\nx\n## Log\ny\nz\n"
    );
    // 深さ1の節は、深い見出し(## Log)の手前ではなく、同じか浅い見出しまで続く。
    assert_eq!(
        apply(note, &[append("z", Some("# Log"))]).unwrap(),
        b"# Log #\nx\n## Log\ny\nz\n"
    );
    assert_eq!(
        apply(note, &[append("z", Some("Log"))]),
        Err(BodyError::ManyHeadings("Log".into(), 2))
    );
}

#[test]
fn a_section_with_only_its_heading() {
    // [utest -> req~ai.body-edit-command~1] 見出しだけの節 → 見出しの行の次に足す。
    assert_eq!(
        apply(b"## A\n\n## B\n", &[append("x", Some("## A"))]).unwrap(),
        b"## A\nx\n\n## B\n"
    );
}

#[test]
fn a_bom_note_cannot_gain_front_matter() {
    // [utest -> req~ai.body-edit-frontmatter~1] BOM で始まるフロントマターの無いノートでも、フロントマターを作らない。
    let note = "\u{feff}メモ\n".as_bytes();
    assert_eq!(
        apply(note, &[replace("メモ", "---\na: 1\n---\nメモ")]),
        Err(BodyError::MakesFrontmatter)
    );
}

#[test]
fn headings_skip_code_and_compare_with_order() {
    // [utest -> req~cli.check-template~1] コードの囲みの中は見出しにしない。足した見出しは問わず、欠けと順の違いを分ける。
    let body = "## A\n```\n## B\n```\n## C\n## X\n";
    let keys: Vec<String> = headings(body)
        .iter()
        .map(crate::body::Heading::key)
        .collect();
    assert_eq!(keys, ["## A", "## C", "## X"]);
    let tpl = template_headings("## A\n## {{date}}\n## B\n## C\n");
    assert_eq!(tpl, ["## A", "## B", "## C"]);
    assert_eq!(
        template_problems(body, &tpl),
        [TemplateProblem::Missing("## B".into())]
    );
    assert_eq!(
        template_problems("## C\n## A\n", &template_headings("## A\n## C\n")),
        [TemplateProblem::Order("## C".into(), 1)]
    );
}
