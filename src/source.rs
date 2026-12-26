//! 読み込み口(タスク 18。SC-14)。核(changes・ui)が形式に触れる唯一の口。形は docs/design.md。

pub mod csv;
pub mod markdown;

use crate::types;
use crate::vault;
use std::time::SystemTime;

pub use crate::frontmatter::Value;
pub use crate::writeback::{Edit, EditError, NewValue, SaveError};

/// Stamp.hash と同じ方式(SHA-256)のハッシュ。画面が「見せた差分の元の内容」を覚えるのに使う。
pub fn content_hash(bytes: &[u8]) -> [u8; 32] {
    crate::writeback::sha256(bytes)
}

/// WB-18: 型の決まらない列(`Source::typed` が偽)に書く、日付か日時の形だけの文字は、日付の値
/// (`NewValue::Date`。囲まずに書く)にする。ほかの値と、型の決まった列はそのまま(WB-7)。
pub fn date_if_untyped(src: &dyn Source, col: &str, v: NewValue) -> NewValue {
    match v {
        NewValue::Str(s) if types::date_or_datetime(&s) && !src.typed(col) => NewValue::Date(s),
        v => v,
    }
}

/// 行の鍵。Markdown では実体のパスの文字列。
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RowId(pub String);

/// 1つのセル。
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    /// None = キーが無い。
    pub value: Option<Value>,
    /// 読むだけの理由(表示用の短い日本語)。None なら書ける。
    pub lock: Option<String>,
}

/// 保存の基準(WB-4)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    pub mtime: SystemTime,
    pub len: u64,
    pub hash: [u8; 32],
}

/// 列の型(CE-2)。根ごとの types.json が食い違う列(BV-12)は Text で lock あり。
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnKind {
    pub kind: types::Kind,
    /// 列ごと読むだけにする理由。None なら書ける。
    pub lock: Option<String>,
}

/// ファイルの属性(`file.*`。BV-6)。
#[derive(Debug, Clone, PartialEq)]
pub struct FileInfo {
    pub name: String,
    pub basename: String,
    pub ext: String,
    /// 根からの相対('/' 区切り)。
    pub path: String,
    /// path の親(根の直下は "")。
    pub folder: String,
    pub size: u64,
    /// UNIX 秒。
    pub mtime: i64,
    /// UNIX 秒(作成時刻が取れなければ mtime)。
    pub ctime: i64,
    /// フロントマターの tags と本文の `#tag`(先頭の # を除く。入れ子 `a/b` はそのまま)。
    pub tags: Vec<String>,
}

pub trait Source {
    /// ヘッダーに出す名前(SR-1)。
    fn name(&self) -> String;
    fn load(&mut self, budget: usize) -> vault::Progress;
    fn cancel(&mut self);
    /// 読んだ行(Markdown では実体のパスの文字列、昇順)。
    fn rows(&self) -> Vec<RowId>;
    /// 行の表示名(Markdown では根からの相対パス)。
    fn label(&self, row: &RowId) -> String;
    /// 行の印と案内(WB-13 の競合ファイルなど)。無ければ None。
    fn mark(&self, row: &RowId) -> Option<String>;
    /// 読んだ行のキーの和(最初に現れた順)。
    fn columns(&self) -> Vec<String>;
    fn get(&self, row: &RowId, col: &str) -> Cell;
    /// 最後に読んだ内容の基準。
    fn stamp(&self, row: &RowId) -> Option<Stamp>;
    fn reload(&mut self, row: &RowId) -> std::io::Result<()>;
    /// CE-34: 行のノートのファイルの名前を `to`(同じフォルダの中のパス)に変え、新しい行を返す。読むだけのノートと、
    /// 名前を変えられない読み込み口は Err。
    fn rename(&mut self, row: &RowId, to: &std::path::Path) -> std::io::Result<RowId> {
        let _ = (row, to);
        Err(std::io::Error::other("rename is not supported"))
    }
    /// cell-edit.delete-note-trash-only: 行のノートをごみ箱へ動かす(消さない)。動かせなければ Err で、ノートは元のまま。
    /// ごみ箱を持たない読み込み口は Err(既定)。
    fn trash(&mut self, row: &RowId) -> std::io::Result<crate::trash::Trashed> {
        let _ = row;
        Err(std::io::Error::other("trash is not supported"))
    }
    /// cell-edit.trash-restore-keep-existing: ごみ箱のノートを元の場所へ戻し、戻した行を返す。元の場所に
    /// ファイルがあれば、置き換えずに `AlreadyExists` の Err。
    fn restore(&mut self, item: &crate::trash::Trashed) -> std::io::Result<RowId> {
        let _ = item;
        Err(std::io::Error::other("trash is not supported"))
    }
    /// ごみ箱のノート(新しい順)。ごみ箱を持たない読み込み口は空(既定)。
    fn trashed(&self) -> Vec<crate::trash::Trashed> {
        Vec::new()
    }
    /// 行がノート(ファイルの名前・本文・リンクを持つ)か。偽の読み込み口(CSV など)では、ノートだけの機能
    /// (エディタで開く・名前の変更・リンク・キーの操作など。SC-17)を出さない。既定は真。
    fn notes(&self) -> bool {
        true
    }
    /// cli.check-unreadable: フロントマターを読めずに値を1つも見せられない行の理由(画面の読むだけの理由と同じ文)。
    /// 読める行は None。既定は None。
    fn unreadable(&self, _row: &RowId) -> Option<String> {
        None
    }
    /// SC-17: 末尾に空の行を1つ足してすぐ書き、足した行と、書く前と後の基準を返す。行を足せない読み込み口は Err(既定)。
    fn append_row(&mut self) -> Result<(RowId, Stamp, Stamp), SaveError> {
        Err(SaveError::Edit(EditError::NotEditable(
            crate::i18n::Msg::CsvNoteOnly.text().into(),
        )))
    }
    /// 行のある場所: (ファイルの実体のパス, ファイルの中の位置の印)。`--pick path`・`--with-path` はパスの後ろに印を
    /// 付けて出し、`--apply` はそれで行を引く。既定は行の鍵がそのままパスで、印は無い(1行が1つのファイル)。
    fn locate(&self, row: &RowId) -> (std::path::PathBuf, String) {
        (std::path::PathBuf::from(&row.0), String::new())
    }
    /// 行が書かれる先(書く単位)。保存の確認と保存は、この単位ごとにまとめる(1つの単位は1回で書く)。
    /// 既定は行そのもの(1行が1つのファイル)。`label` は単位も受ける(保存の確認の画面の見出し)。
    fn unit(&self, row: &RowId) -> RowId {
        row.clone()
    }
    /// 1つの単位の中の行の直しをまとめた差分: (今のディスクのバイト, 全部を当てたバイト)。既定は1行だけ受ける。
    fn preview_unit(&self, edits: &[(RowId, Vec<Edit>)]) -> Result<(Vec<u8>, Vec<u8>), EditError> {
        match edits {
            [(row, e)] => self.preview(row, e),
            _ => Err(EditError::NotEditable(
                crate::i18n::Msg::RowNotLoaded.text().into(),
            )),
        }
    }
    /// 1つの単位の中の行の直しをまとめて1回で書く。base から変わっていれば SaveError::Changed。既定は1行だけ受ける。
    fn save_unit(
        &mut self,
        base: &Stamp,
        edits: &[(RowId, Vec<Edit>)],
    ) -> Result<Stamp, SaveError> {
        match edits {
            [(row, e)] => self.save(row, base, e),
            _ => Err(SaveError::Edit(EditError::NotEditable(
                crate::i18n::Msg::RowNotLoaded.text().into(),
            ))),
        }
    }
    /// write-back.undo-save: 書く単位の今のディスクのバイト(読んだ内容は変えない)。既定は `locate` のパスを読む。
    fn unit_bytes(&self, unit: &RowId) -> std::io::Result<Vec<u8>> {
        crate::textfile::read_bytes(self.locate(unit).0)
    }
    /// write-back.undo-save・write-back.redo-save: 書く単位のファイルの中身のハッシュが `expect` のときだけ、`bytes` に
    /// 置き換えて読み直し、新しい基準を返す(保存と同じ書き方)。違えば SaveError::Changed。書けない読み込み口は Err(既定)。
    fn replace_unit(
        &mut self,
        unit: &RowId,
        expect: &[u8; 32],
        bytes: &[u8],
    ) -> Result<Stamp, SaveError> {
        let _ = (unit, expect, bytes);
        Err(SaveError::Edit(EditError::NotEditable(
            crate::i18n::Msg::RowNotLoaded.text().into(),
        )))
    }
    /// 保存の前の差分用: (今のディスクのバイト, それに edits を当てたバイト)。
    /// ファイルも読んだ内容も変えない(変えると changed が外の変更を見逃す)。
    fn preview(&self, row: &RowId, edits: &[Edit]) -> Result<(Vec<u8>, Vec<u8>), EditError>;
    /// base から変わっていれば SaveError::Changed。書けたら読み直して新しい基準を返す(WB-12)。
    fn save(&mut self, row: &RowId, base: &Stamp, edits: &[Edit]) -> Result<Stamp, SaveError>;
    /// 外での変化(BV-9 のポーリング)。読み直しも済ませる。
    fn changed(&mut self) -> Vec<RowId>;
    fn pause(&mut self, paused: bool);
    /// 列の型(CE-2): types.json があればそれ、無ければ読んだ全行(BV-2 の範囲)の値から推定。
    fn kind(&self, col: &str) -> ColumnKind;
    /// 列の型が決まっているか(WB-18): 型の設定(CE-2)があるか、読んだどれかの行に空でない値がある。
    /// 偽なら `kind` は推定の既定(Text)なだけ。既定は真(今までの振る舞い: 日付に見える文字も囲む)。
    fn typed(&self, col: &str) -> bool {
        let _ = col;
        true
    }
    /// WB-3: フロントマターの無いノートと空のフロントマターのノートに書くか(表のプロファイルの
    /// `edit.add_frontmatter`。SR-44)。読み込みの前に画面が渡す。書けない読み込み口は何もしない(既定)。
    fn set_add_frontmatter(&mut self, on: bool) {
        let _ = on;
    }
    /// 開いたフォルダ(CE-25 の作る場所の候補): 開くときに渡したフォルダの実体のパスを、渡した順で、
    /// 同じフォルダは最初の1つにまとめて返す。フォルダを持たない読み込み口は空(既定)。
    fn folders(&self) -> Vec<std::path::PathBuf> {
        Vec::new()
    }
    /// NV-6: 行の本文(フロントマターのあと。フロントマターの無いノートは全体)。読んだ内容から取り、
    /// ファイルは読み直さない。本文を持たない読み込み口と読んでいない行は None(既定)。
    fn body(&self, row: &RowId) -> Option<String> {
        let _ = row;
        None
    }
    /// 行のファイルの属性。読んでいない行は None。
    fn file(&self, row: &RowId) -> Option<FileInfo>;
    /// CE-3: 読んだ全行(BV-2 の範囲)の異なる値(Null と空は除く)。max を超えたら None。
    fn candidates(&self, col: &str, max: usize) -> Option<Vec<Value>>;
    /// CE-16・CE-19: 読んだ全行(BV-2 の範囲)のその列のリストの要素(文字列)と、それを持つノートの数。
    /// 件数の多い順、同じ件数は文字の順。tags の列は先頭の `#` を除く。
    fn list_candidates(&self, col: &str) -> Vec<(String, usize)>;
    /// BV-22: 読んだノート全部(BV-2 の範囲)のリンクの索引(`file.links`・`file.backlinks`・`file.hasLink`)。
    /// 組み立てのたびに作り直さないよう、読み込み口が覚えておく。リンクを持たない読み込み口は None(既定)。
    fn link_index(&self) -> Option<std::rc::Rc<crate::links::Index>> {
        None
    }
    /// base-view.lookup-properties: ルートフォルダのノート(根からのパスの `.md` を除いたもの。リンクの索引の値)の行の鍵。
    /// 表の絞り込みの外のノートも引ける。ノートを持たない読み込み口と、無いノートは None(既定)。
    fn note_row(&self, stem: &str) -> Option<RowId> {
        let _ = stem;
        None
    }
}

/// 箱に入れた読み込み口もそのまま読み込み口(開く対象を形式によらず1つの型で持つため。SC-15)。
impl<S: Source + ?Sized> Source for Box<S> {
    fn name(&self) -> String {
        (**self).name()
    }
    fn set_add_frontmatter(&mut self, on: bool) {
        (**self).set_add_frontmatter(on);
    }
    fn load(&mut self, budget: usize) -> vault::Progress {
        (**self).load(budget)
    }
    fn cancel(&mut self) {
        (**self).cancel();
    }
    fn rows(&self) -> Vec<RowId> {
        (**self).rows()
    }
    fn label(&self, row: &RowId) -> String {
        (**self).label(row)
    }
    fn mark(&self, row: &RowId) -> Option<String> {
        (**self).mark(row)
    }
    fn columns(&self) -> Vec<String> {
        (**self).columns()
    }
    fn get(&self, row: &RowId, col: &str) -> Cell {
        (**self).get(row, col)
    }
    fn stamp(&self, row: &RowId) -> Option<Stamp> {
        (**self).stamp(row)
    }
    fn reload(&mut self, row: &RowId) -> std::io::Result<()> {
        (**self).reload(row)
    }
    fn rename(&mut self, row: &RowId, to: &std::path::Path) -> std::io::Result<RowId> {
        (**self).rename(row, to)
    }
    fn trash(&mut self, row: &RowId) -> std::io::Result<crate::trash::Trashed> {
        (**self).trash(row)
    }
    fn restore(&mut self, item: &crate::trash::Trashed) -> std::io::Result<RowId> {
        (**self).restore(item)
    }
    fn trashed(&self) -> Vec<crate::trash::Trashed> {
        (**self).trashed()
    }
    fn notes(&self) -> bool {
        (**self).notes()
    }
    fn append_row(&mut self) -> Result<(RowId, Stamp, Stamp), SaveError> {
        (**self).append_row()
    }
    fn locate(&self, row: &RowId) -> (std::path::PathBuf, String) {
        (**self).locate(row)
    }
    fn unit(&self, row: &RowId) -> RowId {
        (**self).unit(row)
    }
    fn preview_unit(&self, edits: &[(RowId, Vec<Edit>)]) -> Result<(Vec<u8>, Vec<u8>), EditError> {
        (**self).preview_unit(edits)
    }
    fn save_unit(
        &mut self,
        base: &Stamp,
        edits: &[(RowId, Vec<Edit>)],
    ) -> Result<Stamp, SaveError> {
        (**self).save_unit(base, edits)
    }
    fn preview(&self, row: &RowId, edits: &[Edit]) -> Result<(Vec<u8>, Vec<u8>), EditError> {
        (**self).preview(row, edits)
    }
    fn unit_bytes(&self, unit: &RowId) -> std::io::Result<Vec<u8>> {
        (**self).unit_bytes(unit)
    }
    fn replace_unit(
        &mut self,
        unit: &RowId,
        expect: &[u8; 32],
        bytes: &[u8],
    ) -> Result<Stamp, SaveError> {
        (**self).replace_unit(unit, expect, bytes)
    }
    fn save(&mut self, row: &RowId, base: &Stamp, edits: &[Edit]) -> Result<Stamp, SaveError> {
        (**self).save(row, base, edits)
    }
    fn changed(&mut self) -> Vec<RowId> {
        (**self).changed()
    }
    fn pause(&mut self, paused: bool) {
        (**self).pause(paused);
    }
    fn kind(&self, col: &str) -> ColumnKind {
        (**self).kind(col)
    }
    fn typed(&self, col: &str) -> bool {
        (**self).typed(col)
    }
    fn folders(&self) -> Vec<std::path::PathBuf> {
        (**self).folders()
    }
    fn body(&self, row: &RowId) -> Option<String> {
        (**self).body(row)
    }
    fn file(&self, row: &RowId) -> Option<FileInfo> {
        (**self).file(row)
    }
    fn candidates(&self, col: &str, max: usize) -> Option<Vec<Value>> {
        (**self).candidates(col, max)
    }
    fn list_candidates(&self, col: &str) -> Vec<(String, usize)> {
        (**self).list_candidates(col)
    }
    fn link_index(&self) -> Option<std::rc::Rc<crate::links::Index>> {
        (**self).link_index()
    }
    fn note_row(&self, stem: &str) -> Option<RowId> {
        (**self).note_row(stem)
    }
}

/// 式に渡す値(BV-6): 列の型がリスト(CE-2)なのに1つの値(空でない文字・数・真偽)で書かれたセルは、
/// Obsidian と同じく1つの要素のリストにする(`tags: project` の `tags.contains("proj")` を文字の一部の一致にしない)。
/// 画面の見せ方と書き戻しは元の値のまま(この関数は式の評価にだけ使う)。
pub fn expr_value(src: &dyn Source, col: &str, v: Option<Value>) -> Option<Value> {
    match v {
        Some(x @ (Value::Str(_) | Value::Int(_) | Value::Float(_) | Value::Bool(_)))
            if !matches!(&x, Value::Str(s) if s.is_empty())
                && src.kind(col).kind == types::Kind::List =>
        {
            Some(Value::List(vec![x]))
        }
        other => other,
    }
}
