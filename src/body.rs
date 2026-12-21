//! ノートの本文の直し(ai.body-edit-command・ai.body-edit-frontmatter)と、本文の雛形の見出しとの照合
//! (cli.check-template)。
//!
//! 直しは、本文の中の文字を1か所だけ置き換えるか、本文の最後か見出しの節の終わりに行を足すかの2つだけ。本文の
//! 全部の上書きは置かない(人が書いた部分を消しやすいため)。フロントマターのバイトには触れず、フロントマターの無い
//! ノートにフロントマターを作る直しも断る(列の値は `update`・`--apply` の決まりを通して書くため)。
//! 渡した文字の改行は LF でも CRLF でもよく、ノートの改行に揃えて書く。

use crate::mdtext::{fence_close, fence_open};

/// 1つの直し。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BodyEdit {
    /// 本文の中の `old` を `new` にする(`old` は本文にちょうど1か所)。
    Replace { old: String, new: String },
    /// 本文に行を足す。`under` が無ければ本文の最後、あれば その見出しの節の終わり(節の最後の空でない行の次)。
    Append { text: String, under: Option<String> },
}

/// 直せない理由。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BodyError {
    /// 置き換える文字が空。
    EmptyOld,
    /// 足す文字が空。
    EmptyText,
    /// 置き換える文字が本文に無い。
    NotFound(String),
    /// 置き換える文字が本文に2か所以上ある(数)。
    Many(String, usize),
    /// 見出しが本文に無い。
    NoHeading(String),
    /// 見出しが本文に2つ以上ある(数)。
    ManyHeadings(String, usize),
    /// 直すと、フロントマターの無いノートにフロントマターができる(か、フロントマターの終わりが動く)。
    MakesFrontmatter,
    /// UTF-8 の文字として読めないノート。
    NotText,
}

/// 本文の始まり(バイト位置)。`Source::body` と同じ決め方(フロントマターの閉じの行の次。無ければ先頭)。
pub fn body_offset(bytes: &[u8]) -> Option<usize> {
    let text = std::str::from_utf8(bytes).ok()?;
    let fm = crate::frontmatter::parse(bytes).ok();
    Some(crate::source::markdown::body_start(text, fm.as_ref()))
}

/// ノートの改行: 本文の最初の改行(本文に改行が無ければファイルの最初の改行)が CRLF なら CRLF、ほかは LF。
fn newline_of(body: &str, text: &str) -> &'static str {
    let first = |t: &str| t.find('\n').map(|i| i > 0 && t.as_bytes()[i - 1] == b'\r');
    if first(body).or_else(|| first(text)) == Some(true) {
        "\r\n"
    } else {
        "\n"
    }
}

/// `body` の中の `old` の数(重なる所も数える。重なった2か所を1か所と見ないため)。
fn occurrences(body: &str, old: &str) -> usize {
    let mut n = 0;
    let mut from = 0;
    while let Some(i) = body[from..].find(old) {
        n += 1;
        let at = from + i;
        // 次は、見つけた所の次の文字から探す。
        from = at + body[at..].chars().next().map_or(1, char::len_utf8);
        if from > body.len() {
            break;
        }
    }
    n
}

/// 渡した文字の改行をノートの改行に揃える。
fn with_newline(s: &str, nl: &str) -> String {
    let lf = s.replace("\r\n", "\n");
    if nl == "\n" {
        lf
    } else {
        lf.replace('\n', nl)
    }
}

/// 本文の見出しの1行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heading {
    /// 本文の中の、行の始まりのバイト位置。
    pub at: usize,
    /// 行の終わり(改行を含む)のバイト位置。
    pub end: usize,
    /// 本文の何行目か(1から)。
    pub line: usize,
    /// `#` の数。
    pub level: usize,
    /// 見出しの文字(前後の空白と閉じの `#` を除いたもの)。
    pub title: String,
}

impl Heading {
    /// 比べる形: `#` の並びと見出しの文字(`## やること`)。
    pub fn key(&self) -> String {
        format!("{} {}", "#".repeat(self.level), self.title)
    }
}

/// 1行が ATX の見出し(字下げ3つまで、`#` が1〜6つ、続いて空白か行の終わり)なら (深さ, 見出しの文字)。
fn heading_of(line: &str) -> Option<(usize, String)> {
    let line = line.trim_end_matches(['\r', '\n']);
    let (w, rest) = crate::mdtext::indent_of(line);
    if w > 3 {
        return None;
    }
    let level = rest.chars().take_while(|&c| c == '#').count();
    if !(1..=6).contains(&level) {
        return None;
    }
    let after = &rest[level..];
    if !(after.is_empty() || after.starts_with([' ', '\t'])) {
        return None;
    }
    let mut title = after.trim();
    // 閉じの `#` の並び(前が空白か、見出しの文字が `#` だけのとき)を除く。
    let closed = title.trim_end_matches('#');
    if closed.len() < title.len() && (closed.is_empty() || closed.ends_with([' ', '\t'])) {
        title = closed.trim_end();
    }
    Some((level, title.to_string()))
}

/// 本文の見出し(コードの囲みの中は除く)。
pub fn headings(body: &str) -> Vec<Heading> {
    let mut out = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    let mut at = 0;
    for (i, line) in body.split_inclusive('\n').enumerate() {
        let end = at + line.len();
        let content = line.trim_end_matches(['\r', '\n']);
        match fence {
            Some(f) => {
                if fence_close(content, f) {
                    fence = None;
                }
            }
            None => {
                if let Some(f) = fence_open(content) {
                    fence = Some(f);
                } else if let Some((level, title)) = heading_of(content) {
                    out.push(Heading {
                        at,
                        end,
                        line: i + 1,
                        level,
                        title,
                    });
                }
            }
        }
        at = end;
    }
    out
}

/// `under` に当たる見出し: 見出しの形(`## やること`)なら深さと文字の両方、`#` の無い文字なら見出しの文字だけで比べる。
fn find_heading(body: &str, under: &str) -> Result<Heading, BodyError> {
    let want = heading_of(under.trim());
    let hits: Vec<Heading> = headings(body)
        .into_iter()
        .filter(|h| match &want {
            Some((level, title)) => h.level == *level && h.title == *title,
            None => h.title == under.trim(),
        })
        .collect();
    match hits.len() {
        0 => Err(BodyError::NoHeading(under.to_string())),
        1 => Ok(hits.into_iter().next().unwrap_or_else(|| unreachable!())),
        n => Err(BodyError::ManyHeadings(under.to_string(), n)),
    }
}

/// 1つの直しを本文に当てる。
fn apply_one(body: &str, edit: &BodyEdit, nl: &str) -> Result<String, BodyError> {
    match edit {
        BodyEdit::Replace { old, new } => {
            let old = with_newline(old, nl);
            if old.is_empty() {
                return Err(BodyError::EmptyOld);
            }
            let n = occurrences(body, &old);
            match n {
                0 => Err(BodyError::NotFound(old)),
                1 => Ok(body.replacen(old.as_str(), &with_newline(new, nl), 1)),
                n => Err(BodyError::Many(old, n)),
            }
        }
        BodyEdit::Append { text, under } => {
            let text = with_newline(text, nl);
            let text = text.trim_end_matches(['\r', '\n']);
            if text.trim().is_empty() {
                return Err(BodyError::EmptyText);
            }
            let at = match under {
                None => body.len(),
                Some(u) => {
                    let h = find_heading(body, u)?;
                    // 節の終わり: 次の、同じか浅い見出しの行(無ければ本文の終わり)。
                    let next = headings(body)
                        .into_iter()
                        .find(|x| x.at > h.at && x.level <= h.level)
                        .map_or(body.len(), |x| x.at);
                    // 節の最後の空でない行の次(節が見出しだけなら見出しの行の次)。
                    let mut last = h.end;
                    let mut pos = h.end;
                    for line in body[h.end..next].split_inclusive('\n') {
                        pos += line.len();
                        if !line.trim().is_empty() {
                            last = pos;
                        }
                    }
                    last
                }
            };
            let mut out = String::with_capacity(body.len() + text.len() + 4);
            out.push_str(&body[..at]);
            if at > 0 && !body[..at].ends_with('\n') {
                out.push_str(nl);
            }
            out.push_str(text);
            out.push_str(nl);
            out.push_str(&body[at..]);
            Ok(out)
        }
    }
}

/// ノートのバイトに直しを順に当てた新しいバイト。フロントマター(本文の前)のバイトは変えず、直したあとも本文の
/// 始まりが同じ所にあることを確かめる(ai.body-edit-frontmatter)。
pub fn apply(bytes: &[u8], edits: &[BodyEdit]) -> Result<Vec<u8>, BodyError> {
    let text = std::str::from_utf8(bytes).map_err(|_| BodyError::NotText)?;
    let start = body_offset(bytes).ok_or(BodyError::NotText)?;
    let nl = newline_of(&text[start..], text);
    let mut body = text[start..].to_string();
    for e in edits {
        body = apply_one(&body, e, nl)?;
    }
    // フロントマターの閉じの行に改行が無い(ファイルが `---` で終わる)ノートに足すときは、閉じの行を改行で終える。
    // フロントマターの中のバイトは変えず、本文の始まりは改行の分だけ後ろになる。
    let mut expect = start;
    if start > 0 && !text[..start].ends_with('\n') && !body.is_empty() {
        body.insert_str(0, nl);
        expect += nl.len();
    }
    let mut out = text.as_bytes()[..start].to_vec();
    out.extend_from_slice(body.as_bytes());
    if body_offset(&out) != Some(expect) {
        return Err(BodyError::MakesFrontmatter);
    }
    Ok(out)
}

/// 雛形と比べた問題(cli.check-template)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TemplateProblem {
    /// 雛形の見出しがノートに無い(見出しの形 `## メモ`)。
    Missing(String),
    /// 雛形の見出しはあるが、雛形と同じ順に並んでいない(見出しの形と、ノートの本文の何行目か)。
    Order(String, usize),
}

/// 雛形の見出しのうち、比べるもの: 雛形の変数(`{{…}}`・`<%…%>`)を含む見出しは除く(ノートごとに文字が変わるため)。
pub fn template_headings(template_body: &str) -> Vec<String> {
    headings(template_body)
        .into_iter()
        .filter(|h| !(h.title.contains("{{") || h.title.contains("<%")))
        .map(|h| h.key())
        .collect()
}

/// ノートの本文が雛形の見出しを、雛形と同じ順に持つか。足した見出しと節の中身は問わない。
/// 雛形の見出しとノートの見出しの、順を保って当たる最も長い並び(LCS。同じ長さなら雛形の前の見出しを当てる)を
/// 取り、当たらなかった雛形の見出しは、ノートの当たっていない同じ見出しがあれば順の違い(その行)、無ければ欠け。
pub fn template_problems(note_body: &str, template: &[String]) -> Vec<TemplateProblem> {
    let note: Vec<(String, usize)> = headings(note_body)
        .iter()
        .map(|h| (h.key(), h.line))
        .collect();
    let (t, n) = (template.len(), note.len());
    // lcs[i][j]: template[i..] と note[j..] の LCS の長さ。
    let mut lcs = vec![vec![0usize; n + 1]; t + 1];
    for i in (0..t).rev() {
        for j in (0..n).rev() {
            lcs[i][j] = if template[i] == note[j].0 {
                lcs[i + 1][j + 1] + 1
            } else {
                lcs[i + 1][j].max(lcs[i][j + 1])
            };
        }
    }
    let mut matched = vec![false; t];
    let mut used = vec![false; n];
    let (mut i, mut j) = (0, 0);
    while i < t && j < n {
        if template[i] == note[j].0 {
            matched[i] = true;
            used[j] = true;
            i += 1;
            j += 1;
        } else if lcs[i][j + 1] == lcs[i][j] {
            // 雛形の見出しを残せるなら、ノートの見出しを飛ばす(雛形の前の見出しを当てる)。
            j += 1;
        } else {
            i += 1;
        }
    }
    let mut out = Vec::new();
    for (k, want) in template.iter().enumerate() {
        if matched[k] {
            continue;
        }
        match note
            .iter()
            .zip(&mut used)
            .find(|((key, _), u)| key == want && !**u)
        {
            Some(((_, line), u)) => {
                *u = true;
                out.push(TemplateProblem::Order(want.clone(), *line));
            }
            None => out.push(TemplateProblem::Missing(want.clone())),
        }
    }
    out
}
