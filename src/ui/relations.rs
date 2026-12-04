//! リレーションの画面の側(`impl App` の続き。specs/_history/decidespec/relations/spec.md): リンクの値を名前で見せる(REL-2・REL-10)、
//! リンクの列の候補(REL-3)。行き先の解き方は核の mdgrid::relations。
//!
//! 探す表は、今の表(読み込んだノート)と登録した表(CLI-18)。行き先の解決の結果は覚えておき、読み込んだ
//! ノートの数か登録が変わったら作り直す。

use super::app::App;
use super::list::{Item, List, NONE_LABEL};
use super::listpick::Cand;
use super::native_io::Ask;
use mdgrid::i18n::Msg;
use mdgrid::places::Place;
use mdgrid::relations::{self, Form, Link, Notes, Table};
use mdgrid::source::{NewValue, RowId, Value};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// 行き先の無い `[[…]]`・`[…](…)` の印(REL-10。名前の前。評価できない式の `?` は1字だけで薄い)。
pub(crate) const MISSING_MARK: char = '?';

/// base-view.display-name-everywhere: ある表の列の名前の引き方。今の表は列の見出しと同じ、`.base` の表(印の中の
/// 表も)はその `properties` の displayName、`.base` の無いほかの表はキーのまま(既定の見出し)。
pub(crate) enum Titles {
    Here,
    Base(Box<mdgrid::base::Base>),
    Keys,
}

/// リンクを解くための表と、解いた結果。描くたびに全部の行を作り直さないよう、今の表は読み込みが進んだときと
/// 読み直し・保存のとき(世代)だけ、登録した表は登録が変わったときと世代が変わったときだけ作り直す。
#[derive(Default)]
pub(crate) struct LinkCtx {
    /// 今の表を作ったときの (読み込んだ数, 世代)。
    cur_key: Option<(usize, u64)>,
    /// 登録した表を読んだときの (登録のパス, 世代)。
    reg_key: Option<(Vec<PathBuf>, u64)>,
    /// 今の表(読み込んだノートから)。
    current: Option<Notes>,
    /// 登録した表(フォルダを読んで。今の表と同じフォルダは除く)。
    registered: Vec<Notes>,
    /// ワークスペースの表(登録した表と今の表)。
    tables: Vec<Table>,
    cache: HashMap<(PathBuf, String), Option<PathBuf>>,
}

impl LinkCtx {
    /// 探す表(今の表が先)。
    pub(crate) fn notes(&self) -> Vec<&Notes> {
        self.current.iter().chain(self.registered.iter()).collect()
    }

    /// ワークスペースの表(登録した表と今の表。relations.rename-links で、ほかの表のノートを探すのに使う)。
    pub(crate) fn tables(&self) -> &[Table] {
        &self.tables
    }
}

/// App に持たせる入れ物(描くときにも作り直せるように RefCell)。
#[derive(Default)]
pub(crate) struct Links {
    ctx: RefCell<LinkCtx>,
    /// 世代: 外の変更・保存・登録の変更で進め、解いた結果を捨てる。
    gen: Cell<u64>,
}

impl Links {
    /// 覚えた表と解いた結果を捨てる(次に使うときに作り直す)。
    pub(crate) fn invalidate(&self) {
        self.gen.set(self.gen.get().wrapping_add(1));
    }
}

impl App {
    /// 作り直しが要るなら作る。
    pub(crate) fn with_links<T>(&self, f: impl FnOnce(&mut LinkCtx) -> T) -> T {
        let gen = self.links.gen.get();
        let cur_key = (self.progress.loaded, gen);
        let places = self.link_places();
        let reg_paths: Vec<PathBuf> = places.iter().map(|p| p.path.clone()).collect();
        let mut ctx = self.links.ctx.borrow_mut();
        let mut changed = false;
        if ctx.cur_key != Some(cur_key) {
            let rows = self.src.rows();
            let root = rows.first().and_then(|row| {
                let info = self.src.file(row)?;
                let mut root = PathBuf::from(&row.0);
                for _ in Path::new(&info.path).components() {
                    root.pop();
                }
                Some(root)
            });
            ctx.current = root.as_ref().map(|r| {
                let rels = rows
                    .iter()
                    .filter_map(|x| self.src.file(x).map(|f| f.path))
                    .collect();
                Notes::from_rels(r, rels)
            });
            ctx.cur_key = Some(cur_key);
            changed = true;
        }
        let reg_key = (reg_paths, gen);
        if changed || ctx.reg_key.as_ref() != Some(&reg_key) {
            let tables = self.with_current_table(
                places
                    .iter()
                    .map(|p| Table::new(&p.name, &p.path))
                    .collect(),
            );
            let cur_root = ctx.current.as_ref().map(|n| n.root.clone());
            let cur_dir = self.current_table_dir();
            if ctx.reg_key.as_ref() != Some(&reg_key) {
                // 今の表(読み込んだノート)と同じフォルダは読み直さない。
                ctx.registered = tables
                    .iter()
                    .filter(|t| {
                        Some(&t.dir) != cur_root.as_ref() && Some(&t.dir) != cur_dir.as_ref()
                    })
                    .map(|t| Notes::scan(&t.dir))
                    .collect();
                ctx.reg_key = Some(reg_key);
            }
            ctx.tables = tables;
            ctx.cache.clear();
        }
        f(&mut ctx)
    }

    /// 今の表のフォルダ(実体のパス)。フォルダを1つ開いたならそのフォルダ(`.base` はそのルートフォルダ。
    /// relations::Table::new と同じ)。フォルダを2つ以上開いたときは、読み込んだノートの根。ノートが無ければ None。
    pub(crate) fn current_table_dir(&self) -> Option<PathBuf> {
        // ノートが無ければ表は無い(REL-7 の「表が無い」)。
        let row = self.src.rows().into_iter().next()?;
        if let [one] = self.src.folders().as_slice() {
            return Some(one.clone());
        }
        let info = self.src.file(&row)?;
        let mut root = PathBuf::from(&row.0);
        for _ in Path::new(&info.path).components() {
            root.pop();
        }
        Some(root)
    }

    /// 範囲の表に今の表を足す(REL-5・REL-7)。今の表のフォルダがどれかの表のフォルダ(の下)なら、その表の
    /// ノートとして数えるので足さない。足すときは今の表の名前で。
    pub(crate) fn with_current_table(&self, mut tables: Vec<Table>) -> Vec<Table> {
        if let Some(dir) = self.current_table_dir() {
            let notes: Vec<PathBuf> = self
                .src
                .rows()
                .iter()
                .map(|r| PathBuf::from(&r.0))
                .collect();
            if relations::adds_current(&tables, &dir, &notes) {
                tables.push(Table::new(&self.src.name(), &dir));
            }
        }
        tables
    }

    /// 値の文字のリンクの行き先(REL-1)。リンクでなければ None、リンクで解けなければ Some(None)。
    pub(crate) fn link_target(&self, row: &RowId, s: &str) -> Option<(Link, Option<PathBuf>)> {
        let link = relations::parse(s)?;
        let note = PathBuf::from(&row.0);
        let target = self.with_links(|ctx| {
            let k = (note.clone(), s.to_string());
            if let Some(v) = ctx.cache.get(&k) {
                return v.clone();
            }
            let v = relations::resolve(&link, &note, &ctx.notes());
            ctx.cache.insert(k, v.clone());
            v
        });
        // ただのパスは、在るノートを指すときだけリンク(REL-1)。
        if target.is_none() && matches!(link.form, Form::Path { .. }) {
            return None;
        }
        Some((link, target))
    }

    /// 文字1つの見せ方(REL-2・REL-10)。リンクでなければ None。
    fn link_word(&self, row: &RowId, s: &str) -> Option<String> {
        let (link, target) = self.link_target(row, s)?;
        let mut name = relations::display(&link, target.as_deref());
        // relations.link-display-note-name: 表示の文字(`[[…|表示]]`)が無ければ、ノートの欄と同じ名前の正規表現を当てる。
        if link.alias.is_none() || link.form != Form::Wiki {
            if let Some(re) = self.settings.display.over(&self.display).note_name {
                name = re.apply(&name);
            }
        }
        Some(match target {
            Some(_) => name,
            None => format!("{MISSING_MARK}{name}"),
        })
    }

    /// セルの値のリンクを名前にした文字(REL-2)。リンクを1つも含まなければ None(今までの見せ方)。
    pub(crate) fn link_text(&self, row: &RowId, v: &Value) -> Option<String> {
        match v {
            Value::Str(s) => self.link_word(row, s),
            Value::List(items) => {
                let mut any = false;
                let parts: Vec<String> = items
                    .iter()
                    .map(|x| match x {
                        Value::Str(s) => match self.link_word(row, s) {
                            Some(t) => {
                                any = true;
                                t
                            }
                            None => s.clone(),
                        },
                        other => super::cell::value_plain(other),
                    })
                    .collect();
                any.then(|| format!("[{}]", parts.join(", ")))
            }
            _ => None,
        }
    }

    /// まとまりの見出しと頻度表の値(REL-2): リンクを名前にした文字。`text` は値の文字(リストは要素を `, ` で
    /// つないだもの。settings::group_label・base の見出しと同じ)。`row` はその値を持つ行(相対のリンクを解く元)。
    /// リンクを1つも含まなければ None(今までの見せ方)。
    pub(crate) fn link_label(&self, row: &RowId, text: &str) -> Option<String> {
        if let Some(t) = self.link_word(row, text) {
            return Some(t);
        }
        let parts: Vec<&str> = text.split(", ").collect();
        if parts.len() < 2 {
            return None;
        }
        let mut any = false;
        let shown: Vec<String> = parts
            .iter()
            .map(|p| match self.link_word(row, p) {
                Some(t) => {
                    any = true;
                    t
                }
                None => p.to_string(),
            })
            .collect();
        any.then(|| shown.join(", "))
    }

    /// ためた値のリンクを名前にした文字(REL-2)。
    pub(crate) fn link_text_new(&self, row: &RowId, v: &NewValue) -> Option<String> {
        match v {
            NewValue::Str(s) => self.link_text(row, &Value::Str(s.clone())),
            NewValue::List(items) => self.link_text(
                row,
                &Value::List(items.iter().map(|s| Value::Str(s.clone())).collect()),
            ),
            _ => None,
        }
    }

    /// 列がリンクの列なら、書く形と行き先のフォルダ(REL-3)。
    pub(crate) fn link_column(&self, col: &str) -> Option<(Form, Option<PathBuf>)> {
        let values: Vec<(PathBuf, Value)> = self
            .src
            .rows()
            .into_iter()
            .filter_map(|r| {
                let v = self.src.get(&r, col).value?;
                Some((PathBuf::from(&r.0), v))
            })
            .collect();
        self.with_links(|ctx| relations::link_column(&values, &ctx.notes()))
    }

    /// 書く値(REL-3)。`row` のノートから `target` を指す、`form` の形の値。名前が探す表の全部で1つでなければ、
    /// 取り違えないようにパスで書く。
    /// 形は設定 `edit.link_format`(relations.link-format-setting。`auto` なら `form`)、パスは `edit.link_path`
    /// (relations.link-path-setting)で決める。
    pub(crate) fn link_value(&self, row: &RowId, form: Form, target: &Path) -> String {
        let r = &self.prof.resolved;
        let form = r.link_format.pick(form);
        let path = r.link_path;
        let note = PathBuf::from(&row.0);
        let (unique, root) = self.with_links(|ctx| {
            let notes = ctx.notes();
            let unique = relations::count_name(&relations::file_stem(target), &notes) <= 1;
            (unique, notes.first().map(|n| n.root.clone()))
        });
        // 開いた根からのパスは、根(実体のパス)と同じ形の行き先から数える。
        let real;
        let target = match (path, root.as_ref()) {
            (relations::LinkPath::Absolute, Some(_)) => {
                real = std::fs::canonicalize(target).unwrap_or_else(|_| target.to_path_buf());
                real.as_path()
            }
            _ => target,
        };
        let root = root.unwrap_or_default();
        relations::format_with(form, path, target, &note, &root, unique)
    }

    /// リンクの候補にするノートと書く形(REL-3)。印の children の親を指す列は、値がまだ無くても表のノート
    /// (relations.link-input-children-key。親は同じ表のノートでないと親子に並ばない。書く形は列で使われている形、
    /// 無ければ `[[名前]]`)。ほかの列は、リンクの列(値の多くがリンク)のときに行き先のフォルダのノート。
    /// どちらでもなければ None(今までの候補)。
    fn link_choices(&self, col: &str) -> Option<(Form, Vec<PathBuf>)> {
        let found = self.link_column(col);
        if self
            .children_spec
            .as_ref()
            .is_some_and(|(spec, _)| spec.key == col)
        {
            let form = found.map_or(Form::Wiki, |(f, _)| f);
            let mut notes: Vec<PathBuf> = self
                .table_rows()
                .into_iter()
                .map(|r| PathBuf::from(r.0))
                .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("md")))
                .collect();
            notes.sort_by_key(|p| relations::file_stem(p).to_lowercase());
            return Some((form, notes));
        }
        let (form, dir) = found?;
        Some((form, relations::notes_in(&dir?)))
    }

    /// 候補のノートの見せる名前。ノートの欄と同じ名前の正規表現を当てたもの(screen.note-name-everywhere)で、
    /// ほかの候補と重なる名前はファイルの名前にする(relations.link-input-same-shown-name)。
    fn choice_names(&self, notes: &[PathBuf]) -> Vec<String> {
        let shown: Vec<String> = notes
            .iter()
            .map(|t| super::view::note_name_of(self, &relations::file_stem(t)))
            .collect();
        shown
            .iter()
            .zip(notes)
            .map(|(n, t)| {
                if shown.iter().filter(|x| *x == n).count() > 1 {
                    relations::file_stem(t)
                } else {
                    n.clone()
                }
            })
            .collect()
    }

    /// リンクの列の1つの値のセルの候補(REL-3): 行き先のノート(`link_choices`)。見せるのは名前、書くのはリンク。
    /// リンクの列でなければ None(今までの候補)。`editing` は直す行(一括なら選んだ行の全部)で、印の children の
    /// 親を指す列では、その行と子孫を候補に出さない(relations.link-input-no-cycle)。
    pub(crate) fn link_list(
        &self,
        row: &RowId,
        col: &str,
        cur: Option<&NewValue>,
        editing: &[RowId],
    ) -> Option<List> {
        let (form, notes) = self.link_choices(col)?;
        let cur_target = match cur {
            Some(NewValue::Str(s)) => self.link_target(row, s).and_then(|(_, t)| t),
            _ => None,
        };
        let skip = self.not_parents(col, editing);
        let notes: Vec<PathBuf> = notes.into_iter().filter(|t| !skip.contains(t)).collect();
        // cell-edit.candidates-sort・-where: 候補の出し方で絞って並べる(今の値の行き先は残す)。
        let keep: Vec<PathBuf> = cur_target.iter().cloned().collect();
        let notes = self.arrange_links(col, notes, &keep);
        let names = self.choice_names(&notes);
        let mut items: Vec<Item> = notes
            .iter()
            .zip(names)
            .map(|(t, text)| Item {
                text,
                current: cur_target.as_deref() == Some(t.as_path()),
                value: NewValue::Str(self.link_value(row, form, t)),
            })
            .collect();
        items.push(Item {
            value: NewValue::Null,
            text: NONE_LABEL.into(),
            current: matches!(cur, None | Some(NewValue::Null)),
        });
        let sel = items.iter().position(|i| i.current).unwrap_or(0);
        Some(List {
            items,
            sel,
            initial_sel: sel,
            moved: false,
            free: false,
            filter: None,
            narrow: true,
            link: true,
        })
    }

    /// relations.link-input-typed-name: 候補を選ばずに打った文字 `text` が、リンクの候補のノートの見せる名前
    /// (重なりを分ける前の、名前の正規表現を当てた名前も)かファイルの名前とちょうど同じか。1つならそのノートへの
    /// リンク、2つ以上なら選ばせる理由、どれとも合わない・リンクの候補でなければ None(打った文字のまま)。
    pub(crate) fn typed_link(
        &self,
        row: &RowId,
        list: &List,
        text: &str,
    ) -> Option<Result<NewValue, String>> {
        if !list.link || text.is_empty() {
            return None;
        }
        let hits: Vec<&Item> = list
            .items
            .iter()
            .filter(|it| {
                let NewValue::Str(v) = &it.value else {
                    return false;
                };
                if it.text == text {
                    return true;
                }
                self.link_target(row, v)
                    .and_then(|(_, t)| t)
                    .is_some_and(|t| {
                        let stem = relations::file_stem(&t);
                        stem == text || super::view::note_name_of(self, &stem) == text
                    })
            })
            .collect();
        match hits.as_slice() {
            [] => None,
            [one] => Some(Ok(one.value.clone())),
            many => Some(Err(Msg::LinkTypedSameName.fill(&[&many.len().to_string()]))),
        }
    }

    /// リンクのリストの列の候補(REL-3。多対多): 行き先のノート(`link_choices`)。今の要素が同じノートを指すなら、
    /// その要素の文字を使う(付け外しの見分けを今の値と合わせる)。リンクの列でなければ None。印の children の
    /// 親を指す列では、書く行と子孫を候補に出さない(relations.link-input-no-cycle。今の要素は外せるように残す)。
    pub(crate) fn link_cands(
        &self,
        col: &str,
        targets: &[(RowId, Vec<String>)],
    ) -> Option<Vec<(String, String)>> {
        let (form, notes) = self.link_choices(col)?;
        let row = targets.first().map(|(r, _)| r.clone())?;
        let mut existing: Vec<(PathBuf, String)> = Vec::new();
        for (r, items) in targets {
            for e in items {
                if let Some((_, Some(t))) = self.link_target(r, e) {
                    if !existing.iter().any(|(p, _)| p == &t) {
                        existing.push((t, e.clone()));
                    }
                }
            }
        }
        let rows: Vec<RowId> = targets.iter().map(|(r, _)| r.clone()).collect();
        let skip = self.not_parents(col, &rows);
        let notes: Vec<PathBuf> = notes
            .into_iter()
            .filter(|t| !skip.contains(t) || existing.iter().any(|(p, _)| p == t))
            .collect();
        // cell-edit.candidates-sort・-where: 候補の出し方で絞って並べる(今の要素の行き先は残す)。
        let keep: Vec<PathBuf> = existing.iter().map(|(p, _)| p.clone()).collect();
        let notes = self.arrange_links(col, notes, &keep);
        let names = self.choice_names(&notes);
        Some(
            notes
                .iter()
                .zip(names)
                .map(|(t, name)| {
                    let value = existing
                        .iter()
                        .find(|(p, _)| p == t)
                        .map_or_else(|| self.link_value(&row, form, t), |(_, e)| e.clone());
                    (value, name)
                })
                .collect(),
        )
    }
}

/// リンクの候補を、リストの選択の候補にする(見せる名前を label に)。
pub(crate) fn label_cands(cands: &mut [Cand], labels: &[(String, String)]) {
    for c in cands.iter_mut() {
        if let Some((_, l)) = labels.iter().find(|(v, _)| v == &c.name) {
            c.label = Some(l.clone());
        }
    }
}

impl App {
    /// 今のセルのリンクの行き先(解けたもの。重なりは1つ)。
    fn cell_targets(&self) -> Vec<PathBuf> {
        let Some((row, col)) = self.selected() else {
            return Vec::new();
        };
        let v = match self.changes.pending(&row, &col) {
            Some(NewValue::Str(s)) => Value::Str(s.clone()),
            Some(NewValue::List(items)) => {
                Value::List(items.iter().map(|s| Value::Str(s.clone())).collect())
            }
            Some(_) => return Vec::new(),
            None => match self.src.get(&row, &col).value {
                Some(v) => v,
                None => return Vec::new(),
            },
        };
        let mut out: Vec<PathBuf> = Vec::new();
        for s in relations::strings(&v) {
            if let Some((_, Some(t))) = self.link_target(&row, s) {
                if !out.contains(&t) {
                    out.push(t);
                }
            }
        }
        out
    }

    /// 今のセルにリンクがあるか(操作の一覧に「行き先を開く」を出すか)。
    pub(crate) fn cell_has_link(&self) -> bool {
        let Some((row, col)) = self.selected() else {
            return false;
        };
        self.src.get(&row, &col).value.is_some_and(|v| {
            relations::strings(&v)
                .iter()
                .any(|s| self.link_target(&row, s).is_some())
        })
    }

    /// 操作の一覧に「つながった行」を出すか(REL-5): 登録した表があるか(ほかの表からの被リンクは安く
    /// 確かめられないので出す)、読み込んだノートの索引にこの行への被リンクがある。
    pub(crate) fn row_has_backlinks(&self) -> bool {
        let Some(row) = self.cur_row() else {
            return false;
        };
        if !self.link_places().is_empty() {
            return true;
        }
        let (Some(ix), Some(info)) = (self.src.link_index(), self.src.file(&row)) else {
            return false;
        };
        !ix.backlinks(&info.path).is_empty()
    }

    /// REL-4: 今のセルのリンクの行き先を開く。行き先が2つ以上なら選ぶ一覧を出す。
    pub(crate) fn start_open_link(&mut self) {
        let targets = self.cell_targets();
        match targets.len() {
            0 => self.message = Some(Msg::RelNoTarget.into()),
            1 => {
                let t = targets[0].clone();
                self.open_note(&t);
            }
            _ => {
                // screen.note-name-everywhere: 選ぶ一覧の名前も、ノートの欄と同じ見せ方。
                let items = targets
                    .iter()
                    .map(|t| super::view::note_name_of(self, &relations::file_stem(t)))
                    .collect();
                self.open_ask(Ask::OpenLink { items, targets });
            }
        }
    }

    /// REL-5: 今の行を指しているノートの一覧を出す(どの表のどの列から)。選ぶとそのノートを開く。
    pub(crate) fn start_linked_rows(&mut self) {
        let Some(row) = self.cur_row() else {
            return;
        };
        let target = PathBuf::from(&row.0);
        let tables = self.with_links(|ctx| ctx.tables.clone());
        let found = relations::backlinks(&target, &tables);
        if found.is_empty() {
            self.message = Some(Msg::RelNoBacklinks.fill(&[&relations::file_stem(&target)]));
            return;
        }
        // base-view.display-name-everywhere・screen.note-name-everywhere: 列はその列のある表の displayName、ノートの
        // 名前はノートの欄と同じ見せ方(表ごとの列の名前の引き方は1回だけ作る)。
        let mut titles: HashMap<String, Titles> = HashMap::new();
        let items = found
            .iter()
            .map(|b| {
                let table = b.table.clone().unwrap_or_else(|| {
                    b.note
                        .parent()
                        .and_then(|d| d.file_name())
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default()
                });
                let column = match b
                    .table
                    .as_ref()
                    .and_then(|n| tables.iter().find(|t| &t.name == n))
                {
                    Some(t) => {
                        let ts = titles
                            .entry(t.name.clone())
                            .or_insert_with(|| self.titles_of(t));
                        self.title_in(ts, &b.column)
                    }
                    None => b.column.clone(),
                };
                let name = super::view::note_name_of(self, &relations::file_stem(&b.note));
                format!("{table} › {column} ← {name}")
            })
            .collect();
        let notes = found.into_iter().map(|b| b.note).collect();
        self.open_ask(Ask::LinkedRows { items, notes });
    }

    /// base-view.display-name-everywhere: 表 `t` の列の名前の引き方(`Titles`)。`.base` の表はその displayName を
    /// 読み、`.base` の無い表は今の表なら列の見出しと同じ、ほかの表はキーのまま。
    pub(crate) fn titles_of(&self, t: &Table) -> Titles {
        let base = self
            .link_places()
            .into_iter()
            .find(|p| Table::new(&p.name, &p.path).dir == t.dir)
            .and_then(|p| relations::table_base(&p.path));
        match base {
            Some(b) => Titles::Base(Box::new(b)),
            None if self.current_table_dir().as_ref() == Some(&t.dir) => Titles::Here,
            None => Titles::Keys,
        }
    }

    /// `titles` で引いた列 `col` の名前。
    pub(crate) fn title_in(&self, titles: &Titles, col: &str) -> String {
        match titles {
            Titles::Here => self.title(col),
            Titles::Base(b) => b.column_title(col),
            Titles::Keys => mdgrid::base::default_title(col),
        }
    }

    /// ノートを開く(REL-4・REL-5): 今の表にあればその行へ移る。無ければ、ノートを含む登録した表(無ければノートの
    /// フォルダ)に、終わる手順(WB-11 の確かめ)を通してから移り、その行を選ぶ。
    pub(crate) fn open_note(&mut self, note: &Path) {
        if !note.is_file() {
            self.message = Some(Msg::RelMissing.fill(&[&note.display()]));
            return;
        }
        self.close_palette();
        if self.select_note(note) {
            return;
        }
        // 今の表のノートなのに選べない(絞り込みで隠れている)なら、開き直さずに理由を出す。`.base` の表は、
        // ルートフォルダの全部のノートを読むが、表のノートは `.base` の全体の絞り込みを通るものだけ。
        let id = note.canonicalize().unwrap_or_else(|_| note.to_path_buf());
        if let Some(row) = self.src.rows().into_iter().find(|r| Path::new(&r.0) == id) {
            if self.in_base_table(&row) {
                self.message = Some(Msg::RelHidden.fill(&[&relations::file_stem(note)]));
                return;
            }
        }
        let tables = self.with_links(|ctx| ctx.tables.clone());
        let here = self.current_table_dir();
        let place = relations::table_of(note, &tables)
            // 今の表を開き直しても行き先は出ないので、ノートのフォルダを開く。
            .filter(|t| Some(&t.dir) != here.as_ref())
            .and_then(|t| {
                self.link_places()
                    .into_iter()
                    .find(|p| Table::new(&p.name, &p.path).dir == t.dir)
            })
            .unwrap_or_else(|| {
                let dir = note.parent().unwrap_or(Path::new(".")).to_path_buf();
                Place {
                    name: relations::file_stem(&dir),
                    group: String::new(),
                    path: dir,
                    view: None,
                }
            });
        self.switch_to = Some(place);
        self.switch_select = Some(note.to_path_buf());
        self.begin_quit();
    }

    /// 読み込んだノートが今の表のノートか: `.base` を開いていれば、その全体の絞り込み(ビューのでなく)を通るもの。
    fn in_base_table(&self, row: &RowId) -> bool {
        let Some(b) = &self.base else {
            return true;
        };
        let prop = |r: &RowId, k: &str| self.prop(r, k);
        b.base
            .keeps(self.src.as_ref(), &prop, row, self.today, self.now)
    }
}
