//! 表の見せ方の切り替え(SR-20・SR-21・SR-30)の核。画面に依存しない。
//!
//! 設定の `[display]`(`Display`)が既定を決め、ビューの設定(`Settings::display`。`DisplayOverride`)が
//! 設定と違う項目だけを持って、ビューごとに上書きする。検索の欄は設定の最上位の `search_bar` を既定にする
//! (`[display]` には足さない)。

use crate::i18n::Msg;
use serde::{Deserialize, Serialize};

/// ビューのタブの行(SR-34): いつも・ビューが2つ以上のときだけ・出さない。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TabsMode {
    #[default]
    Always,
    Auto,
    Never,
}

impl TabsMode {
    pub const NAMES: &'static [&'static str] = &["always", "auto", "never"];

    pub fn name(self) -> &'static str {
        match self {
            TabsMode::Always => "always",
            TabsMode::Auto => "auto",
            TabsMode::Never => "never",
        }
    }

    pub fn parse(s: &str) -> Option<TabsMode> {
        match s {
            "always" => Some(TabsMode::Always),
            "auto" => Some(TabsMode::Auto),
            "never" => Some(TabsMode::Never),
            _ => None,
        }
    }

    /// 表示の区画で次に切り替える値(always → auto → never → always)。
    pub fn next(self) -> TabsMode {
        match self {
            TabsMode::Always => TabsMode::Auto,
            TabsMode::Auto => TabsMode::Never,
            TabsMode::Never => TabsMode::Always,
        }
    }
}

impl Serialize for TabsMode {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for TabsMode {
    /// 名前のほか、前の版の状態のファイル・views.toml の真偽(true = always、false = never)も受ける。
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            B(bool),
            S(String),
        }
        match Raw::deserialize(d)? {
            Raw::B(true) => Ok(TabsMode::Always),
            Raw::B(false) => Ok(TabsMode::Never),
            Raw::S(s) => TabsMode::parse(&s)
                .ok_or_else(|| serde::de::Error::custom(format!("unknown tabs mode {s:?}"))),
        }
    }
}

/// ビューの帯の検索の欄と絞り込み・並べ替えのボタンの描き方(NV-23): 線なし(既定。地の色で示す)・
/// 線で四角く囲む(線は帯の上下の余白の行に描く)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonsMode {
    #[default]
    Plain,
    Box,
}

impl ButtonsMode {
    pub const NAMES: &'static [&'static str] = &["plain", "box"];

    pub fn name(self) -> &'static str {
        match self {
            ButtonsMode::Plain => "plain",
            ButtonsMode::Box => "box",
        }
    }

    pub fn parse(s: &str) -> Option<ButtonsMode> {
        match s {
            "plain" => Some(ButtonsMode::Plain),
            "box" => Some(ButtonsMode::Box),
            _ => None,
        }
    }

    /// 表示の区画で次に切り替える値(plain ↔ box)。
    pub fn next(self) -> ButtonsMode {
        match self {
            ButtonsMode::Plain => ButtonsMode::Box,
            ButtonsMode::Box => ButtonsMode::Plain,
        }
    }
}

/// ノートの欄のフォルダの出し方(SR-29・SR-46): 全部の行に共通のフォルダを除く(既定)・名前だけ・
/// 根からのパス・名前を出さない(行の印だけ)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NotePath {
    #[default]
    Common,
    Name,
    Full,
    Off,
}

impl NotePath {
    pub const NAMES: &'static [&'static str] = &["common", "name", "full", "off"];

    pub fn name(self) -> &'static str {
        match self {
            NotePath::Common => "common",
            NotePath::Name => "name",
            NotePath::Full => "full",
            NotePath::Off => "off",
        }
    }

    pub fn parse(s: &str) -> Option<NotePath> {
        match s {
            "common" => Some(NotePath::Common),
            "name" => Some(NotePath::Name),
            "full" => Some(NotePath::Full),
            "off" => Some(NotePath::Off),
            _ => None,
        }
    }

    /// 表示の区画で次に切り替える値(common → name → full → off → common)。
    pub fn next(self) -> NotePath {
        match self {
            NotePath::Common => NotePath::Name,
            NotePath::Name => NotePath::Full,
            NotePath::Full => NotePath::Off,
            NotePath::Off => NotePath::Common,
        }
    }
}

impl Serialize for NotePath {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for NotePath {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        NotePath::parse(&s)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown note path {s:?}")))
    }
}

/// ノートの欄の名前の正規表現(SR-47)。`Display` を Copy のまま持つため、読んだ正規表現は表に置き、番号で指す。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteName(u32);

fn note_names() -> &'static std::sync::Mutex<Vec<(String, regex::Regex)>> {
    static NAMES: std::sync::OnceLock<std::sync::Mutex<Vec<(String, regex::Regex)>>> =
        std::sync::OnceLock::new();
    NAMES.get_or_init(Default::default)
}

impl NoteName {
    /// 正規表現を読む。空の文字列は書かないのと同じ(None)。読めなければ理由。
    pub fn new(pattern: &str) -> Result<Option<NoteName>, String> {
        if pattern.is_empty() {
            return Ok(None);
        }
        let mut names = note_names()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(i) = names.iter().position(|(p, _)| p == pattern) {
            return Ok(Some(NoteName(i as u32)));
        }
        let re = regex::Regex::new(pattern).map_err(|e| e.to_string())?;
        names.push((pattern.to_string(), re));
        Ok(Some(NoteName((names.len() - 1) as u32)))
    }

    /// 書いた正規表現の文字。
    pub fn pattern(self) -> String {
        let names = note_names()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        names
            .get(self.0 as usize)
            .map(|(p, _)| p.clone())
            .unwrap_or_default()
    }

    /// 名前に当てる(SR-47): 一致すれば、組 `name` か1つ目の組の部分、組が無ければ一致した部分を除いた残り。
    /// 一致しないときと、結果が空になるときは名前のまま。
    pub fn apply(self, name: &str) -> String {
        let names = note_names()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some((_, re)) = names.get(self.0 as usize) else {
            return name.to_string();
        };
        let Some(c) = re.captures(name) else {
            return name.to_string();
        };
        let out = match c.name("name").or_else(|| c.get(1)) {
            Some(m) => m.as_str().to_string(),
            None if re.captures_len() > 1 => String::new(),
            None => {
                let m = c.get(0).expect("group 0 is the whole match");
                format!("{}{}", &name[..m.start()], &name[m.end()..])
            }
        };
        if out.is_empty() {
            name.to_string()
        } else {
            out
        }
    }

    /// パス `path`(`.md` を除いたもの)の、フォルダを除いた最後の名前の部分にだけ当てる(SR-47)。フォルダは残す。
    pub fn apply_last(self, path: &str) -> String {
        match path.rsplit_once('/') {
            Some((dir, base)) => format!("{dir}/{}", self.apply(base)),
            None => self.apply(path),
        }
    }
}

/// 行を伸ばすときに折り返す列の並び(cell-view.row-lines-columns)。`Display` を Copy のまま持つため、読んだ並びは
/// 表に置き、番号で指す。ノートの欄(名前)は `file.name`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowWrap(u32);

fn row_wraps() -> &'static std::sync::Mutex<Vec<Vec<String>>> {
    static LISTS: std::sync::OnceLock<std::sync::Mutex<Vec<Vec<String>>>> =
        std::sync::OnceLock::new();
    LISTS.get_or_init(Default::default)
}

impl RowWrap {
    /// 列の並びを覚える。空の並びは書かないのと同じ(None。全部の列が折り返す)。
    pub fn new(cols: &[String]) -> Option<RowWrap> {
        if cols.is_empty() {
            return None;
        }
        let mut lists = row_wraps()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(i) = lists.iter().position(|l| l == cols) {
            return Some(RowWrap(i as u32));
        }
        lists.push(cols.to_vec());
        Some(RowWrap((lists.len() - 1) as u32))
    }

    /// 書いた列の並び。
    pub fn cols(self) -> Vec<String> {
        let lists = row_wraps()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        lists.get(self.0 as usize).cloned().unwrap_or_default()
    }

    /// 列 `col` が並びにあるか。`note.` の頭は、書いた側と列の側のどちらにあっても同じ列。
    pub fn has(self, col: &str) -> bool {
        let bare = |c: &str| c.strip_prefix("note.").unwrap_or(c).to_string();
        let want = bare(col);
        self.cols().iter().any(|c| bare(c) == want)
    }

    /// 設定の値(文字列の並び)から。文字列の並びでなければ None。空の並びは Some(None)(書かないのと同じ)。
    pub fn from_toml(v: &toml::Value) -> Option<Option<RowWrap>> {
        let cols = v
            .as_array()?
            .iter()
            .map(|x| x.as_str().map(str::to_string))
            .collect::<Option<Vec<String>>>()?;
        Some(RowWrap::new(&cols))
    }
}

/// 列ごとの幅の既定(cell-view.column-width-config)。`Display` を Copy のまま持つため、読んだ表は
/// 表に置き、番号で指す。ノートの欄(名前)は `file.name`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColumnWidth(u32);

type Widths = Vec<(String, u16)>;

fn column_widths() -> &'static std::sync::Mutex<Vec<Widths>> {
    static TABLES: std::sync::OnceLock<std::sync::Mutex<Vec<Widths>>> = std::sync::OnceLock::new();
    TABLES.get_or_init(Default::default)
}

impl ColumnWidth {
    /// 列と幅の組を覚える。空の表は書かないのと同じ(None)。
    pub fn new(widths: &[(String, u16)]) -> Option<ColumnWidth> {
        if widths.is_empty() {
            return None;
        }
        let mut tables = column_widths()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(i) = tables.iter().position(|t| t == widths) {
            return Some(ColumnWidth(i as u32));
        }
        tables.push(widths.to_vec());
        Some(ColumnWidth((tables.len() - 1) as u32))
    }

    /// 書いた列と幅の組。
    pub fn widths(self) -> Vec<(String, u16)> {
        let tables = column_widths()
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        tables.get(self.0 as usize).cloned().unwrap_or_default()
    }

    /// `over` を上に重ねた表(同じ列は `over` の幅、ほかの列は残る)。
    #[must_use]
    pub fn merged(self, over: ColumnWidth) -> ColumnWidth {
        let mut all = self.widths();
        for (k, w) in over.widths() {
            match all.iter_mut().find(|(c, _)| *c == k) {
                Some(e) => e.1 = w,
                None => all.push((k, w)),
            }
        }
        ColumnWidth::new(&all).unwrap_or(over)
    }

    /// 列 `col` の幅。`note.` の頭は、書いた側と列の側のどちらにあっても同じ列。
    pub fn get(self, col: &str) -> Option<usize> {
        let bare = |c: &str| c.strip_prefix("note.").unwrap_or(c).to_string();
        let want = bare(col);
        self.widths()
            .iter()
            .find(|(c, _)| bare(c) == want)
            .map(|(_, w)| usize::from(*w))
    }

    /// 設定の値(列 = 桁の数 の表)から。表でなければ None。1 以上の整数でない幅の列は使わず、その名前を
    /// 2つ目に返す(読む側が警告する)。
    pub fn from_toml(v: &toml::Value) -> Option<(Option<ColumnWidth>, Vec<String>)> {
        let t = v.as_table()?;
        let mut ok = Vec::new();
        let mut bad = Vec::new();
        for (k, w) in t {
            match w
                .as_integer()
                .filter(|n| (1..=i64::from(u16::MAX)).contains(n))
            {
                Some(n) => ok.push((k.clone(), n as u16)),
                None => bad.push(k.clone()),
            }
        }
        Some((ColumnWidth::new(&ok), bad))
    }
}

impl Serialize for ColumnWidth {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let widths = self.widths();
        let mut m = s.serialize_map(Some(widths.len()))?;
        for (k, w) in &widths {
            m.serialize_entry(k, w)?;
        }
        m.end()
    }
}

impl Serialize for RowWrap {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.cols().serialize(s)
    }
}

impl Serialize for NoteName {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.pattern())
    }
}

/// 余白の行の数(SR-1 の `top_padding`・NV-23 の `bar_padding`)。0〜2 を 0.5 刻みで、半行の数で持つ(0〜4)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, PartialOrd, Ord)]
pub struct Pad(pub u8);

impl Pad {
    /// 上限(2 行 = 半行 4 つ)。
    pub const MAX: u8 = 4;
    /// 既定(1 行。端数は環境で半行にも1行にもなるので既定にしない。2026-10-12-padding-default-one)。
    pub const DEFAULT: Pad = Pad(2);

    /// 設定の値(0〜2 の 0.5 刻み)から。範囲の外・刻みに合わない値は None。
    pub fn from_f64(v: f64) -> Option<Pad> {
        let h = v * 2.0;
        if !(0.0..=f64::from(Pad::MAX)).contains(&h) || h.fract() != 0.0 {
            return None;
        }
        Some(Pad(h as u8))
    }

    /// 設定に書く値(0・0.5・1・1.5・2)。
    pub fn value(self) -> f64 {
        f64::from(self.0) / 2.0
    }

    /// 画面に出す文字(「0.5」「1」など)。
    pub fn text(self) -> String {
        if self.0.is_multiple_of(2) {
            (self.0 / 2).to_string()
        } else {
            format!("{}.5", self.0 / 2)
        }
    }

    /// 表示の区画で次に切り替える値(0 → 0.5 → 1 → 1.5 → 2 → 0)。
    pub fn next(self) -> Pad {
        if self.0 >= Pad::MAX {
            Pad(0)
        } else {
            Pad(self.0 + 1)
        }
    }

    /// 端末の行に直した (空き行の数, 半分の塗りの行があるか)。半分の塗りの字を使えなければ端数は切り上げる。
    pub fn rows(self, half_ok: bool) -> (usize, bool) {
        let full = usize::from(self.0 / 2);
        let half = self.0 % 2 == 1;
        if half && !half_ok {
            (full + 1, false)
        } else {
            (full, half)
        }
    }
}

impl Serialize for Pad {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if self.0.is_multiple_of(2) {
            s.serialize_i64(i64::from(self.0 / 2))
        } else {
            s.serialize_f64(self.value())
        }
    }
}

impl<'de> Deserialize<'de> for Pad {
    /// 0.5 のような小数と、1 のような整数の両方を受ける。
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            I(i64),
            F(f64),
        }
        let v = match Raw::deserialize(d)? {
            Raw::I(i) => i as f64,
            Raw::F(f) => f,
        };
        Pad::from_f64(v).ok_or_else(|| serde::de::Error::custom(format!("bad padding {v}")))
    }
}

impl Serialize for ButtonsMode {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.name())
    }
}

impl<'de> Deserialize<'de> for ButtonsMode {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        ButtonsMode::parse(&s)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown buttons mode {s:?}")))
    }
}

/// 設定の `[display]`(SR-21)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Display {
    /// 表の左に1始まりの行番号(既定 false)。
    pub row_numbers: bool,
    /// 一行おきの色(既定 false。色を使わない表示では付けない)。
    pub zebra: bool,
    /// 列の間に `│` を引く(既定 false)。
    pub column_lines: bool,
    /// 列の見出しの行にだけ `│` を引く(screen.header-lines。既定 false)。
    pub header_lines: bool,
    /// 親子で並べた行の名前の前に、木の線(`├─`・`└─`・`│`)を引く(navigation.parent-child-lines。既定 true)。
    pub tree_lines: bool,
    /// 2つ目以降のまとまりの見出しの上に空きの行を入れる(SR-30。既定 false)。
    pub group_gap: bool,
    /// ビューのタブの行(SR-34。既定 always)。
    pub tabs: TabsMode,
    /// 表の上の検索の欄(NV-23。既定 true)。
    pub search_bar: bool,
    /// 設定の帯を出す(既定 true)。
    pub chips: bool,
    /// ビューの帯のボタンの描き方(NV-23。既定 plain)。
    pub buttons: ButtonsMode,
    /// ビューの帯の上下に空ける行の数(NV-23。0〜2 の 0.5 刻み。既定 1)。
    pub bar_padding: Pad,
    /// ヘッダーの上に空ける行の数(SR-1。0〜2 の 0.5 刻み。既定 1)。
    pub top_padding: Pad,
    /// データの1行を最大で「1 + この数」の行の高さまで伸ばす(CV-8。0〜9。既定 0)。
    pub row_extra_lines: u8,
    /// 行を伸ばすときに折り返す列(cell-view.row-lines-columns。既定なし = 全部の列)。
    pub row_wrap: Option<RowWrap>,
    /// 列ごとの幅の既定(cell-view.column-width-config。既定なし)。
    pub column_width: Option<ColumnWidth>,
    /// ノートの欄のフォルダの出し方(SR-29・SR-46。既定 common)。
    pub note_path: NotePath,
    /// ノートの欄の名前の正規表現(SR-47。既定なし)。
    pub note_name: Option<NoteName>,
    /// ビューのタブが帯の1行に入らないとき、検索の欄の行の下に要る行の数だけ並べて全部を見せる(NV-31。既定 false)。
    pub tab_wrap: bool,
    /// NV-31: 検索の欄の行と、その下に並べたタブの行の間に空き行を1つ入れる(既定 false)。
    pub tab_wrap_gap: bool,
}

impl Default for Display {
    fn default() -> Self {
        Display {
            row_numbers: false,
            zebra: false,
            column_lines: false,
            header_lines: false,
            tree_lines: true,
            group_gap: false,
            tabs: TabsMode::Always,
            search_bar: true,
            chips: true,
            buttons: ButtonsMode::Plain,
            bar_padding: Pad::DEFAULT,
            top_padding: Pad::DEFAULT,
            row_extra_lines: 0,
            row_wrap: None,
            column_width: None,
            note_path: NotePath::Common,
            note_name: None,
            tab_wrap: false,
            tab_wrap_gap: false,
        }
    }
}

/// 行を伸ばす設定の上限(CV-8)。
pub const ROW_EXTRA_MAX: u8 = 9;
/// 設定の画面で切り替える上限(CV-8。0 → 1 → 2 → 3 → 0)。
const ROW_EXTRA_CYCLE: u8 = 3;

/// 表示の区画で次に切り替える行を伸ばす数(0 → 1 → 2 → 3 → 0。設定で 4 より上を書いていれば 0 に)。
pub fn next_row_extra_lines(n: u8) -> u8 {
    if n >= ROW_EXTRA_CYCLE {
        0
    } else {
        n + 1
    }
}

impl Display {
    /// 項目を出すか(タブは never でなければ出す。auto の1つだけのときは画面の側が隠す)。
    pub fn get(&self, item: Item) -> bool {
        match item {
            Item::RowNumbers => self.row_numbers,
            Item::Zebra => self.zebra,
            Item::ColumnLines => self.column_lines,
            Item::HeaderLines => self.header_lines,
            Item::TreeLines => self.tree_lines,
            Item::TabWrap => self.tab_wrap,
            Item::TabWrapGap => self.tab_wrap_gap,
            Item::GroupGap => self.group_gap,
            Item::Tabs => self.tabs != TabsMode::Never,
            Item::SearchBar => self.search_bar,
            Item::Chips => self.chips,
            Item::Buttons => self.buttons == ButtonsMode::Box,
            Item::BarPadding => self.bar_padding.0 > 0,
            Item::TopPadding => self.top_padding.0 > 0,
            Item::RowExtraLines => self.row_extra_lines > 0,
            Item::NotePath => self.note_path != NotePath::Off,
        }
    }
}

/// 切り替えられる見せ方(ビューの設定の画面の「表示」の節の並び)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    RowNumbers,
    Zebra,
    ColumnLines,
    GroupGap,
    Tabs,
    SearchBar,
    /// ビューの帯のボタンの描き方(NV-23。`buttons`。plain・box を切り替える)。
    Buttons,
    /// ビューの帯の上下の余白(NV-23。`bar_padding`。0〜2 を 0.5 刻みで順に切り替える)。
    BarPadding,
    /// ヘッダーの上の余白(SR-1。`top_padding`。0〜2 を 0.5 刻みで順に切り替える)。
    TopPadding,
    Chips,
    /// 列の見出しの行にだけ区切り線(screen.header-lines。`header_lines`)。
    HeaderLines,
    /// 親子の線(navigation.parent-child-lines。`tree_lines`)。
    TreeLines,
    /// 入らないタブを下の行に並べる(`tab_wrap`)。
    TabWrap,
    /// 下に並べたタブの上の空き行(`tab_wrap_gap`)。
    TabWrapGap,
    /// 行を伸ばす数(CV-8。`row_extra_lines`。0〜3 を順に切り替える)。
    RowExtraLines,
    /// ノートの欄のフォルダの出し方(SR-46。`note_path`。common・name・full・off を順に切り替える)。
    NotePath,
}

impl Item {
    /// 項目の名前の文言(SR-23)。
    pub const fn msg(self) -> Msg {
        match self {
            Item::RowNumbers => Msg::DisplayRowNumbers,
            Item::Zebra => Msg::DisplayZebra,
            Item::ColumnLines => Msg::DisplayColumnLines,
            Item::HeaderLines => Msg::DisplayHeaderLines,
            Item::TreeLines => Msg::DisplayTreeLines,
            Item::TabWrap => Msg::DisplayTabWrap,
            Item::TabWrapGap => Msg::DisplayTabWrapGap,
            Item::GroupGap => Msg::DisplayGroupGap,
            Item::Tabs => Msg::DisplayTabs,
            Item::SearchBar => Msg::DisplaySearchBar,
            Item::Chips => Msg::DisplayChips,
            Item::Buttons => Msg::DisplayButtons,
            Item::BarPadding => Msg::DisplayBarPadding,
            Item::TopPadding => Msg::DisplayTopPadding,
            Item::RowExtraLines => Msg::DisplayRowExtraLines,
            Item::NotePath => Msg::DisplayNotePath,
        }
    }

    /// 今の言語の項目の名前(画面に出す)。
    pub fn label(self) -> &'static str {
        self.msg().text()
    }
}

/// 「表示」の節の項目と名前(この順で並べる)。名前は日本語の文。画面には今の言語の `Item::label` を出す(SR-23)。
pub const ITEMS: [(Item, &str); 16] = [
    (Item::RowNumbers, Item::RowNumbers.msg().ja()),
    (Item::Zebra, Item::Zebra.msg().ja()),
    (Item::ColumnLines, Item::ColumnLines.msg().ja()),
    (Item::HeaderLines, Item::HeaderLines.msg().ja()),
    (Item::GroupGap, Item::GroupGap.msg().ja()),
    (Item::TreeLines, Item::TreeLines.msg().ja()),
    (Item::Tabs, Item::Tabs.msg().ja()),
    (Item::SearchBar, Item::SearchBar.msg().ja()),
    (Item::Buttons, Item::Buttons.msg().ja()),
    (Item::BarPadding, Item::BarPadding.msg().ja()),
    (Item::TopPadding, Item::TopPadding.msg().ja()),
    (Item::RowExtraLines, Item::RowExtraLines.msg().ja()),
    (Item::NotePath, Item::NotePath.msg().ja()),
    (Item::Chips, Item::Chips.msg().ja()),
    // 画面の高さに入る数を超えるので最後に置く(前からある項目の場所を動かさない)。
    (Item::TabWrap, Item::TabWrap.msg().ja()),
    (Item::TabWrapGap, Item::TabWrapGap.msg().ja()),
];

/// 上書き(どの範囲でも `[display]`。ビューの設定の `display` も)。書いた項目だけ Some。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DisplayOverride {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub row_numbers: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zebra: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column_lines: Option<bool>,
    pub header_lines: Option<bool>,
    pub tree_lines: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_gap: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tabs: Option<TabsMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search_bar: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chips: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buttons: Option<ButtonsMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bar_padding: Option<Pad>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_padding: Option<Pad>,
    /// 範囲(0〜9)の外・整数でない値は持たない(既定にする。警告は読む側。views.rs・profile.rs)。
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "row_extra_lines_in_range"
    )]
    pub row_extra_lines: Option<u8>,
    /// 文字列の並びでない値は持たない。空の並びは「書かない」(警告は読む側。views.rs・profile.rs)。
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "row_wrap_ok"
    )]
    pub row_wrap: Option<RowWrap>,
    /// 表でない値は持たない。1 以上の整数でない幅の列は使わない(警告は読む側。views.rs・profile.rs)。
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "column_width_ok"
    )]
    pub column_width: Option<ColumnWidth>,
    /// 知らない値は持たない(既定にする。警告は読む側。views.rs・profile.rs)。
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "note_path_known"
    )]
    pub note_path: Option<NotePath>,
    /// 空の文字列は「書かない」。読めない正規表現は持たない(警告は読む側。views.rs・profile.rs)。
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "note_name_ok"
    )]
    pub note_name: Option<NoteName>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tab_wrap: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tab_wrap_gap: Option<bool>,
}

/// ビューの上書きの `note_name` を読む(SR-47)。読めない正規表現・文字列でない値・空の文字列は None。
fn note_name_ok<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<NoteName>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        S(String),
        Other(serde::de::IgnoredAny),
    }
    Ok(match Raw::deserialize(d)? {
        Raw::S(s) => NoteName::new(&s).ok().flatten(),
        Raw::Other(_) => None,
    })
}

/// ビューの上書きの `column_width` を読む(cell-view.column-width-config)。表でない値は None。
fn column_width_ok<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<ColumnWidth>, D::Error> {
    let v = toml::Value::deserialize(d)?;
    Ok(ColumnWidth::from_toml(&v).and_then(|(w, _)| w))
}

/// ビューの上書きの `row_wrap` を読む(cell-view.row-lines-columns)。文字列の並びでない値と空の並びは None。
fn row_wrap_ok<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<RowWrap>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        L(Vec<String>),
        Other(serde::de::IgnoredAny),
    }
    Ok(match Raw::deserialize(d)? {
        Raw::L(cols) => RowWrap::new(&cols),
        Raw::Other(_) => None,
    })
}

/// ビューの上書きの `note_path` を読む(SR-46)。知らない値・文字列でない値は None(ビューごと捨てない)。
fn note_path_known<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<NotePath>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        S(String),
        Other(serde::de::IgnoredAny),
    }
    Ok(match Raw::deserialize(d)? {
        Raw::S(s) => NotePath::parse(&s),
        Raw::Other(_) => None,
    })
}

/// 行を伸ばす数の値(CV-8)か: 0〜9 の整数。
pub fn row_extra_lines_ok(v: &toml::Value) -> Option<u8> {
    v.as_integer()
        .filter(|n| (0..=i64::from(ROW_EXTRA_MAX)).contains(n))
        .map(|n| n as u8)
}

/// ビューの上書きの `row_extra_lines` を読む(CV-8)。範囲の外・整数でない値は None(ビューごと捨てない)。
fn row_extra_lines_in_range<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<u8>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Raw {
        I(i64),
        Other(serde::de::IgnoredAny),
    }
    Ok(match Raw::deserialize(d)? {
        Raw::I(n) if (0..=i64::from(ROW_EXTRA_MAX)).contains(&n) => Some(n as u8),
        _ => None,
    })
}

/// 上書きの項目の名前(知らない項目の判定)。
pub const OVERRIDE_KEYS: &[&str] = &[
    "row_numbers",
    "zebra",
    "column_lines",
    "header_lines",
    "tree_lines",
    "group_gap",
    "tabs",
    "search_bar",
    "chips",
    "buttons",
    "bar_padding",
    "top_padding",
    "row_extra_lines",
    "row_wrap",
    "column_width",
    "note_path",
    "note_name",
    "tab_wrap",
    "tab_wrap_gap",
];

impl DisplayOverride {
    pub fn is_empty(&self) -> bool {
        *self == DisplayOverride::default()
    }

    /// 全部の項目を書いた上書き(決まった値の書き出し)。
    pub fn all(d: &Display) -> DisplayOverride {
        DisplayOverride {
            row_numbers: Some(d.row_numbers),
            zebra: Some(d.zebra),
            column_lines: Some(d.column_lines),
            header_lines: Some(d.header_lines),
            tree_lines: Some(d.tree_lines),
            group_gap: Some(d.group_gap),
            tabs: Some(d.tabs),
            search_bar: Some(d.search_bar),
            chips: Some(d.chips),
            buttons: Some(d.buttons),
            bar_padding: Some(d.bar_padding),
            top_padding: Some(d.top_padding),
            row_extra_lines: Some(d.row_extra_lines),
            row_wrap: d.row_wrap,
            column_width: d.column_width,
            note_path: Some(d.note_path),
            note_name: d.note_name,
            tab_wrap: Some(d.tab_wrap),
            tab_wrap_gap: Some(d.tab_wrap_gap),
        }
    }

    /// 真偽の項目の名前の欄(タブとボタンの描き方は別)。知らない名前は None。
    pub fn bool_mut(&mut self, name: &str) -> Option<&mut Option<bool>> {
        Some(match name {
            "row_numbers" => &mut self.row_numbers,
            "tab_wrap" => &mut self.tab_wrap,
            "tab_wrap_gap" => &mut self.tab_wrap_gap,
            "zebra" => &mut self.zebra,
            "column_lines" => &mut self.column_lines,
            "header_lines" => &mut self.header_lines,
            "tree_lines" => &mut self.tree_lines,
            "group_gap" => &mut self.group_gap,
            "search_bar" => &mut self.search_bar,
            "chips" => &mut self.chips,
            _ => return None,
        })
    }

    /// 書いた項目を `d` に当て、当てた項目の名前を返す。
    pub fn apply_to(&self, d: &mut Display) -> Vec<&'static str> {
        let mut out = Vec::new();
        macro_rules! put {
            ($f:ident) => {
                if let Some(v) = self.$f {
                    d.$f = v;
                    out.push(stringify!($f));
                }
            };
        }
        put!(row_numbers);
        put!(zebra);
        put!(column_lines);
        put!(header_lines);
        put!(tree_lines);
        put!(group_gap);
        put!(tabs);
        put!(search_bar);
        put!(chips);
        put!(buttons);
        put!(bar_padding);
        put!(top_padding);
        put!(row_extra_lines);
        put!(note_path);
        put!(tab_wrap);
        put!(tab_wrap_gap);
        if let Some(v) = self.note_name {
            d.note_name = Some(v);
            out.push("note_name");
        }
        if let Some(v) = self.row_wrap {
            d.row_wrap = Some(v);
            out.push("row_wrap");
        }
        // 列ごとに重ねる(狭い範囲に書いた列だけが変わり、広い範囲のほかの列は残る)。
        if let Some(v) = self.column_width {
            d.column_width = Some(match d.column_width {
                Some(base) => base.merged(v),
                None => v,
            });
            out.push("column_width");
        }
        out
    }

    /// 決まった値(上書きを `base` に重ねたもの)。
    pub fn over(&self, base: &Display) -> Display {
        let mut d = *base;
        self.apply_to(&mut d);
        d
    }

    /// 決まった値で項目を出すか。
    pub fn resolve(&self, item: Item, base: &Display) -> bool {
        self.over(base).get(item)
    }

    /// 真偽の項目を `on` にする。土台と同じなら上書きを持たない(違う項目だけ持つ)。
    /// タブは出す(土台が never なら always)か出さない(never)にする。
    pub fn set(&mut self, item: Item, on: bool, base: &Display) {
        let same = base.get(item) == on;
        match item {
            Item::RowNumbers => self.row_numbers = (!same).then_some(on),
            Item::Zebra => self.zebra = (!same).then_some(on),
            Item::ColumnLines => self.column_lines = (!same).then_some(on),
            Item::HeaderLines => self.header_lines = (!same).then_some(on),
            Item::TreeLines => self.tree_lines = (!same).then_some(on),
            Item::TabWrap => self.tab_wrap = (!same).then_some(on),
            Item::TabWrapGap => self.tab_wrap_gap = (!same).then_some(on),
            Item::GroupGap => self.group_gap = (!same).then_some(on),
            Item::SearchBar => self.search_bar = (!same).then_some(on),
            Item::Chips => self.chips = (!same).then_some(on),
            Item::Buttons => {
                let m = if on {
                    ButtonsMode::Box
                } else {
                    ButtonsMode::Plain
                };
                self.set_buttons(m, base);
            }
            Item::BarPadding => {
                let n = match (on, base.bar_padding) {
                    (false, _) => Pad(0),
                    (true, Pad(0)) => Pad::DEFAULT,
                    (true, b) => b,
                };
                self.set_bar_padding(n, base);
            }
            Item::TopPadding => {
                let n = match (on, base.top_padding) {
                    (false, _) => Pad(0),
                    (true, Pad(0)) => Pad::DEFAULT,
                    (true, b) => b,
                };
                self.set_top_padding(n, base);
            }
            Item::RowExtraLines => {
                let n = match (on, base.row_extra_lines) {
                    (false, _) => 0,
                    (true, 0) => 1,
                    (true, b) => b,
                };
                self.set_row_extra_lines(n, base);
            }
            Item::NotePath => {
                let m = match (on, base.note_path) {
                    (false, _) => NotePath::Off,
                    (true, NotePath::Off) => NotePath::Common,
                    (true, b) => b,
                };
                self.set_note_path(m, base);
            }
            Item::Tabs => {
                let m = if !on {
                    TabsMode::Never
                } else if base.tabs == TabsMode::Never {
                    TabsMode::Always
                } else {
                    base.tabs
                };
                self.set_tabs(m, base);
            }
        }
    }

    /// ボタンの描き方を `m` にする(土台と同じなら上書きを持たない。NV-23)。
    pub fn set_buttons(&mut self, m: ButtonsMode, base: &Display) {
        self.buttons = (m != base.buttons).then_some(m);
    }

    /// 帯の余白の行の数を `n` にする(土台と同じなら上書きを持たない。NV-23)。
    pub fn set_bar_padding(&mut self, n: Pad, base: &Display) {
        self.bar_padding = (n != base.bar_padding).then_some(n);
    }

    /// ヘッダーの上の余白を `n` にする(土台と同じなら上書きを持たない。SR-1)。
    pub fn set_top_padding(&mut self, n: Pad, base: &Display) {
        self.top_padding = (n != base.top_padding).then_some(n);
    }

    /// 行を伸ばす数を `n` にする(土台と同じなら上書きを持たない。CV-8)。
    pub fn set_row_extra_lines(&mut self, n: u8, base: &Display) {
        self.row_extra_lines = (n != base.row_extra_lines).then_some(n);
    }

    /// ノートの欄のフォルダの出し方を `m` にする(土台と同じなら上書きを持たない。SR-46)。
    pub fn set_note_path(&mut self, m: NotePath, base: &Display) {
        self.note_path = (m != base.note_path).then_some(m);
    }

    /// タブの行の値を `m` にする(土台と同じなら上書きを持たない)。
    pub fn set_tabs(&mut self, m: TabsMode, base: &Display) {
        self.tabs = (m != base.tabs).then_some(m);
    }
}

#[cfg(test)]
#[path = "test_settings_ledger_unit.rs"]
mod test_settings_ledger_unit;
