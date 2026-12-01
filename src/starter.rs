//! 台帳のスターター(ST-1〜ST-6): 台帳の見せ方(印 `.mdgrid/workspace.toml`・新しいノートの本文の雛形・見本のノート)の
//! ひとまとまりを、組み込み(リポの `starters/<名前>/`。build.rs が `OUT_DIR/starters.rs` に埋め込む)と、設定の置き場の
//! `starters/<名前>/` から読み、そこから台帳を作る。
//!
//! 形: `starter.toml`(`[name]`・`[description]` に言語の符号の鍵)、`ledger/`(常に写す。台帳の根からの相対パスのまま)、
//! `ledger.<言語>/`(その言語のときに丸ごと代わりに使う。重ねない)、`samples/`・`samples.<言語>/`(見本。頼まれたときだけ。
//! CE-32 の変数を埋めて写す)。組み込みもユーザーのものも同じ `Starter` に読む(組み込みだけの特例を作らない。ST-2)。
//! ノートの形の決まり(スキーマ・lint)は持たない(ST-1)。

use crate::i18n::{Lang, Msg};
use crate::newnote;
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

include!(concat!(env!("OUT_DIR"), "/starters.rs"));

/// 設定の置き場の中の、ユーザーのスターターのフォルダ(ST-3)。
pub const DIR: &str = "starters";
/// 名前と説明のマニフェスト(ST-1)。
pub const MANIFEST: &str = "starter.toml";
/// 印のパス(台帳の根からの相対。WS-7)。
const MARKER: &str = ".mdgrid/workspace.toml";

/// スターターの部分: 常に写す `ledger/` と、頼まれたときだけ写す `samples/`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Ledger,
    Sample,
    /// 付け外しできる部品(starter.option-shape): `options/<名前>.toml`(と `<名前>.<言語>.toml`)の印の断片。
    Option,
}

impl Part {
    /// フォルダの名前(`ledger`・`ledger.ja`・`samples`・`samples.ja`)から部分と言語。ほかの名前は None。
    fn parse(folder: &str) -> Option<(Part, Option<String>)> {
        let (kind, lang) = match folder.split_once('.') {
            Some((k, l)) if !l.is_empty() => (k, Some(l.to_string())),
            Some(_) => return None,
            None => (folder, None),
        };
        let part = match kind {
            "ledger" => Part::Ledger,
            "samples" => Part::Sample,
            // オプションの言語はファイルの名前に書く(フォルダに接尾は付けない)。
            "options" if lang.is_none() => Part::Option,
            _ => return None,
        };
        Some((part, lang))
    }
}

/// どこから来たスターターか。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// 実行ファイルの中(ST-2)。
    Builtin,
    /// 設定の置き場の `starters/<名前>/`(ST-3)。
    User(PathBuf),
}

/// スターターの1つのファイル。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StarterFile {
    pub part: Part,
    /// 言語の変種(`ledger.ja/` なら `ja`)。接尾の無いものは None。
    pub lang: Option<String>,
    /// 台帳の根からの相対パス。
    pub rel: PathBuf,
    pub text: String,
}

/// 台帳のスターター(ST-1)。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Starter {
    /// フォルダの名前(`--starter <名前>` で指す)。
    pub name: String,
    /// 言語の符号 → 見せる名前(`starter.toml` の `[name]`)。
    pub title: BTreeMap<String, String>,
    /// 言語の符号 → 1行の説明(`[description]`)。
    pub description: BTreeMap<String, String>,
    pub files: Vec<StarterFile>,
    pub origin: Origin,
}

impl Starter {
    /// 印の無い `ledger` の変種(接尾の無いものは None)。接尾の無い `ledger/` と、ある言語の `ledger.<言語>/` の
    /// どれにも印が要る(変種は丸ごと差し替えるので、印の無い変種からは印の無い台帳ができるため。ST-1・ST-3)。
    fn missing_marker(&self) -> Option<Option<String>> {
        let mut langs: Vec<Option<String>> = vec![None];
        for f in &self.files {
            if f.part == Part::Ledger && !langs.contains(&f.lang) {
                langs.push(f.lang.clone());
            }
        }
        langs.into_iter().find(|l| {
            !self
                .files
                .iter()
                .any(|f| f.part == Part::Ledger && f.lang == *l && f.rel == Path::new(MARKER))
        })
    }
}

/// 言語の符号 → 文(マニフェストの `[name]`・`[description]`)。
type Words = BTreeMap<String, String>;

/// マニフェストの `[name]`・`[description]` を読む(文字の値だけ。ほかは無視)。読めなければ TOML の誤り。
fn read_manifest(text: &str) -> Result<(Words, Words), toml::de::Error> {
    let t: toml::Table = text.parse()?;
    let words = |key: &str| -> Words {
        t.get(key)
            .and_then(|v| v.as_table())
            .map(|m| {
                m.iter()
                    .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.trim().to_string())))
                    .filter(|(_, s)| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default()
    };
    Ok((words("name"), words("description")))
}

/// 組み込みのスターター(ST-2。名前の順)。build.rs が形を確かめた物なので、ここで落ちることは無い。
pub fn builtin() -> Vec<Starter> {
    BUILTIN
        .iter()
        .map(|b| {
            let (title, description) = read_manifest(b.manifest).unwrap_or_default();
            let files = b
                .files
                .iter()
                .filter_map(|f| {
                    let (part, lang) = Part::parse(f.part)?;
                    Some(StarterFile {
                        part,
                        lang,
                        rel: f.rel.split('/').collect(),
                        text: f.text.to_string(),
                    })
                })
                .collect();
            Starter {
                name: b.name.to_string(),
                title,
                description,
                files,
                origin: Origin::Builtin,
            }
        })
        .collect()
}

/// CLI-3 の形の警告「ファイル: 項目の道筋: 理由」。
fn warn(file: &str, path: &str, reason: String) -> String {
    Msg::SettingWarn.fill(&[&file, &path, &reason])
}

/// ユーザーのスターターを1つ読む(ST-3)。`dir` は `starters/<名前>/`。読めなければ警告の文(CLI-3 の形)。
/// シンボリックリンクはたどらない(設定の置き場から外のファイルを読ませない)。
pub fn read_user(dir: &Path) -> Result<Starter, String> {
    let name = dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_string();
    let label = format!("{DIR}/{name}");
    let mut title = BTreeMap::new();
    let mut description = BTreeMap::new();
    let manifest = dir.join(MANIFEST);
    let mlabel = format!("{label}/{MANIFEST}");
    if manifest.is_file() {
        // 読めないファイルは「starters/<名前>: <中の相対パス>: 理由」(印の無いときと同じ形)。
        let text = crate::textfile::read_text(&manifest)
            .map_err(|_| warn(&label, MANIFEST, Msg::StarterNotText.text().to_string()))?;
        match read_manifest(&text) {
            Ok((t, d)) => {
                title = t;
                description = d;
            }
            Err(e) => {
                let (line, msg) = crate::config::toml_error(&text, &e);
                let at = line.map(|l| format!("line {l}")).unwrap_or_default();
                return Err(warn(&mlabel, &at, Msg::StarterBadToml.fill(&[&msg])));
            }
        }
    }
    let mut files = Vec::new();
    let mut parts: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| warn(&label, "", e.to_string()))?
        .filter_map(|e| Some(e.ok()?.path()))
        .collect();
    parts.sort();
    for p in parts {
        let Some((part, lang)) = p.file_name().and_then(|s| s.to_str()).and_then(Part::parse)
        else {
            continue;
        };
        if !p.is_dir() || is_link(&p) {
            continue;
        }
        let mut found = Vec::new();
        walk(&p, &p, &mut found);
        found.sort();
        for rel in found {
            if rel.components().any(|c| !matches!(c, Component::Normal(_))) {
                continue;
            }
            let full = p.join(&rel);
            let text = crate::textfile::read_text(&full).map_err(|_| {
                warn(
                    &label,
                    &rel_str(&p.strip_prefix(dir).unwrap_or(&p).join(&rel)),
                    Msg::StarterNotText.text().to_string(),
                )
            })?;
            files.push(StarterFile {
                part,
                lang: lang.clone(),
                rel,
                text,
            });
        }
    }
    let s = Starter {
        name,
        title,
        description,
        files,
        origin: Origin::User(dir.to_path_buf()),
    };
    if let Some(lang) = s.missing_marker() {
        let part = match lang {
            None => "ledger".to_string(),
            Some(l) => format!("ledger.{l}"),
        };
        return Err(warn(
            &label,
            &format!("{part}/{MARKER}"),
            Msg::StarterNoLedger.text().to_string(),
        ));
    }
    Ok(s)
}

fn is_link(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

/// `dir` の下のふつうのファイルを `base` からの相対パスで集める(リンクはたどらず、フォルダは下へ。FIFO などの
/// ファイルでないものは読まない)。
fn walk(base: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if is_link(&p) {
            continue;
        }
        if p.is_dir() {
            walk(base, &p, out);
        } else if p.is_file() {
            if let Ok(rel) = p.strip_prefix(base) {
                out.push(rel.to_path_buf());
            }
        }
    }
}

/// パスを `/` 区切りの文字にする(警告に出す)。
fn rel_str(p: &Path) -> String {
    p.iter()
        .map(|c| c.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// 一覧(ST-3): 設定の置き場 `config_dir` の `starters/` のユーザーのスターターを名前の順に先に、組み込みを後に。
/// 同じ名前はユーザーのものだけを出す。読めないものは警告にして飛ばす。置き場が無くても組み込みを出す。
pub fn list(config_dir: Option<&Path>) -> (Vec<Starter>, Vec<String>) {
    let mut warns = Vec::new();
    let mut out = Vec::new();
    if let Some(dir) = config_dir.map(|d| d.join(DIR)) {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            // スターターのフォルダそのものはリンクでもよい(設定の置き場は自分のもので、dotfiles がリンクで置く形がある)。
            // `.git` のような隠しフォルダは見ない。
            let mut dirs: Vec<PathBuf> = rd
                .filter_map(|e| Some(e.ok()?.path()))
                .filter(|p| {
                    p.is_dir()
                        && !p
                            .file_name()
                            .and_then(|n| n.to_str())
                            .is_some_and(|n| n.starts_with('.'))
                })
                .collect();
            dirs.sort();
            for d in dirs {
                match read_user(&d) {
                    Ok(s) => out.push(s),
                    Err(w) => warns.push(w),
                }
            }
        }
    }
    for b in builtin() {
        if !out.iter().any(|s| s.name == b.name) {
            out.push(b);
        }
    }
    (out, warns)
}

/// オプションのファイルの名前(`ai.toml`・`ai.ja.toml`)から、オプションの名前と言語。`.toml` でなければ None。
fn option_of(rel: &Path) -> Option<(String, Option<String>)> {
    if rel.components().count() != 1 {
        return None;
    }
    let stem = rel.to_str()?.strip_suffix(".toml")?;
    match stem.split_once('.') {
        Some((n, l)) if !n.is_empty() && !l.is_empty() => {
            Some((n.to_string(), Some(l.to_string())))
        }
        Some(_) => None,
        None if !stem.is_empty() => Some((stem.to_string(), None)),
        None => None,
    }
}

/// スターターの持つオプションの名前(名前の順。starter.option-shape)。
pub fn option_names(s: &Starter) -> Vec<String> {
    let mut out: Vec<String> = s
        .files
        .iter()
        .filter(|f| f.part == Part::Option)
        .filter_map(|f| option_of(&f.rel).map(|(n, _)| n))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// `part` の、台帳の根からの相対パス `rel` のファイル(その言語の変種があればそれ、無ければ接尾の無いもの)。
fn ledger_file<'a>(s: &'a Starter, lang: &str, rel: &Path) -> Option<&'a StarterFile> {
    let has_variant = s
        .files
        .iter()
        .any(|f| f.part == Part::Ledger && f.lang.as_deref() == Some(lang));
    let want = has_variant.then_some(lang);
    s.files
        .iter()
        .find(|f| f.part == Part::Ledger && f.lang.as_deref() == want && f.rel == rel)
}

/// スターターの `ledger/` のファイルの文(本文の雛形など。starter.layer-files)。
pub fn ledger_text(s: &Starter, lang: &str, rel: &Path) -> Option<String> {
    ledger_file(s, lang, rel).map(|f| f.text.clone())
}

/// 台帳の印の下に重ねる元(starter.layer-marker): スターターの印(その言語の変種)に、オプションの断片を
/// `options` の順に重ねた表。スターターに無いオプションの名前を一緒に返す(呼ぶ側が警告する)。
pub fn base_marker(s: &Starter, lang: &str, options: &[String]) -> (toml::Table, Vec<String>) {
    let mut base: toml::Table = ledger_file(s, lang, Path::new(MARKER))
        .and_then(|f| f.text.parse().ok())
        .unwrap_or_default();
    let mut unknown = Vec::new();
    for name in options {
        let pick = |want: Option<&str>| {
            s.files.iter().find(|f| {
                f.part == Part::Option
                    && option_of(&f.rel).is_some_and(|(n, l)| n == *name && l.as_deref() == want)
            })
        };
        match pick(Some(lang)).or_else(|| pick(None)) {
            Some(f) => {
                if let Ok(t) = f.text.parse::<toml::Table>() {
                    merge(&mut base, &t);
                }
            }
            None => unknown.push(name.clone()),
        }
    }
    (base, unknown)
}

/// `over` を `base` の上に重ねる(starter.layer-own-wins・starter.layer-tables): 表は項目ごとに重ね、同じ項目は
/// `over` が勝つ。`table` と `views` の並びは `name` で突き合わせ、同じ名前は項目ごとに重ね、`over` にだけある
/// ものは後ろに足す。ほかの並びと値は丸ごと `over` のものにする。
pub fn merge(base: &mut toml::Table, over: &toml::Table) {
    for (k, v) in over {
        match (base.get_mut(k), v) {
            (Some(toml::Value::Table(a)), toml::Value::Table(b)) => merge(a, b),
            (Some(toml::Value::Array(a)), toml::Value::Array(b))
                if (k == "table" || k == "views") && named(a) && named(b) =>
            {
                for item in b {
                    let (Some(bt), Some(name)) = (item.as_table(), name_of(item)) else {
                        continue;
                    };
                    match a.iter_mut().find(|x| name_of(x) == Some(name)) {
                        Some(toml::Value::Table(at)) => merge(at, bt),
                        _ => a.push(item.clone()),
                    }
                }
            }
            _ => {
                base.insert(k.clone(), v.clone());
            }
        }
    }
}

fn name_of(v: &toml::Value) -> Option<&str> {
    v.as_table()?.get("name")?.as_str()
}

/// 並びの全部が、`name` を持つ表か。
fn named(a: &[toml::Value]) -> bool {
    a.iter().all(|v| name_of(v).is_some())
}

/// 名前で引く。
pub fn find<'a>(list: &'a [Starter], name: &str) -> Option<&'a Starter> {
    list.iter().find(|s| s.name == name)
}

/// 今の言語の(名前, 説明)。その言語が無ければ英語、それも無ければ(フォルダの名前, 空)。
pub fn describe(s: &Starter, lang: Lang) -> (String, String) {
    let pick = |m: &BTreeMap<String, String>| {
        m.get(lang.code())
            .or_else(|| m.get(Lang::En.code()))
            .cloned()
    };
    (
        pick(&s.title).unwrap_or_else(|| s.name.clone()),
        pick(&s.description).unwrap_or_default(),
    )
}

/// `lang` で写すファイル(ST-1): 部分ごとに `<部分>.<言語>/` があればそれだけ、無ければ接尾の無いもの。
/// 見本は `with_samples` のときだけ。
fn picked(s: &Starter, lang: Lang, with_samples: bool) -> Vec<&StarterFile> {
    let parts: &[Part] = if with_samples {
        &[Part::Ledger, Part::Sample]
    } else {
        &[Part::Ledger]
    };
    let code = lang.code();
    let mut out = Vec::new();
    for part in parts {
        let has_lang = s
            .files
            .iter()
            .any(|f| f.part == *part && f.lang.as_deref() == Some(code));
        out.extend(s.files.iter().filter(|f| {
            f.part == *part
                && if has_lang {
                    f.lang.as_deref() == Some(code)
                } else {
                    f.lang.is_none()
                }
        }));
    }
    out
}

/// スターターから台帳を作る(ST-4)。`root` が無ければ作る。書く先に同じパスのファイルが1つでもあれば、どれも書かずに
/// 理由(WS-7 と同じ `WsInitExists`)。`ledger/` は素のまま、`samples/` は CE-32 の変数(`today_now` は
/// `clock::today_now` の(今日の日数, 地域の秒))を埋めて書く。作ったファイルのパスを返す。
pub fn create(
    root: &Path,
    s: &Starter,
    lang: Lang,
    with_samples: bool,
    today_now: (i64, i64),
) -> Result<Vec<PathBuf>, String> {
    let files = picked(s, lang, with_samples)
        .into_iter()
        .map(|f| (f.rel.clone(), f.text.clone(), f.part == Part::Sample))
        .collect();
    write_all(root, files, today_now)
}

/// スターターを元にする台帳を作る(starter.follow-init): `ledger/` を写す代わりに、印に `starter = "<名前>"`
/// (と `options`・`starter_lang`)だけを書く。雛形は写さない(台帳に無ければスターターのものが効く。
/// starter.layer-files)。見本は `create` と同じに書く。スターターに無いオプションがあれば、何も書かずに理由。
pub fn create_following(
    root: &Path,
    s: &Starter,
    lang: Lang,
    options: &[String],
    with_samples: bool,
    today_now: (i64, i64),
) -> Result<Vec<PathBuf>, String> {
    let known = option_names(s);
    if let Some(o) = options.iter().find(|o| !known.contains(o)) {
        return Err(Msg::StarterOptionUnknown.fill(&[o, &s.name]));
    }
    let mut files = vec![(
        PathBuf::from(MARKER),
        following_marker(s, lang, options),
        false,
    )];
    files.extend(
        picked(s, lang, with_samples)
            .into_iter()
            .filter(|f| f.part == Part::Sample)
            .map(|f| (f.rel.clone(), f.text.clone(), true)),
    );
    write_all(root, files, today_now)
}

/// スターターを元にする印の文(starter.follow-init)。先頭に、下に書いた項目が勝つことを言うコメントを1行置く。
/// 言語の変種を持つスターターでは、作ったときの言語を `starter_lang` に書く(starter.follow-lang。別の言語の
/// 端末で開いても、表とビューの名前が変わらないように)。
fn following_marker(s: &Starter, lang: Lang, options: &[String]) -> String {
    let quote = |v: &str| toml::Value::String(v.to_string()).to_string();
    let mut out = format!(
        "# {}
",
        Msg::StarterFollowHead.fill(&[&s.name])
    );
    out.push_str(&format!(
        "starter = {}
",
        quote(&s.name)
    ));
    if !options.is_empty() {
        let list: Vec<String> = options.iter().map(|o| quote(o)).collect();
        out.push_str(&format!(
            "options = [{}]
",
            list.join(", ")
        ));
    }
    let has_variant = s.files.iter().any(|f| match f.part {
        Part::Ledger => f.lang.is_some(),
        Part::Option => option_of(&f.rel).is_some_and(|(_, l)| l.is_some()),
        Part::Sample => false,
    });
    if has_variant {
        out.push_str(&format!(
            "starter_lang = {}
",
            quote(lang.code())
        ));
    }
    out
}

/// (台帳の根からの相対パス, 文, 見本か)を書く。書く先に同じパスのファイルが1つでもあれば、どれも書かない。
/// 見本は CE-32 の変数を埋める。
fn write_all(
    root: &Path,
    files: Vec<(PathBuf, String, bool)>,
    today_now: (i64, i64),
) -> Result<Vec<PathBuf>, String> {
    if root.exists() && !root.is_dir() {
        return Err(Msg::StarterNotFolder.fill(&[&root.display()]));
    }
    let mut plan = Vec::new();
    for (rel, text, sample) in files {
        let p = root.join(&rel);
        if p.exists() || is_link(&p) {
            return Err(Msg::WsInitExists.fill(&[&p.display()]));
        }
        // 途中のフォルダがリンクなら書かない(既にある根の中の `Tasks -> どこか` を create_dir_all がたどり、台帳の外に
        // 書いてしまうため)。
        let mut acc = root.to_path_buf();
        for c in rel.parent().into_iter().flat_map(Path::components) {
            acc.push(c);
            if is_link(&acc) {
                return Err(Msg::StarterLink.fill(&[&acc.display()]));
            }
        }
        plan.push((p, rel, text, sample));
    }
    std::fs::create_dir_all(root).map_err(|e| format!("{}: {e}", root.display()))?;
    let (today, now) = today_now;
    let minutes = now.rem_euclid(86_400) / 60;
    let mut made = Vec::new();
    for (p, rel, text, sample) in plan {
        let text = if sample {
            let name = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_string();
            let folder = rel.parent().map(rel_str).unwrap_or_default();
            newnote::expand_ids(
                &text,
                &newnote::Vars {
                    today,
                    minutes,
                    name,
                    folder,
                },
                &newnote::Ids::new(),
            )
        } else {
            text
        };
        newnote::create(&p, text.as_bytes()).map_err(|e| format!("{}: {e}", p.display()))?;
        made.push(p);
    }
    Ok(made)
}

#[cfg(test)]
#[path = "test_starter_unit.rs"]
mod tests;

#[cfg(test)]
#[path = "test_starter_more_unit.rs"]
mod tests_more;
