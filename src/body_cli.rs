//! `--edit-body <ファイル>`(ai.body-edit-command・ai.body-edit-frontmatter・ai.body-write): JSON の直しの並びを読み、
//! 全部を確かめてから、`--yes` なら書き、無ければ本文の差分だけを出す。`--propose <理由>` は AI の書き込みで、設定
//! `ai.write` に `"*"` か `"_body"` があるときだけ書く(無ければ案にせず何も書かない。ai.body-write)。
//!
//! 1つの直しの形: `{"path": …, "_rev": …(あれば), "replace": 文字, "with": 文字}` か
//! `{"path": …, "_rev": …(あれば), "append": 文字, "under": 見出し(あれば)}`。
//! 書くのは、読んだときのファイルの中身のハッシュが今も同じときだけ(`Source::replace_unit`)。

use super::{
    apply, check_paths, fail, find_note, load_config, open_target, resolve_table, row_path,
    Options, LOAD_BUDGET,
};
use crate::diff::{diff, DiffLine};
use mdgrid::body::{self, BodyEdit, BodyError};
use mdgrid::config;
use mdgrid::i18n::Msg;
use mdgrid::source::{content_hash, RowId};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// 本文を表す `ai.write` の名前(ai.body-write)。
pub(crate) const BODY_COLUMN: &str = "_body";

/// 読んだ1つの直し。
struct Item {
    /// 何番目か(1から)。
    n: usize,
    path: String,
    rev: Option<String>,
    edit: BodyEdit,
}

/// 直しの並びを読む。読めなければ理由。
fn read_items(text: &str) -> Result<Vec<Item>, Vec<String>> {
    let v: serde_json::Value =
        serde_json::from_str(text).map_err(|e| vec![Msg::ApplyBadJson.fill(&[&e])])?;
    let Some(list) = v.as_array() else {
        return Err(vec![Msg::BodyEditNotArray.text().to_string()]);
    };
    let mut out = Vec::new();
    let mut bad = Vec::new();
    for (i, x) in list.iter().enumerate() {
        let n = i + 1;
        let s = |k: &str| x.get(k).and_then(serde_json::Value::as_str);
        let known = |k: &String| {
            ["path", "_rev", "replace", "with", "append", "under"].contains(&k.as_str())
        };
        let edit = match (s("path"), s("replace"), s("with"), s("append")) {
            _ if !x.as_object().is_some_and(|o| o.keys().all(known)) => None,
            (Some(_), Some(old), Some(new), None) if x.get("under").is_none() => {
                Some(BodyEdit::Replace {
                    old: old.to_string(),
                    new: new.to_string(),
                })
            }
            (Some(_), None, None, Some(text)) => match x.get("under") {
                None | Some(serde_json::Value::Null) => Some(BodyEdit::Append {
                    text: text.to_string(),
                    under: None,
                }),
                Some(serde_json::Value::String(u)) => Some(BodyEdit::Append {
                    text: text.to_string(),
                    under: Some(u.clone()),
                }),
                Some(_) => None,
            },
            _ => None,
        };
        let rev = match x.get("_rev") {
            None | Some(serde_json::Value::Null) => Some(None),
            Some(serde_json::Value::String(r)) => Some(Some(r.clone())),
            Some(_) => None,
        };
        match (edit, rev) {
            (Some(edit), Some(rev)) => out.push(Item {
                n,
                path: s("path").unwrap_or_default().to_string(),
                rev,
                edit,
            }),
            _ => bad.push(Msg::BodyEditBadItem.fill(&[&n])),
        }
    }
    if bad.is_empty() {
        Ok(out)
    } else {
        Err(bad)
    }
}

/// 直せない理由の文。
fn error_text(n: usize, label: &str, e: &BodyError) -> String {
    match e {
        BodyError::EmptyOld | BodyError::EmptyText => Msg::BodyEditEmpty.fill(&[&n, &label]),
        BodyError::NotFound(s) => Msg::BodyEditNotFound.fill(&[&n, &label, &one_line(s)]),
        BodyError::Many(s, k) => Msg::BodyEditMany.fill(&[&n, &label, &one_line(s), k]),
        BodyError::NoHeading(h) => Msg::BodyEditNoHeading.fill(&[&n, &label, &one_line(h)]),
        BodyError::ManyHeadings(h, k) => {
            Msg::BodyEditManyHeadings.fill(&[&n, &label, &one_line(h), k])
        }
        BodyError::MakesFrontmatter => Msg::BodyEditFrontmatter.fill(&[&n, &label]),
        BodyError::NotText => Msg::BodyEditNotText.fill(&[&n, &label]),
    }
}

/// 理由に出す文字(改行は `\n` の2文字にし、長ければ切る)。
fn one_line(s: &str) -> String {
    let flat = s.replace("\r\n", "\n").replace('\n', "\\n");
    if flat.chars().count() > 60 {
        flat.chars().take(60).collect::<String>() + "…"
    } else {
        flat
    }
}

/// 1つのノートの直し: 行、読んだときの中身のハッシュ、新しい中身、差分の前後。
struct Planned {
    row: RowId,
    hash: [u8; 32],
    before: Vec<u8>,
    after: Vec<u8>,
}

/// `--edit-body`。理由が1つでもあれば何も書かずに終了コード 2。書けなかったノート(外で変わった等)は終了コード 1。
pub(crate) fn edit_body_file(
    paths: &[PathBuf],
    opts: &Options,
    file: &Path,
    yes: bool,
    propose: Option<&str>,
) -> ExitCode {
    if opts.readonly {
        return fail(Msg::BodyEditReadonly.text());
    }
    if let Err(e) = check_paths(paths) {
        return fail(&e);
    }
    let text = if file == Path::new("-") {
        mdgrid::textfile::read_stdin_text()
    } else {
        mdgrid::textfile::read_text(file)
    };
    let text = match text {
        Ok(t) => t,
        Err(e) => return fail(&Msg::ApplyUnreadable.fill(&[&file.display(), &e])),
    };
    let items = match read_items(&text) {
        Ok(i) => i,
        Err(problems) => {
            for p in &problems {
                eprintln!("mdgrid: {p}");
            }
            return fail(Msg::ApplyProblems.text());
        }
    };
    let target = match open_target(paths, opts.view.as_deref()) {
        Ok(t) => t,
        Err(e) => return fail(&e),
    };
    let (config, warnings) = match load_config(opts.config.as_deref(), config::config_path()) {
        Ok(c) => c,
        Err(e) => return fail(&e),
    };
    for w in &warnings {
        eprintln!("mdgrid: {w}");
    }
    let (resolved, warns) = resolve_table(&config, paths, opts);
    for w in &warns {
        eprintln!("mdgrid: {w}");
    }
    // ai.body-write: AI の書き込みは、本文を任せた台帳でだけ書く(任せていなければ案にせずに断る)。
    if propose.is_some()
        && !resolved
            .ai_write
            .iter()
            .any(|c| c == "*" || c == BODY_COLUMN)
    {
        return fail(Msg::BodyEditNotAllowed.text());
    }
    let mut src = target.src;
    while !src.load(LOAD_BUDGET).done {}
    let rows: std::collections::HashMap<String, RowId> = src
        .rows()
        .into_iter()
        .map(|r| {
            let (file, at) = src.locate(&r);
            (file.to_string_lossy().into_owned() + &at, r)
        })
        .collect();
    // 行の名前(書くあいだも引けるよう、先に全部の行で作っておく)。
    let labels: std::collections::HashMap<RowId, String> = src
        .rows()
        .into_iter()
        .map(|r| (r.clone(), row_path(paths, src.as_ref(), &r)))
        .collect();
    let label = |r: &RowId| labels.get(r).cloned().unwrap_or_else(|| r.0.clone());
    // 行ごとに、直しを読んだ順にまとめる(1つのノートへの直しは続けて当てる)。
    let mut order: Vec<RowId> = Vec::new();
    let mut by_row: std::collections::HashMap<RowId, Vec<&Item>> = std::collections::HashMap::new();
    let mut problems: Vec<String> = Vec::new();
    for item in &items {
        match find_note(paths, &rows, &item.path) {
            apply::Found::Row(r) => {
                if !by_row.contains_key(&r) {
                    order.push(r.clone());
                }
                by_row.entry(r).or_default().push(item);
            }
            apply::Found::Missing => {
                problems.push(Msg::BodyEditUnknownPath.fill(&[&item.n, &item.path]));
            }
            apply::Found::Ambiguous => {
                problems.push(Msg::ApplyAmbiguousPath.fill(&[&item.n, &item.path]));
            }
        }
    }
    let mut planned: Vec<Planned> = Vec::new();
    for row in &order {
        let list = &by_row[row];
        let name = label(row);
        // ai.body-edit-frontmatter: 本文の無い行(.csv・.tsv の台帳)は直さない。
        if !src.notes() {
            for it in list {
                problems.push(Msg::BodyEditNoBody.fill(&[&it.n, &name]));
            }
            continue;
        }
        // cli.apply-stale-row と同じ: 書き出したあとに変わった行は直さない。
        let rev = mdgrid::print::row_rev(src.as_ref(), row);
        let stale: Vec<&&Item> = list
            .iter()
            .filter(|it| it.rev.as_ref().is_some_and(|r| *r != rev))
            .collect();
        if !stale.is_empty() {
            for it in stale {
                problems.push(Msg::BodyEditStale.fill(&[&it.n, &name]));
            }
            continue;
        }
        let before = match src.unit_bytes(row) {
            Ok(b) => b,
            Err(e) => {
                problems.push(format!("{name}: {e}"));
                continue;
            }
        };
        // 1つずつ当てて、直せない直しの番号を理由に添える。
        let mut after = before.clone();
        let mut ok = true;
        for it in list {
            match body::apply(&after, std::slice::from_ref(&it.edit)) {
                Ok(next) => after = next,
                Err(e) => {
                    problems.push(error_text(it.n, &name, &e));
                    ok = false;
                    break;
                }
            }
        }
        if ok && after != before {
            planned.push(Planned {
                row: row.clone(),
                hash: content_hash(&before),
                before,
                after,
            });
        }
    }
    if !problems.is_empty() {
        for p in &problems {
            eprintln!("mdgrid: {p}");
        }
        return fail(Msg::ApplyProblems.text());
    }
    if planned.is_empty() {
        eprintln!("mdgrid: {}", Msg::ApplyNoChanges.text());
        return ExitCode::SUCCESS;
    }
    if !yes && propose.is_none() {
        let mut out = String::new();
        for p in &planned {
            let name = label(&p.row);
            out.push_str(&format!("--- {name}\n+++ {name}\n"));
            for l in diff(&p.before, &p.after) {
                match l {
                    DiffLine::Same(t) => out.push_str(&format!(" {t}\n")),
                    DiffLine::Del(t) => out.push_str(&format!("-{t}\n")),
                    DiffLine::Add(t) => out.push_str(&format!("+{t}\n")),
                    DiffLine::Gap => out.push_str("@@\n"),
                }
            }
        }
        print!("{out}");
        eprintln!("mdgrid: {}", Msg::ApplyDryRun.fill(&[&planned.len()]));
        return ExitCode::SUCCESS;
    }
    let mut failed = false;
    for p in &planned {
        let name = label(&p.row);
        match src.replace_unit(&p.row, &p.hash, &p.after) {
            Ok(_) => println!("{name}"),
            Err(mdgrid::source::SaveError::Changed) => {
                failed = true;
                eprintln!("mdgrid: {}", Msg::ApplyChangedOutside.fill(&[&name]));
            }
            Err(e) => {
                failed = true;
                eprintln!("mdgrid: {name}: {}", crate::edit::save_error_text(&e));
            }
        }
    }
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

/// cli.check-template: 本文の雛形の見出しと比べた問題の行(`<パス>[:<行>]: _body: <理由>`)を、`(パス, 行, 文)` で返す。
/// 雛形が無い表は Err(理由)。`[new_note] body` が雛形のフォルダなら、どれかの雛形に沿えば問題なし。沿わなければ
/// 問題の少ない雛形(同じ数なら名前の順で先)の問題を、その雛形の名前を添えて返す。
pub(crate) fn template_lines(
    paths: &[PathBuf],
    src: &dyn mdgrid::source::Source,
    rows: &[RowId],
    body_setting: &str,
) -> Result<Vec<(String, usize, String)>, String> {
    use mdgrid::newnote;
    let Some(first) = paths.first() else {
        return Err(Msg::CheckTemplateNone.text().to_string());
    };
    let root = mdgrid::proposals::root_of(first);
    if body_setting.trim().is_empty() {
        return Err(Msg::CheckTemplateNone.text().to_string());
    }
    let choices = newnote::body_choices(&root, body_setting);
    // `.md` の無い雛形のフォルダは、比べる雛形が無い。
    if choices.is_empty()
        && matches!(newnote::body_path(&root, body_setting), Ok(Some(p)) if p.is_dir())
    {
        return Err(Msg::CheckTemplateNone.text().to_string());
    }
    let files: Vec<(Option<String>, String)> = if choices.is_empty() {
        vec![(None, body_setting.to_string())]
    } else {
        choices
            .iter()
            .map(|c| (Some(c.clone()), newnote::body_choice_path(body_setting, c)))
            .collect()
    };
    let mut templates: Vec<(Option<String>, Vec<String>)> = Vec::new();
    for (name, rel) in files {
        let text = match newnote::read_body(&root, &rel) {
            Ok(Some(t)) => t,
            Ok(None) => continue,
            Err(e) => return Err(e),
        };
        let start = body::body_offset(text.as_bytes()).unwrap_or(0);
        templates.push((name, body::template_headings(&text[start..])));
    }
    if templates.is_empty() {
        return Err(Msg::CheckTemplateNone.text().to_string());
    }
    let mut out = Vec::new();
    for row in rows {
        let Some(note_body) = src.body(row) else {
            continue;
        };
        // 本文の前の行の数(問題の行の番号をファイルの行にする)。
        let before = src
            .unit_bytes(row)
            .ok()
            .and_then(|b| {
                let at = body::body_offset(&b)?;
                Some(String::from_utf8_lossy(&b[..at]).matches('\n').count())
            })
            .unwrap_or(0);
        let mut best: Option<(&Option<String>, Vec<body::TemplateProblem>)> = None;
        for (name, heads) in &templates {
            let found = body::template_problems(&note_body, heads);
            if best.as_ref().is_none_or(|(_, b)| found.len() < b.len()) {
                best = Some((name, found));
            }
            if best.as_ref().is_some_and(|(_, b)| b.is_empty()) {
                break;
            }
        }
        let Some((name, found)) = best else {
            continue;
        };
        let path = row_path(paths, src, row);
        let from = name
            .as_ref()
            .map(|n| Msg::TemplateFrom.fill(&[n]))
            .unwrap_or_default();
        for f in found {
            let (line, text) = match f {
                body::TemplateProblem::Missing(h) => (None, Msg::TemplateMissing.fill(&[&h])),
                body::TemplateProblem::Order(h, l) => {
                    (Some(before + l), Msg::TemplateOrder.fill(&[&h]))
                }
            };
            let at = line.map_or(String::new(), |n| format!(":{n}"));
            out.push((
                path.clone(),
                line.unwrap_or(usize::MAX),
                format!("{path}{at}: {BODY_COLUMN}: {text}{from}\n"),
            ));
        }
    }
    Ok(out)
}
