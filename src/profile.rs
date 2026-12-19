//! 表のプロファイル(CLI-3・SR-44)と、範囲ごとに重ねた決まった値。形は docs/design.md の「設定の形と範囲ごとの上書き」。
//!
//! プロファイルは `[look]`・`[display]`・`[dates]`・`[edit]`・`[new_note]` と `use`。どの範囲(全体・ワークスペース・表・
//! ビュー)でも同じ形で書け、`Profile::read` が同じ読み方をする。`resolve` が既定から狭い範囲へ順に重ねる。
//! 画面に依存しない。

use crate::cells::{Cells, ColStyle};
use crate::colors::{self, Colors};
use crate::display::{ButtonsMode, Display, DisplayOverride, Pad, TabsMode};
use crate::i18n::Msg;
use crate::newnote::{self, NewNote};
use crate::numfmt::{self, FormatLayer, NumFormat};
use crate::relations::{LinkFormat, LinkPath, RenameLinks};
use crate::rules::{self, Rule, RuleLayer};
use crate::schema;
use crate::style::{
    Band, Check, Frames, Groups, Links, Preset, Rules, Select, Status, Style, Tabs, Tags,
};
use crate::theme::Theme;
use crate::types::{DateFormat, Kind, WeekStart};
use std::collections::BTreeMap;

// ---- 警告 ----

/// 設定の警告(CLI-3): 「ファイルの名前: 項目の道筋: 理由」。
pub fn warn(out: &mut Vec<String>, file: &str, path: &str, reason: String) {
    out.push(Msg::SettingWarn.fill(&[&file, &path, &reason]));
}

/// 理由「〜でないので無視した」。
pub fn not(want: Msg) -> String {
    Msg::RsnNot.fill(&[&want.text()])
}

/// 理由「〜のどれかでないので無視した」。
pub fn not_one_of(names: &[&str]) -> String {
    let want = names
        .iter()
        .map(|n| format!("\"{n}\""))
        .collect::<Vec<_>>()
        .join(", ");
    Msg::RsnNot.fill(&[&Msg::WantOneOf.fill(&[&want])])
}

fn join(prefix: &str, key: &str) -> String {
    if prefix.is_empty() {
        key.to_string()
    } else {
        format!("{prefix}.{key}")
    }
}

// ---- テーマの選び ----

/// テーマ(`look.theme`): 名前か、端末の地の明るさで選ぶ明暗の組(SR-39)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeSpec {
    Named(Theme),
    Pair { light: Theme, dark: Theme },
}

impl Default for ThemeSpec {
    fn default() -> Self {
        ThemeSpec::Named(Theme::Default)
    }
}

impl ThemeSpec {
    /// `"auto"` と同じ組。
    pub const AUTO: ThemeSpec = ThemeSpec::Pair {
        light: Theme::Saas,
        dark: Theme::Sumi,
    };

    /// 設定の値を読む(`"auto"`・名前・`{ light, dark }` の表。表の片方を省けば AUTO のその側)。
    pub fn parse(v: &toml::Value) -> Option<ThemeSpec> {
        if let Some(s) = v.as_str() {
            return if s == "auto" {
                Some(ThemeSpec::AUTO)
            } else {
                Theme::parse(s).map(ThemeSpec::Named)
            };
        }
        let t = v.as_table()?;
        let mut light = Theme::Saas;
        let mut dark = Theme::Sumi;
        for (k, x) in t {
            let th = Theme::parse(x.as_str()?)?;
            match k.as_str() {
                "light" => light = th,
                "dark" => dark = th,
                _ => return None,
            }
        }
        Some(ThemeSpec::Pair { light, dark })
    }

    /// 設定の値にする(AUTO は `"auto"`)。
    pub fn to_value(self) -> toml::Value {
        match self {
            ThemeSpec::Named(t) => toml::Value::String(t.name().into()),
            s if s == ThemeSpec::AUTO => toml::Value::String("auto".into()),
            ThemeSpec::Pair { light, dark } => {
                let mut t = toml::Table::new();
                t.insert("light".into(), toml::Value::String(light.name().into()));
                t.insert("dark".into(), toml::Value::String(dark.name().into()));
                toml::Value::Table(t)
            }
        }
    }

    /// 画面に出す名前(`auto`・テーマの名前・`light/dark`)。
    pub fn label(self) -> String {
        match self {
            ThemeSpec::Named(t) => t.name().to_string(),
            s if s == ThemeSpec::AUTO => "auto".to_string(),
            ThemeSpec::Pair { light, dark } => format!("{}/{}", light.name(), dark.name()),
        }
    }

    /// 明暗の組か(端末に問い合わせる)。
    pub fn is_pair(self) -> bool {
        matches!(self, ThemeSpec::Pair { .. })
    }

    /// 使うテーマ。組なら地の明るさ(分からなければ暗い地)で選ぶ。
    pub fn pick(self, light_bg: Option<bool>) -> Theme {
        match self {
            ThemeSpec::Named(t) => t,
            ThemeSpec::Pair { light, dark } => Theme::auto(light_bg, light, dark),
        }
    }
}

// ---- 見た目の層 ----

/// `[look.style]` の部品ごとの形(書いた部品だけ Some)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StyleLayer {
    pub status: Option<Status>,
    pub tags: Option<Tags>,
    pub check: Option<Check>,
    pub select: Option<Select>,
    pub rules: Option<Rules>,
    pub tabs: Option<Tabs>,
    pub frames: Option<Frames>,
    pub band: Option<Band>,
    pub links: Option<Links>,
    pub groups: Option<Groups>,
    pub icons: Option<bool>,
}

macro_rules! style_parts {
    ($m:ident) => {
        $m!(status, Status);
        $m!(tags, Tags);
        $m!(check, Check);
        $m!(select, Select);
        $m!(rules, Rules);
        $m!(tabs, Tabs);
        $m!(frames, Frames);
        $m!(band, Band);
        $m!(links, Links);
        $m!(groups, Groups);
    };
}

impl StyleLayer {
    pub fn is_empty(&self) -> bool {
        *self == StyleLayer::default()
    }

    /// 書いた部品を形に当てる。
    pub fn apply(&self, s: &mut Style) {
        macro_rules! put {
            ($f:ident, $ty:ident) => {
                if let Some(v) = self.$f {
                    s.$f = v;
                }
            };
        }
        style_parts!(put);
        if let Some(b) = self.icons {
            s.icons = b;
        }
    }

    /// 書いた部品の名前(決まった値の出どころに使う)。
    pub fn written(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        macro_rules! name {
            ($f:ident, $ty:ident) => {
                if self.$f.is_some() {
                    out.push(concat!("look.style.", stringify!($f)));
                }
            };
        }
        style_parts!(name);
        if self.icons.is_some() {
            out.push("look.style.icons");
        }
        out
    }

    fn read(&mut self, v: &toml::Value, file: &str, path: &str, w: &mut Vec<String>) {
        let Some(t) = v.as_table() else {
            return warn(w, file, path, not(Msg::WantTable));
        };
        for (k, v) in t {
            let p = join(path, k);
            macro_rules! set {
                ($f:ident, $ty:ident) => {
                    if k == stringify!($f) {
                        match v.as_str().and_then($ty::parse) {
                            Some(x) => self.$f = Some(x),
                            None => warn(w, file, &p, not_one_of($ty::NAMES)),
                        }
                        continue;
                    }
                };
            }
            style_parts!(set);
            if k == "icons" {
                match v.as_bool() {
                    Some(b) => self.icons = Some(b),
                    None => warn(w, file, &p, not(Msg::WantBool)),
                }
                continue;
            }
            warn(w, file, &p, Msg::RsnUnknown.text().to_string());
        }
    }

    fn write(&self, t: &mut toml::Table) {
        macro_rules! out {
            ($f:ident, $ty:ident) => {
                if let Some(v) = self.$f {
                    t.insert(stringify!($f).into(), toml::Value::String(v.name().into()));
                }
            };
        }
        style_parts!(out);
        if let Some(b) = self.icons {
            t.insert("icons".into(), toml::Value::Boolean(b));
        }
    }
}

/// `[look]` の層(書いた項目だけ Some)。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LookLayer {
    pub theme: Option<ThemeSpec>,
    pub preset: Option<Preset>,
    /// `mode = "classic"`(SR-33)。
    pub classic: Option<bool>,
    /// `cells = "rich"`(SR-35)。
    pub rich: Option<bool>,
    pub style: StyleLayer,
    pub columns: BTreeMap<String, ColStyle>,
    /// `[look.colors]` の役割(Palette の欄の順)。
    pub roles: [Option<[u8; 3]>; 16],
    /// `[look.colors.values]`(値の文字は前後の空白を除いて小文字)。
    pub values: Vec<(String, [u8; 3])>,
}

impl LookLayer {
    pub fn is_empty(&self) -> bool {
        *self == LookLayer::default()
    }

    fn read(&mut self, v: &toml::Value, file: &str, path: &str, w: &mut Vec<String>) {
        let Some(t) = v.as_table() else {
            return warn(w, file, path, not(Msg::WantTable));
        };
        for (k, v) in t {
            let p = join(path, k);
            match k.as_str() {
                "theme" => match ThemeSpec::parse(v) {
                    Some(s) => self.theme = Some(s),
                    None => warn(w, file, &p, not(Msg::WantTheme)),
                },
                "preset" => match v.as_str().and_then(Preset::parse) {
                    Some(x) => self.preset = Some(x),
                    None => warn(w, file, &p, not_one_of(Preset::NAMES)),
                },
                "mode" => match v.as_str() {
                    Some("modern") => self.classic = Some(false),
                    Some("classic") => self.classic = Some(true),
                    _ => warn(w, file, &p, not(Msg::WantLook)),
                },
                "cells" => match v.as_str() {
                    Some("rich") => self.rich = Some(true),
                    Some("plain") => self.rich = Some(false),
                    _ => warn(w, file, &p, not(Msg::WantCells)),
                },
                "style" => self.style.read(v, file, &p, w),
                "columns" => self.read_columns(v, file, &p, w),
                "colors" => self.read_colors(v, file, &p, w),
                _ => warn(w, file, &p, Msg::RsnUnknown.text().to_string()),
            }
        }
    }

    fn read_columns(&mut self, v: &toml::Value, file: &str, path: &str, w: &mut Vec<String>) {
        let Some(t) = v.as_table() else {
            return warn(w, file, path, not(Msg::WantCellsColumns));
        };
        for (col, s) in t {
            match s.as_str().and_then(ColStyle::parse) {
                Some(st) => {
                    self.columns.insert(col.clone(), st);
                }
                None => warn(w, file, &join(path, col), not(Msg::WantColStyle)),
            }
        }
    }

    fn read_colors(&mut self, v: &toml::Value, file: &str, path: &str, w: &mut Vec<String>) {
        let Some(t) = v.as_table() else {
            return warn(w, file, path, not(Msg::WantTable));
        };
        for (k, v) in t {
            let p = join(path, k);
            if k == "values" {
                let Some(vals) = v.as_table() else {
                    warn(w, file, &p, not(Msg::WantTable));
                    continue;
                };
                for (item, c) in vals {
                    let pp = join(&p, item);
                    match c.as_str().and_then(colors::parse_color) {
                        Some(rgb) => {
                            let key = colors::value_key(item);
                            if self.values.iter().any(|(x, _)| *x == key) {
                                warn(w, file, &pp, Msg::RsnDuplicateValue.text().to_string());
                            }
                            self.values.retain(|(x, _)| *x != key);
                            self.values.push((key, rgb));
                        }
                        None => warn(w, file, &pp, not(Msg::WantColor)),
                    }
                }
                continue;
            }
            let Some(i) = colors::ROLES.iter().position(|r| r == k) else {
                warn(w, file, &p, Msg::RsnUnknown.text().to_string());
                continue;
            };
            match v.as_str().and_then(colors::parse_color) {
                Some(rgb) => self.roles[i] = Some(rgb),
                None => warn(w, file, &p, not(Msg::WantColor)),
            }
        }
    }

    fn write(&self, t: &mut toml::Table) {
        if let Some(s) = self.theme {
            t.insert("theme".into(), s.to_value());
        }
        if let Some(p) = self.preset {
            t.insert("preset".into(), toml::Value::String(p.name().into()));
        }
        if let Some(c) = self.classic {
            let m = if c { "classic" } else { "modern" };
            t.insert("mode".into(), toml::Value::String(m.into()));
        }
        if let Some(r) = self.rich {
            let m = if r { "rich" } else { "plain" };
            t.insert("cells".into(), toml::Value::String(m.into()));
        }
        if !self.style.is_empty() {
            let mut s = toml::Table::new();
            self.style.write(&mut s);
            t.insert("style".into(), toml::Value::Table(s));
        }
        if !self.columns.is_empty() {
            let c = self
                .columns
                .iter()
                .map(|(k, v)| (k.clone(), toml::Value::String(v.name().into())))
                .collect();
            t.insert("columns".into(), toml::Value::Table(c));
        }
        if self.roles.iter().any(Option::is_some) || !self.values.is_empty() {
            let mut c = toml::Table::new();
            for (name, rgb) in colors::ROLES.iter().zip(self.roles.iter()) {
                if let Some(rgb) = rgb {
                    c.insert((*name).into(), toml::Value::String(colors::hex(*rgb)));
                }
            }
            if !self.values.is_empty() {
                let v = self
                    .values
                    .iter()
                    .map(|(k, rgb)| (k.clone(), toml::Value::String(colors::hex(*rgb))))
                    .collect();
                c.insert("values".into(), toml::Value::Table(v));
            }
            t.insert("colors".into(), toml::Value::Table(c));
        }
    }
}

/// `[dates]` の層。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DatesLayer {
    pub format: Option<DateFormat>,
    pub week_start: Option<WeekStart>,
}

/// `[ai]` の層(ai.write-columns)。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AiLayer {
    /// AI の書き込みで直に書いてよい列。
    pub write: Option<Vec<String>>,
}

impl AiLayer {
    pub fn is_empty(&self) -> bool {
        *self == AiLayer::default()
    }

    fn read(&mut self, v: &toml::Value, file: &str, path: &str, w: &mut Vec<String>) {
        let Some(t) = v.as_table() else {
            return warn(w, file, path, not(Msg::WantTable));
        };
        for (k, v) in t {
            let p = join(path, k);
            match k.as_str() {
                "write" => match v.as_array().and_then(|a| {
                    a.iter()
                        .map(|x| x.as_str().map(str::to_string))
                        .collect::<Option<Vec<String>>>()
                }) {
                    Some(cols) => self.write = Some(cols),
                    None => warn(w, file, &p, not(Msg::WantStringList)),
                },
                _ => warn(w, file, &p, Msg::RsnUnknown.text().to_string()),
            }
        }
    }

    fn to_table(&self) -> toml::Table {
        let mut t = toml::Table::new();
        if let Some(cols) = &self.write {
            let v = cols
                .iter()
                .map(|c| toml::Value::String(c.clone()))
                .collect();
            t.insert("write".into(), toml::Value::Array(v));
        }
        t
    }
}

/// `[edit]` の層。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EditLayer {
    pub candidates: Option<usize>,
    pub add_frontmatter: Option<bool>,
    /// relations.link-format-setting。
    pub link_format: Option<LinkFormat>,
    /// relations.link-path-setting。
    pub link_path: Option<LinkPath>,
    /// cell-edit.rename-note-links-setting。
    pub rename_links: Option<RenameLinks>,
}

impl DatesLayer {
    pub fn is_empty(&self) -> bool {
        *self == DatesLayer::default()
    }

    fn read(&mut self, v: &toml::Value, file: &str, path: &str, w: &mut Vec<String>) {
        let Some(t) = v.as_table() else {
            return warn(w, file, path, not(Msg::WantTable));
        };
        for (k, v) in t {
            let p = join(path, k);
            match k.as_str() {
                "format" => match v.as_str() {
                    Some(s) => match DateFormat::parse(s) {
                        Ok(f) => self.format = Some(f),
                        Err(e) => warn(
                            w,
                            file,
                            &p,
                            Msg::RsnBadDateFormat.fill(&[&crate::config::squash_ws(&e)]),
                        ),
                    },
                    None => warn(w, file, &p, not(Msg::WantDateFormat)),
                },
                "week_start" => match v.as_str() {
                    Some("sun") => self.week_start = Some(WeekStart::Sun),
                    Some("mon") => self.week_start = Some(WeekStart::Mon),
                    _ => warn(w, file, &p, not(Msg::WantWeekStart)),
                },
                _ => warn(w, file, &p, Msg::RsnUnknown.text().to_string()),
            }
        }
    }

    fn to_table(&self) -> toml::Table {
        let mut d = toml::Table::new();
        if let Some(f) = &self.format {
            d.insert("format".into(), toml::Value::String(f.pattern().into()));
        }
        if let Some(ws) = self.week_start {
            let s = if ws == WeekStart::Mon { "mon" } else { "sun" };
            d.insert("week_start".into(), toml::Value::String(s.into()));
        }
        d
    }
}

impl EditLayer {
    pub fn is_empty(&self) -> bool {
        *self == EditLayer::default()
    }

    fn read(&mut self, v: &toml::Value, file: &str, path: &str, w: &mut Vec<String>) {
        let Some(t) = v.as_table() else {
            return warn(w, file, path, not(Msg::WantTable));
        };
        for (k, v) in t {
            let p = join(path, k);
            match k.as_str() {
                "candidates" => match v.as_integer().and_then(|n| usize::try_from(n).ok()) {
                    Some(n) => self.candidates = Some(n),
                    None => warn(w, file, &p, not(Msg::WantIntAtLeast0)),
                },
                "add_frontmatter" => match v.as_bool() {
                    Some(b) => self.add_frontmatter = Some(b),
                    None => warn(w, file, &p, not(Msg::WantBool)),
                },
                "link_format" => match v.as_str().and_then(LinkFormat::parse) {
                    Some(f) => self.link_format = Some(f),
                    None => warn(w, file, &p, not_one_of(&LinkFormat::NAMES)),
                },
                "link_path" => match v.as_str().and_then(LinkPath::parse) {
                    Some(f) => self.link_path = Some(f),
                    None => warn(w, file, &p, not_one_of(&LinkPath::NAMES)),
                },
                "rename_links" => match v.as_str().and_then(RenameLinks::parse) {
                    Some(f) => self.rename_links = Some(f),
                    None => warn(w, file, &p, not_one_of(&RenameLinks::NAMES)),
                },
                _ => warn(w, file, &p, Msg::RsnUnknown.text().to_string()),
            }
        }
    }

    fn to_table(self) -> toml::Table {
        let mut e = toml::Table::new();
        if let Some(n) = self.candidates {
            e.insert("candidates".into(), toml::Value::Integer(n as i64));
        }
        if let Some(b) = self.add_frontmatter {
            e.insert("add_frontmatter".into(), toml::Value::Boolean(b));
        }
        if let Some(f) = self.link_format {
            e.insert("link_format".into(), toml::Value::String(f.name().into()));
        }
        if let Some(f) = self.link_path {
            e.insert("link_path".into(), toml::Value::String(f.name().into()));
        }
        if let Some(f) = self.rename_links {
            e.insert("rename_links".into(), toml::Value::String(f.name().into()));
        }
        e
    }
}

/// ビューの設定(views.toml・見た目の状態)に持つ層の読み書き。読めない所は捨てる(状態は消えても困らない。
/// views.toml の知らない項目の警告は views の検査が出す)。
macro_rules! layer_serde {
    ($ty:ident, $read:expr, $write:expr) => {
        impl serde::Serialize for $ty {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                let t: toml::Table = $write(self);
                serde::Serialize::serialize(&t, s)
            }
        }
        impl<'de> serde::Deserialize<'de> for $ty {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let t = <toml::Table as serde::Deserialize>::deserialize(d)?;
                let mut out = $ty::default();
                $read(&mut out, &toml::Value::Table(t));
                Ok(out)
            }
        }
    };
}

layer_serde!(
    LookLayer,
    |l: &mut LookLayer, v: &toml::Value| l.read(v, "", "", &mut Vec::new()),
    |l: &LookLayer| {
        let mut t = toml::Table::new();
        l.write(&mut t);
        t
    }
);
layer_serde!(
    DatesLayer,
    |l: &mut DatesLayer, v: &toml::Value| l.read(v, "", "", &mut Vec::new()),
    |l: &DatesLayer| l.to_table()
);
layer_serde!(
    EditLayer,
    |l: &mut EditLayer, v: &toml::Value| l.read(v, "", "", &mut Vec::new()),
    |l: &EditLayer| l.to_table()
);

// ---- プロファイル ----

/// 表のプロファイル(書いた項目だけを持つ部分の値)。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Profile {
    /// `use`: 下に敷くテンプレートの名前。
    pub use_: Option<String>,
    pub look: LookLayer,
    pub display: DisplayOverride,
    pub dates: DatesLayer,
    pub edit: EditLayer,
    /// `[ai]`(ai.write-columns)。
    pub ai: AiLayer,
    /// `[new_note]`(1つの項目。狭い範囲に書けば丸ごと代わる)。
    pub new_note: Option<NewNote>,
    /// `[types]`(CE-35): 列の名前 → 型。None は `"auto"`(推定に戻す。広い範囲の型を外す)。
    pub types: BTreeMap<String, Option<Kind>>,
    /// `[rules.<列>]`(CE-36): 列の名前 → 書いた決まりの項目。
    pub rules: BTreeMap<String, RuleLayer>,
    /// `[format.<列>]`(cell-view.number-format): 列の名前 → 書いた数の見せ方の項目。
    pub format: BTreeMap<String, FormatLayer>,
}

impl Profile {
    pub fn is_empty(&self) -> bool {
        *self == Profile::default()
    }

    /// プロファイルの最上位の項目 `key` を読む。プロファイルの項目でなければ false(呼ぶ側が判定する)。
    pub fn read_key(
        &mut self,
        key: &str,
        v: &toml::Value,
        file: &str,
        prefix: &str,
        w: &mut Vec<String>,
    ) -> bool {
        let p = join(prefix, key);
        match key {
            "use" => match v.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                Some(s) => self.use_ = Some(s.to_string()),
                None => warn(w, file, &p, not(Msg::WantString)),
            },
            "look" => self.look.read(v, file, &p, w),
            "display" => read_display(&mut self.display, v, file, &p, w),
            "dates" => self.dates.read(v, file, &p, w),
            "edit" => self.edit.read(v, file, &p, w),
            "ai" => self.ai.read(v, file, &p, w),
            "new_note" => match v.as_table() {
                Some(_) => self.new_note = Some(read_new_note(v, file, &p, w)),
                None => warn(w, file, &p, not(Msg::WantNewNoteTable)),
            },
            "types" => read_types(&mut self.types, v, file, &p, w),
            "rules" => read_rules(&mut self.rules, v, file, &p, w),
            "format" => read_format(&mut self.format, v, file, &p, w),
            _ => return false,
        }
        true
    }

    /// 範囲のファイルの表を読む(ワークスペース・表・ビューの範囲)。アプリ全体の項目は「全体にだけ」、
    /// `skip` に挙げた名前(その場所の自分の項目)は読まずに飛ばし、ほかは知らない項目として警告する。
    pub fn read_scoped(
        t: &toml::Table,
        file: &str,
        prefix: &str,
        skip: &[&str],
        w: &mut Vec<String>,
    ) -> Profile {
        let mut p = Profile::default();
        for (k, v) in t {
            if skip.contains(&k.as_str()) || p.read_key(k, v, file, prefix, w) {
                continue;
            }
            let path = join(prefix, k);
            if schema::LEDGER_KEYS.contains(&k.as_str()) {
                warn(w, file, &path, Msg::RsnLedgerOnly.text().to_string());
            } else if schema::GLOBAL_KEYS.contains(&k.as_str())
                || schema::LEGACY.iter().any(|(old, _)| old == k)
            {
                warn(w, file, &path, Msg::RsnGlobalOnly.text().to_string());
            } else {
                warn(w, file, &path, Msg::RsnUnknown.text().to_string());
            }
        }
        p
    }

    /// 書いた項目を表に書く(画面の書くファイル。ui.toml・workspaces.toml・views.toml)。
    pub fn write(&self, t: &mut toml::Table) {
        if let Some(u) = &self.use_ {
            t.insert("use".into(), toml::Value::String(u.clone()));
        }
        if !self.look.is_empty() {
            let mut l = toml::Table::new();
            self.look.write(&mut l);
            t.insert("look".into(), toml::Value::Table(l));
        }
        if !self.display.is_empty() {
            if let Ok(toml::Value::Table(d)) = toml::Value::try_from(self.display) {
                t.insert("display".into(), toml::Value::Table(d));
            }
        }
        if !self.dates.is_empty() {
            t.insert("dates".into(), toml::Value::Table(self.dates.to_table()));
        }
        if !self.edit.is_empty() {
            t.insert("edit".into(), toml::Value::Table(self.edit.to_table()));
        }
        if !self.ai.is_empty() {
            t.insert("ai".into(), toml::Value::Table(self.ai.to_table()));
        }
        if let Some(n) = &self.new_note {
            if let Ok(v) = toml::Value::try_from(n) {
                t.insert("new_note".into(), v);
            }
        }
        if !self.types.is_empty() {
            let ty = self
                .types
                .iter()
                .map(|(c, k)| {
                    let name = k.map_or("auto", Kind::name);
                    (c.clone(), toml::Value::String(name.to_string()))
                })
                .collect();
            t.insert("types".into(), toml::Value::Table(ty));
        }
        if !self.rules.is_empty() {
            let rs = self
                .rules
                .iter()
                .map(|(c, r)| {
                    let mut t = toml::Table::new();
                    if let Some(b) = r.required {
                        t.insert("required".into(), toml::Value::Boolean(b));
                    }
                    if let Some(vs) = &r.values {
                        let vs = vs.iter().map(|v| toml::Value::String(v.clone())).collect();
                        t.insert("values".into(), toml::Value::Array(vs));
                    }
                    if let Some(then) = &r.then {
                        let then = then
                            .iter()
                            .map(|(value, sets)| {
                                let sets = sets
                                    .iter()
                                    .map(|(c, f)| {
                                        let text = toml::Value::String(f.text.clone());
                                        if !f.if_empty {
                                            return (c.clone(), text);
                                        }
                                        let mut t = toml::Table::new();
                                        t.insert("value".into(), text);
                                        t.insert("if_empty".into(), toml::Value::Boolean(true));
                                        (c.clone(), toml::Value::Table(t))
                                    })
                                    .collect();
                                (value.clone(), toml::Value::Table(sets))
                            })
                            .collect();
                        t.insert("then".into(), toml::Value::Table(then));
                    }
                    if let Some(c) = &r.candidates {
                        let mut ct = toml::Table::new();
                        if let Some(s) = c.sort {
                            ct.insert("sort".into(), toml::Value::String(s.name().into()));
                        }
                        if !c.where_.is_empty() {
                            let wt = c
                                .where_
                                .iter()
                                .map(|(col, vals)| {
                                    let vs = vals
                                        .iter()
                                        .map(|v| toml::Value::String(v.clone()))
                                        .collect();
                                    (col.clone(), toml::Value::Array(vs))
                                })
                                .collect();
                            ct.insert("where".into(), toml::Value::Table(wt));
                        }
                        t.insert("candidates".into(), toml::Value::Table(ct));
                    }
                    for (item, names) in [("icons", &r.icons), ("labels", &r.labels)] {
                        if let Some(names) = names {
                            let names = names
                                .iter()
                                .map(|(v, s)| (v.clone(), toml::Value::String(s.clone())))
                                .collect();
                            t.insert(item.into(), toml::Value::Table(names));
                        }
                    }
                    (c.clone(), toml::Value::Table(t))
                })
                .collect();
            t.insert("rules".into(), toml::Value::Table(rs));
        }
        if !self.format.is_empty() {
            let fs = self
                .format
                .iter()
                .map(|(c, f)| {
                    let mut t = toml::Table::new();
                    if let Some(b) = f.thousands {
                        t.insert("thousands".into(), toml::Value::Boolean(b));
                    }
                    if let Some(d) = f.decimals {
                        t.insert("decimals".into(), toml::Value::Integer(i64::from(d)));
                    }
                    for (item, v) in [("prefix", &f.prefix), ("suffix", &f.suffix)] {
                        if let Some(v) = v {
                            t.insert(item.into(), toml::Value::String(v.clone()));
                        }
                    }
                    (c.clone(), toml::Value::Table(t))
                })
                .collect();
            t.insert("format".into(), toml::Value::Table(fs));
        }
    }

    /// 書いた項目の表。
    pub fn to_table(&self) -> toml::Table {
        let mut t = toml::Table::new();
        self.write(&mut t);
        t
    }
}

/// `[types]` を読む(CE-35)。列の名前 = 型の名前か `"auto"`。知らない型は警告して、その列は書かなかったことにする。
fn read_types(
    out: &mut BTreeMap<String, Option<Kind>>,
    v: &toml::Value,
    file: &str,
    path: &str,
    w: &mut Vec<String>,
) {
    let Some(t) = v.as_table() else {
        return warn(w, file, path, not(Msg::WantTypesTable));
    };
    for (col, v) in t {
        match v.as_str() {
            Some("auto") => {
                out.insert(col.clone(), None);
            }
            Some(s) if Kind::parse(s).is_some() => {
                out.insert(col.clone(), Kind::parse(s));
            }
            _ => warn(w, file, &join(path, col), not(Msg::WantType)),
        }
    }
}

/// `[rules.<列>]` を読む(CE-36)。`required`(真偽)と `values`(文字列の並び)。計算の列・知らない項目・
/// 型の違う値は警告して、その項目は書かなかったことにする。
fn read_rules(
    out: &mut BTreeMap<String, RuleLayer>,
    v: &toml::Value,
    file: &str,
    path: &str,
    w: &mut Vec<String>,
) {
    let Some(t) = v.as_table() else {
        return warn(w, file, path, not(Msg::WantRulesTable));
    };
    for (col, v) in t {
        let cp = join(path, col);
        let Some(items) = v.as_table() else {
            warn(w, file, &cp, not(Msg::WantRuleTable));
            continue;
        };
        if rules::computed(col) {
            warn(w, file, &cp, Msg::RsnRuleComputed.text().to_string());
            continue;
        }
        let mut layer = RuleLayer::default();
        for (k, v) in items {
            let ip = join(&cp, k);
            match k.as_str() {
                "required" => match v.as_bool() {
                    Some(b) => layer.required = Some(b),
                    None => warn(w, file, &ip, not(Msg::WantBool)),
                },
                "values" => {
                    let list: Option<Vec<String>> = v
                        .as_array()
                        .and_then(|a| a.iter().map(|x| x.as_str().map(str::to_string)).collect());
                    match list {
                        Some(l) => layer.values = Some(l),
                        None => warn(w, file, &ip, not(Msg::WantStringList)),
                    }
                }
                "then" => layer.then = read_then(v, file, &ip, w),
                "icons" => layer.icons = read_names(v, file, &ip, w),
                "labels" => layer.labels = read_names(v, file, &ip, w),
                "candidates" => layer.candidates = read_cands(v, file, &ip, w),
                _ => warn(w, file, &ip, Msg::RsnUnknown.text().to_string()),
            }
        }
        // navigation.group-values-icon: 同じ表の values に無い値の字と名前は、警告して使わない(書き誤りに気づけるように)。
        // values を広い範囲に書いたときは、ここでは確かめず、使うときに重ねた values で絞る(`Resolved::value_shown`)。
        if let Some(values) = &layer.values {
            for (item, names) in [("icons", &mut layer.icons), ("labels", &mut layer.labels)] {
                let Some(names) = names else { continue };
                names.retain(|value, _| {
                    let known = values.contains(value);
                    if !known {
                        let p = join(&join(&cp, item), value);
                        warn(w, file, &p, Msg::RsnNotInValues.text().to_string());
                    }
                    known
                });
            }
        }
        out.insert(col.clone(), layer);
    }
}

/// `[rules.<列>.candidates]` を読む(cell-edit.candidates-sort・cell-edit.candidates-where)。`sort` は
/// `"name"`・`"count"`・`"recent"`、`where` は列 → 値の配列(文字列・数・真偽)。知らない項目・型の違う値は、警告して
/// その項目だけ使わない。表でなければ警告して None。
fn read_cands(
    v: &toml::Value,
    file: &str,
    path: &str,
    w: &mut Vec<String>,
) -> Option<rules::Cands> {
    let Some(t) = v.as_table() else {
        warn(w, file, path, not(Msg::WantTable));
        return None;
    };
    let mut c = rules::Cands::default();
    for (k, v) in t {
        let ip = join(path, k);
        match k.as_str() {
            "sort" => match v.as_str().and_then(rules::CandSort::parse) {
                Some(s) => c.sort = Some(s),
                None => warn(w, file, &ip, not_one_of(&rules::CandSort::NAMES)),
            },
            "where" => c.where_ = read_where(v, file, &ip, w),
            _ => warn(w, file, &ip, Msg::RsnUnknown.text().to_string()),
        }
    }
    Some(c)
}

/// `where = { 列 = [値, …] }`(ビューの `where` と同じ形。候補の出し方の `where` と `runs` の `where`)を読む。表でない
/// ものは警告して空、値の並びでない列は警告してその列だけ外す。値の文字・数・真偽は文字にして持つ。
pub(crate) fn read_where(
    v: &toml::Value,
    file: &str,
    path: &str,
    w: &mut Vec<String>,
) -> Vec<(String, Vec<String>)> {
    let Some(m) = v.as_table() else {
        warn(w, file, path, not(Msg::WantTable));
        return Vec::new();
    };
    let mut out = Vec::new();
    for (col, vals) in m {
        let lits: Option<Vec<String>> = vals.as_array().filter(|a| !a.is_empty()).and_then(|a| {
            a.iter()
                .map(|x| match x {
                    toml::Value::String(s) => Some(s.clone()),
                    toml::Value::Integer(n) => Some(n.to_string()),
                    toml::Value::Float(f) => Some(f.to_string()),
                    toml::Value::Boolean(b) => Some(b.to_string()),
                    _ => None,
                })
                .collect()
        });
        match lits {
            Some(l) => out.push((col.clone(), l)),
            None => warn(w, file, &join(path, col), not(Msg::WantValuesArray)),
        }
    }
    out
}

/// `[format.<列>]` を読む(cell-view.number-format)。`thousands`(真偽)・`decimals`(0〜10 の整数)・`prefix`・
/// `suffix`(文字列)。知らない項目・型の違う値・範囲の外の値は、警告してその項目だけ使わない
/// (cell-view.number-format-invalid)。計算の列(`formula.*`)にも書ける。
fn read_format(
    out: &mut BTreeMap<String, FormatLayer>,
    v: &toml::Value,
    file: &str,
    path: &str,
    w: &mut Vec<String>,
) {
    let Some(t) = v.as_table() else {
        return warn(w, file, path, not(Msg::WantTable));
    };
    for (col, v) in t {
        let cp = join(path, col);
        let Some(items) = v.as_table() else {
            warn(w, file, &cp, not(Msg::WantTable));
            continue;
        };
        let mut layer = FormatLayer::default();
        for (k, v) in items {
            let ip = join(&cp, k);
            match k.as_str() {
                "thousands" => match v.as_bool() {
                    Some(b) => layer.thousands = Some(b),
                    None => warn(w, file, &ip, not(Msg::WantBool)),
                },
                "decimals" => match v
                    .as_integer()
                    .and_then(|n| u8::try_from(n).ok())
                    .filter(|n| *n <= numfmt::MAX_DECIMALS)
                {
                    Some(d) => layer.decimals = Some(d),
                    None => warn(w, file, &ip, not(Msg::WantDecimals)),
                },
                "prefix" | "suffix" => match v.as_str() {
                    // 印は人から受け取った台帳にも入っているので、画面を乱せる字は読まない(描くときも置き換える)。
                    Some(s) if s.chars().any(numfmt::unsafe_char) => {
                        warn(w, file, &ip, Msg::RsnControlChars.text().to_string());
                    }
                    Some(s) if k == "prefix" => layer.prefix = Some(s.to_string()),
                    Some(s) => layer.suffix = Some(s.to_string()),
                    None => warn(w, file, &ip, not(Msg::WantString)),
                },
                _ => warn(w, file, &ip, Msg::RsnUnknown.text().to_string()),
            }
        }
        out.insert(col.clone(), layer);
    }
}

/// `[rules.<列>] icons`・`labels` を読む: `値 = "文字"`。表でなければ警告して使わない。文字列でない項目は、警告してその
/// 項目だけ飛ばす(navigation.group-values-icon)。
fn read_names(
    v: &toml::Value,
    file: &str,
    path: &str,
    w: &mut Vec<String>,
) -> Option<rules::Names> {
    let Some(t) = v.as_table() else {
        warn(w, file, path, not(Msg::WantValueTextTable));
        return None;
    };
    let mut out = rules::Names::new();
    for (value, text) in t {
        match text.as_str() {
            Some(s) => {
                out.insert(value.clone(), s.to_string());
            }
            None => warn(w, file, &join(path, value), not(Msg::WantString)),
        }
    }
    Some(out)
}

/// `[rules.<列>.then]` を読む: `値 = { 列 = "入れる文字" }` か `値 = { 列 = { value = "入れる文字", if_empty = true } }`。
/// 表でない `then` は警告して使わない。表でない値の項目・計算の列・形の違う入れる値は、警告してその項目だけ飛ばす。
fn read_then(v: &toml::Value, file: &str, path: &str, w: &mut Vec<String>) -> Option<rules::Then> {
    let Some(t) = v.as_table() else {
        warn(w, file, path, not(Msg::WantRuleTable));
        return None;
    };
    let mut then = rules::Then::new();
    for (value, sets) in t {
        let vp = join(path, value);
        let Some(sets) = sets.as_table() else {
            warn(w, file, &vp, not(Msg::WantRuleTable));
            continue;
        };
        let mut out = BTreeMap::new();
        for (col, text) in sets {
            let cp = join(&vp, col);
            if rules::computed(col) {
                warn(w, file, &cp, Msg::RsnRuleComputed.text().to_string());
                continue;
            }
            if let Some(fill) = read_fill(text, file, &cp, w) {
                out.insert(col.clone(), fill);
            }
        }
        then.insert(value.clone(), out);
    }
    Some(then)
}

/// `then` の1つの入れる値を読む(cell-edit.then-if-empty): 文字か `{ value = "…", if_empty = 真偽 }`。表の形で
/// `value` が無いか文字列でない・`if_empty` が真偽でない・知らない項目があるときは、警告してその列には入れない
/// (書き誤った表を「空でなくても入れる」と読むと、残したい値を上書きするため)。
fn read_fill(v: &toml::Value, file: &str, path: &str, w: &mut Vec<String>) -> Option<rules::Fill> {
    if let Some(s) = v.as_str() {
        return Some(rules::Fill::text(s));
    }
    let Some(t) = v.as_table() else {
        warn(w, file, path, not(Msg::WantThenFill));
        return None;
    };
    let mut fill = rules::Fill::default();
    let mut has_value = false;
    let mut ok = true;
    for (k, item) in t {
        let ip = join(path, k);
        match (k.as_str(), item) {
            ("value", toml::Value::String(s)) => {
                fill.text.clone_from(s);
                has_value = true;
            }
            ("if_empty", toml::Value::Boolean(b)) => fill.if_empty = *b,
            ("value", _) => {
                warn(
                    w,
                    file,
                    &ip,
                    Msg::RsnThenSkip.fill(&[&Msg::WantString.text()]),
                );
                ok = false;
            }
            ("if_empty", _) => {
                warn(
                    w,
                    file,
                    &ip,
                    Msg::RsnThenSkip.fill(&[&Msg::WantBool.text()]),
                );
                ok = false;
            }
            _ => {
                warn(w, file, &ip, Msg::RsnThenUnknown.text().to_string());
                ok = false;
            }
        }
    }
    if ok && !has_value {
        warn(w, file, path, Msg::RsnThenNoValue.text().to_string());
        ok = false;
    }
    ok.then_some(fill)
}

/// ビューの設定(`[table.view.settings]`)の display・look・dates・edit を、設定ファイルと同じ読み方で読む
/// (screen.view-settings-lenient)。誤った項目は1つずつ警告にして、その項目だけ無視する。返すのは読めた display。
pub fn read_view_layers(
    s: &toml::Table,
    file: &str,
    prefix: &str,
    w: &mut Vec<String>,
) -> DisplayOverride {
    let mut d = DisplayOverride::default();
    for (k, v) in s {
        let p = join(prefix, k);
        match k.as_str() {
            "display" => read_display(&mut d, v, file, &p, w),
            "look" => LookLayer::default().read(v, file, &p, w),
            "dates" => DatesLayer::default().read(v, file, &p, w),
            "edit" => EditLayer::default().read(v, file, &p, w),
            _ => {}
        }
    }
    d
}

/// `[display]` を読む(SR-21)。`tabs` の真偽は旧い書き方(CLI-20)として受ける。
fn read_display(
    d: &mut DisplayOverride,
    v: &toml::Value,
    file: &str,
    path: &str,
    w: &mut Vec<String>,
) {
    let Some(t) = v.as_table() else {
        return warn(w, file, path, not(Msg::WantDisplayTable));
    };
    for (k, v) in t {
        let p = join(path, k);
        if k == "tabs" {
            match (v.as_str().and_then(TabsMode::parse), v.as_bool()) {
                (Some(m), _) => d.tabs = Some(m),
                (None, Some(b)) => {
                    let m = if b { TabsMode::Always } else { TabsMode::Never };
                    d.tabs = Some(m);
                    warn(
                        w,
                        file,
                        &p,
                        Msg::RsnMoved.fill(&[&format!("{p} = \"{}\"", m.name())]),
                    );
                }
                _ => warn(w, file, &p, not(Msg::WantTabs)),
            }
            continue;
        }
        // NV-23・SR-1: 帯の上下とヘッダーの上の余白(0〜2 の 0.5 刻み。整数も小数も受ける)。範囲の外・刻みに
        // 合わない値は警告して既定。
        if k == "bar_padding" || k == "top_padding" {
            let n = v
                .as_float()
                .or_else(|| v.as_integer().map(|i| i as f64))
                .and_then(Pad::from_f64);
            match n {
                Some(n) if k == "bar_padding" => d.bar_padding = Some(n),
                Some(n) => d.top_padding = Some(n),
                None => warn(w, file, &p, not(Msg::WantBarPadding)),
            }
            continue;
        }
        // CV-8: 行を伸ばす数(0〜9 の整数)。範囲の外・整数でない値は警告して既定。
        if k == "row_extra_lines" {
            match crate::display::row_extra_lines_ok(v) {
                Some(n) => d.row_extra_lines = Some(n),
                None => warn(w, file, &p, not(Msg::WantRowExtraLines)),
            }
            continue;
        }
        // cell-view.row-lines-columns: 折り返す列の並び。空の並びは書かないのと同じ。文字列の並びでなければ警告。
        if k == "row_wrap" {
            match crate::display::RowWrap::from_toml(v) {
                Some(n) => d.row_wrap = n,
                None => warn(w, file, &p, not(Msg::WantStringList)),
            }
            continue;
        }
        // cell-view.column-width-config: 列ごとの幅。1 以上の整数でない幅は、その列を言って警告し、使わない。
        if k == "column_width" {
            match crate::display::ColumnWidth::from_toml(v) {
                Some((n, bad)) => {
                    d.column_width = n;
                    for c in bad {
                        warn(w, file, &format!("{p}.{c}"), not(Msg::WantIntAtLeast1));
                    }
                }
                None => warn(w, file, &p, not(Msg::WantTable)),
            }
            continue;
        }
        // SR-47: ノートの欄の名前の正規表現。空の文字列は書かないのと同じ。読めなければ警告して使わない。
        if k == "note_name" {
            match v.as_str().map(crate::display::NoteName::new) {
                Some(Ok(n)) => d.note_name = n,
                Some(Err(e)) => warn(w, file, &p, Msg::RsnBadRegex.fill(&[&e.replace('\n', " ")])),
                None => warn(w, file, &p, not(Msg::WantString)),
            }
            continue;
        }
        // SR-46: ノートの欄のフォルダの出し方("common"・"name"・"full"・"off")。
        if k == "note_path" {
            match v.as_str().and_then(crate::display::NotePath::parse) {
                Some(m) => d.note_path = Some(m),
                None => warn(w, file, &p, not(Msg::WantNotePath)),
            }
            continue;
        }
        // NV-23: ボタンの描き方("plain"・"box")。
        if k == "buttons" {
            match v.as_str().and_then(ButtonsMode::parse) {
                Some(m) => d.buttons = Some(m),
                None => warn(w, file, &p, not(Msg::WantButtons)),
            }
            continue;
        }
        match d.bool_mut(k) {
            None => warn(w, file, &p, Msg::RsnUnknown.text().to_string()),
            Some(slot) => match v.as_bool() {
                Some(b) => *slot = Some(b),
                None => warn(w, file, &p, not(Msg::WantBool)),
            },
        }
    }
}

/// `[new_note]`(CE-27)を読む。型の違う値・知らない項目は警告にして飛ばす。
fn read_new_note(v: &toml::Value, file: &str, path: &str, w: &mut Vec<String>) -> NewNote {
    let mut n = NewNote::default();
    let Some(t) = v.as_table() else {
        warn(w, file, path, not(Msg::WantNewNoteTable));
        return n;
    };
    let cols = |v: &toml::Value| {
        v.as_array().and_then(|a| {
            a.iter()
                .map(|x| x.as_str().map(str::to_string))
                .collect::<Option<Vec<String>>>()
        })
    };
    for (k, v) in t {
        let p = join(path, k);
        match k.as_str() {
            "folder" | "name" | "body" => match v.as_str() {
                Some(s) => {
                    let slot = match k.as_str() {
                        "folder" => &mut n.folder,
                        "name" => &mut n.name,
                        _ => &mut n.body,
                    };
                    *slot = s.to_string();
                }
                None => warn(w, file, &p, not(Msg::WantString)),
            },
            "mode" => match v.as_str() {
                Some(s @ ("form" | "editor")) => n.mode = s.to_string(),
                Some(s) => warn(w, file, &p, Msg::RsnBadNoteMode.fill(&[&s])),
                None => warn(w, file, &p, not(Msg::WantString)),
            },
            "name_head" => match v.as_str() {
                Some(s @ ("show" | "hide")) => n.name_head = s.to_string(),
                Some(s) => warn(w, file, &p, Msg::RsnBadNameHead.fill(&[&s])),
                None => warn(w, file, &p, not(Msg::WantString)),
            },
            "ask" | "required" | "hidden" => match cols(v) {
                Some(cs) => {
                    let out = match k.as_str() {
                        "ask" => &mut n.ask,
                        "required" => &mut n.required,
                        _ => &mut n.hidden,
                    };
                    for c in cs {
                        if newnote::not_a_key(&c) || out.contains(&c) {
                            warn(w, file, &p, Msg::RsnBadColumn.fill(&[&c]));
                        } else {
                            out.push(c);
                        }
                    }
                }
                None => warn(w, file, &p, not(Msg::WantColumnNames)),
            },
            "set" => {
                let Some(set) = v.as_table() else {
                    warn(w, file, &p, not(Msg::WantColumnValueTable));
                    continue;
                };
                for (col, x) in set {
                    let pp = join(&p, col);
                    if newnote::not_a_key(col) {
                        warn(w, file, &pp, Msg::RsnBadColumn.fill(&[col]));
                        continue;
                    }
                    match newnote::value_from_toml(x) {
                        Some(nv) => n.set.push((col.clone(), nv)),
                        None => warn(w, file, &pp, not(Msg::WantSetValue)),
                    }
                }
            }
            _ => warn(w, file, &p, Msg::RsnUnknown.text().to_string()),
        }
    }
    n
}

// ---- 範囲と重ね ----

/// 値の出どころの範囲(SR-44)。並びは広い → 狭い。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    Default,
    Config,
    Ui,
    Workspace,
    TableHand,
    TableApp,
    View,
}

/// 値の出どころ(範囲と、ファイル・名前の説明。CLI-21 のコメントと SR-43 の「(この表)」)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    pub place: Place,
    /// 説明(`config.toml`・`views.toml (notes/tasks)`・`workspace Product (.mdgrid/workspace.toml)` など)。
    pub label: String,
    /// テンプレートから来たならその名前。
    pub template: Option<String>,
    /// 台帳の作り手が勧める既定(ワークスペースの印とその表の項目)か。`[look]` は全体より広い範囲として重ねる
    /// (screen.profile-scopes-marker-look)。
    pub by_author: bool,
}

impl Origin {
    pub fn new(place: Place, label: impl Into<String>) -> Origin {
        Origin {
            place,
            label: label.into(),
            template: None,
            by_author: false,
        }
    }

    /// 作り手の勧める既定(印)の出どころにする。
    #[must_use]
    pub fn by_author(mut self, yes: bool) -> Origin {
        self.by_author = yes;
        self
    }

    /// コメントの文(`views.toml (notes/tasks), template night`)。
    pub fn describe(&self) -> String {
        match &self.template {
            Some(t) => format!("{} (template {t})", self.label),
            None => self.label.clone(),
        }
    }
}

/// 重ねる層の1つ。
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub origin: Origin,
    pub profile: Profile,
}

/// 名前を付けたテンプレートの並び(同じ名前はあとのもの。config.toml → ui.toml の順で足す)。
pub type Templates = Vec<(String, Profile)>;

/// テンプレートの名前で引く(あとに足したものが先)。
pub fn template<'a>(ts: &'a Templates, name: &str) -> Option<&'a Profile> {
    ts.iter().rev().find(|(n, _)| n == name).map(|(_, p)| p)
}

/// 重ねて決まった値(画面が使う型)と、項目ごとの出どころ。
#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    pub theme: ThemeSpec,
    pub preset: Preset,
    pub style: Style,
    pub classic: bool,
    pub cells: Cells,
    pub colors: Colors,
    pub display: Display,
    pub date_format: DateFormat,
    pub week_start: WeekStart,
    pub candidates: usize,
    pub add_frontmatter: bool,
    /// `edit.link_format`(relations.link-format-setting)。
    pub link_format: LinkFormat,
    /// `edit.link_path`(relations.link-path-setting)。
    pub link_path: LinkPath,
    /// `edit.rename_links`(cell-edit.rename-note-links-setting)。
    pub rename_links: RenameLinks,
    /// `ai.write`(ai.write-columns): AI の書き込みで直に書いてよい列。`"*"` は全部の列(既定)、空はどの列も書かない。
    pub ai_write: Vec<String>,
    pub new_note: NewNote,
    /// `[types]`(CE-35): 設定で決めた列の型(`"auto"` の列は無い)。
    pub types: BTreeMap<String, Kind>,
    /// `[rules.<列>]`(CE-36): 範囲を重ねた列の決まり。
    pub rules: BTreeMap<String, Rule>,
    /// `[rules.<列>.then]`(cell-edit.then): 列 → 一緒に入れる値。狭い範囲に書けば、その列の分が丸ごと代わる。
    pub then: BTreeMap<String, rules::Then>,
    /// `[rules.<列>] icons`(navigation.group-values-icon): 列 → 値 → 字。狭い範囲に書けば、その列の分が丸ごと代わる。
    pub icons: BTreeMap<String, rules::Names>,
    /// `[rules.<列>] labels`(navigation.group-values-icon): 列 → 値 → 見せる名前。重ね方は icons と同じ。
    pub labels: BTreeMap<String, rules::Names>,
    /// `[rules.<列>.candidates]`(cell-edit.candidates-sort・-where): 列 → 候補の出し方。重ね方は then と同じ。
    pub cands: BTreeMap<String, rules::Cands>,
    /// `[format.<列>]`(cell-view.number-format): 範囲を重ねた列の数の見せ方。
    pub format: BTreeMap<String, NumFormat>,
    /// 項目の道筋 → 出どころ(既定の項目は無い)。
    pub origins: BTreeMap<String, Origin>,
}

impl Default for Resolved {
    fn default() -> Self {
        Resolved {
            theme: ThemeSpec::default(),
            preset: Preset::Sumi,
            style: Style::default(),
            classic: false,
            cells: Cells::default(),
            colors: Colors::default(),
            display: Display::default(),
            date_format: DateFormat::iso(),
            week_start: WeekStart::Sun,
            candidates: 20,
            add_frontmatter: true,
            link_format: LinkFormat::Auto,
            link_path: LinkPath::Shortest,
            rename_links: RenameLinks::Always,
            // 既定は全部の列(`"*"`)。空の並びはどの列も直に書かない(ai.write-columns)。
            ai_write: vec!["*".to_string()],
            new_note: NewNote::default(),
            types: BTreeMap::new(),
            rules: BTreeMap::new(),
            then: BTreeMap::new(),
            icons: BTreeMap::new(),
            labels: BTreeMap::new(),
            cands: BTreeMap::new(),
            format: BTreeMap::new(),
            origins: BTreeMap::new(),
        }
    }
}

impl Resolved {
    /// navigation.group-values-icon・navigation.value-labels-cells: 列 `col` の値 `v` の、値を見せる所(まとまりの
    /// 見出し・カンバンのレーンの題・表のセル・詳細・木の画面の右の欄)に出す文字(「字 名前」。字だけなら「字 値」、
    /// 名前だけなら名前)。字も名前も無い値と、重ねた values に無い値は None(値のまま見せる)。書く値と書き出し
    /// (`--print` など)は値のままなので、ここは画面だけが呼ぶ。
    pub fn value_shown(&self, col: &str, v: &str) -> Option<String> {
        let values = self.rules.get(col)?.values.as_ref()?;
        if !values.iter().any(|x| x == v) {
            return None;
        }
        let pick = |m: &BTreeMap<String, rules::Names>| {
            m.get(col)
                .and_then(|n| n.get(v))
                .filter(|s| !s.trim().is_empty())
                .cloned()
        };
        match (pick(&self.icons), pick(&self.labels)) {
            (None, None) => None,
            (Some(i), None) => Some(format!("{i} {v}")),
            (None, Some(l)) => Some(l),
            (Some(i), Some(l)) => Some(format!("{i} {l}")),
        }
    }

    /// 値の候補の窓での値 `v` の見せ方: 列 `col` の `labels` に名前があれば「名前 値」(字もあれば「字 名前 値」)。
    /// 選ぶ値が分かるように値を残す(書く値は値のまま)。名前の無い値は None(値のまま見せる)。
    pub fn value_choice(&self, col: &str, v: &str) -> Option<String> {
        let named = self
            .labels
            .get(col)
            .and_then(|n| n.get(v))
            .is_some_and(|s| !s.trim().is_empty());
        if !named {
            return None;
        }
        self.value_shown(col, v).map(|s| format!("{s} {v}"))
    }

    /// 道筋の出どころ(無ければ既定)。
    pub fn origin(&self, path: &str) -> Place {
        self.origins.get(path).map_or(Place::Default, |o| o.place)
    }

    fn mark(&mut self, path: &str, o: &Origin) {
        self.origins.insert(path.to_string(), o.clone());
    }

    /// 道筋の出どころ(既定の項目は None)。
    pub fn origin_of(&self, path: &str) -> Option<&Origin> {
        self.origins.get(path)
    }

    /// 1つの層の `[look]` を重ねる。
    fn apply_look(&mut self, l: &LookLayer, o: &Origin) {
        if let Some(pr) = l.preset {
            // 組を書いた層より広い層の部品の形は使わない(SR-44)。
            // まとまりの区切り(groups)は、どの組も決めない部品なので、広い層に書いた値を残す。
            let groups = self.style.groups;
            self.preset = pr;
            self.style = Style::of(pr);
            self.style.groups = groups;
            self.origins
                .retain(|k, _| !k.starts_with("look.style.") || k == "look.style.groups");
            self.mark("look.preset", o);
        }
        l.style.apply(&mut self.style);
        for path in l.style.written() {
            self.mark(path, o);
        }
        if let Some(t) = l.theme {
            // テーマを書いた層より広い層の役割の色は使わない(値の色は使う)。
            self.theme = t;
            self.colors.roles = [None; 16];
            self.origins.retain(|k, _| {
                !k.starts_with("look.colors.") || k.starts_with("look.colors.values")
            });
            self.mark("look.theme", o);
        }
        for (i, c) in l.roles.iter().enumerate() {
            if let Some(c) = c {
                self.colors.roles[i] = Some(*c);
                self.mark(&format!("look.colors.{}", colors::ROLES[i]), o);
            }
        }
        for (k, c) in &l.values {
            self.colors.values.retain(|(x, _)| x != k);
            self.colors.values.push((k.clone(), *c));
            self.mark(&format!("look.colors.values.{k}"), o);
        }
        if let Some(c) = l.classic {
            self.classic = c;
            self.mark("look.mode", o);
        }
        if let Some(r) = l.rich {
            self.cells.rich = r;
            self.mark("look.cells", o);
        }
        for (col, st) in &l.columns {
            self.cells.columns.insert(col.clone(), *st);
            self.mark(&format!("look.columns.{col}"), o);
        }
    }

    /// 1つの層の `[look]` のほか(型・決まり・表示・日付・編集・新しいノート)を重ねる。
    fn apply_rest(&mut self, p: &Profile, o: &Origin) {
        // CE-35: 列の型は列ごとに狭い範囲が勝ち、`"auto"` は広い範囲の型を外す。
        for (col, k) in &p.types {
            match k {
                Some(k) => {
                    self.types.insert(col.clone(), *k);
                }
                None => {
                    self.types.remove(col);
                }
            }
            self.mark(&format!("types.{col}"), o);
        }
        // CE-36: 決まりは列ごと・項目ごとに狭い範囲が勝つ。
        for (col, l) in &p.rules {
            l.apply(self.rules.entry(col.clone()).or_default());
            if l.required.is_some() {
                self.mark(&format!("rules.{col}.required"), o);
            }
            if l.values.is_some() {
                self.mark(&format!("rules.{col}.values"), o);
            }
            if let Some(t) = &l.then {
                self.then.insert(col.clone(), t.clone());
                self.mark(&format!("rules.{col}.then"), o);
            }
            // navigation.group-values-icon: 字と名前は then と同じく、書いた範囲のものが丸ごと代わる。
            if let Some(n) = &l.icons {
                self.icons.insert(col.clone(), n.clone());
                self.mark(&format!("rules.{col}.icons"), o);
            }
            if let Some(n) = &l.labels {
                self.labels.insert(col.clone(), n.clone());
                self.mark(&format!("rules.{col}.labels"), o);
            }
            if let Some(c) = &l.candidates {
                self.cands.insert(col.clone(), c.clone());
                self.mark(&format!("rules.{col}.candidates"), o);
            }
        }
        // cell-view.number-format: 数の見せ方は列ごと・項目ごとに狭い範囲が勝つ。
        for (col, l) in &p.format {
            l.apply(self.format.entry(col.clone()).or_default());
            for (item, written) in [
                ("thousands", l.thousands.is_some()),
                ("decimals", l.decimals.is_some()),
                ("prefix", l.prefix.is_some()),
                ("suffix", l.suffix.is_some()),
            ] {
                if written {
                    self.mark(&format!("format.{col}.{item}"), o);
                }
            }
        }
        for name in p.display.apply_to(&mut self.display) {
            self.mark(&format!("display.{name}"), o);
        }
        if let Some(f) = &p.dates.format {
            self.date_format = f.clone();
            self.mark("dates.format", o);
        }
        if let Some(ws) = p.dates.week_start {
            self.week_start = ws;
            self.mark("dates.week_start", o);
        }
        if let Some(n) = p.edit.candidates {
            self.candidates = n;
            self.mark("edit.candidates", o);
        }
        if let Some(b) = p.edit.add_frontmatter {
            self.add_frontmatter = b;
            self.mark("edit.add_frontmatter", o);
        }
        if let Some(f) = p.edit.link_format {
            self.link_format = f;
            self.mark("edit.link_format", o);
        }
        if let Some(f) = p.edit.link_path {
            self.link_path = f;
            self.mark("edit.link_path", o);
        }
        if let Some(f) = p.edit.rename_links {
            self.rename_links = f;
            self.mark("edit.rename_links", o);
        }
        if let Some(cols) = &p.ai.write {
            self.ai_write.clone_from(cols);
            self.mark("ai.write", o);
        }
        if let Some(n) = &p.new_note {
            self.new_note = n.clone();
            self.mark("new_note", o);
        }
    }

    /// 決まった値をプロファイルの形にする(CLI-21 の出力。既定の値も全部書く)。
    pub fn to_profile(&self) -> Profile {
        let mut p = Profile::default();
        p.look.theme = Some(self.theme);
        p.look.preset = Some(self.preset);
        p.look.classic = Some(self.classic);
        p.look.rich = Some(self.cells.rich);
        let base = Style::of(self.preset);
        let s = &self.style;
        macro_rules! diff {
            ($f:ident, $ty:ident) => {
                if s.$f != base.$f {
                    p.look.style.$f = Some(s.$f);
                }
            };
        }
        style_parts!(diff);
        if s.icons != base.icons {
            p.look.style.icons = Some(s.icons);
        }
        p.look.columns = self.cells.columns.clone();
        p.look.roles = self.colors.roles;
        p.look.values.clone_from(&self.colors.values);
        p.display = DisplayOverride::all(&self.display);
        p.dates.format = Some(self.date_format.clone());
        p.dates.week_start = Some(self.week_start);
        p.edit.candidates = Some(self.candidates);
        p.edit.add_frontmatter = Some(self.add_frontmatter);
        p.edit.link_format = Some(self.link_format);
        p.edit.link_path = Some(self.link_path);
        p.edit.rename_links = Some(self.rename_links);
        p.ai.write = Some(self.ai_write.clone());
        if self.new_note != NewNote::default() {
            p.new_note = Some(self.new_note.clone());
        }
        p.types = self
            .types
            .iter()
            .map(|(c, k)| (c.clone(), Some(*k)))
            .collect();
        p.rules = self
            .rules
            .iter()
            .map(|(c, r)| {
                let l = RuleLayer {
                    required: Some(r.required),
                    values: r.values.clone(),
                    then: self.then.get(c).filter(|t| !t.is_empty()).cloned(),
                    icons: self.icons.get(c).filter(|n| !n.is_empty()).cloned(),
                    labels: self.labels.get(c).filter(|n| !n.is_empty()).cloned(),
                    candidates: self.cands.get(c).cloned(),
                };
                (c.clone(), l)
            })
            .collect();
        p.format = self
            .format
            .iter()
            .map(|(c, f)| (c.clone(), f.to_layer()))
            .collect();
        p
    }
}

/// 1つの層の重ねる分: 先に `use` のテンプレート(あれば)、次に層の値。
/// 無いテンプレートと、テンプレートの中の `use` は `w` があれば警告にする。
fn parts<'a>(
    layer: &'a Layer,
    templates: &'a Templates,
    w: Option<&mut Vec<String>>,
) -> Vec<(&'a Profile, Origin)> {
    let mut out = Vec::new();
    if let Some(name) = &layer.profile.use_ {
        match template(templates, name) {
            Some(t) => {
                if let (Some(w), Some(_)) = (w, &t.use_) {
                    warn(
                        w,
                        &layer.origin.label,
                        &format!("templates.{name}.use"),
                        Msg::RsnNestedUse.text().to_string(),
                    );
                }
                let mut o = layer.origin.clone();
                o.template = Some(name.clone());
                out.push((t, o));
            }
            None => {
                if let Some(w) = w {
                    warn(
                        w,
                        &layer.origin.label,
                        "use",
                        Msg::RsnNoTemplate.fill(&[name]),
                    );
                }
            }
        }
    }
    out.push((&layer.profile, layer.origin.clone()));
    out
}

/// 層を既定から狭い範囲へ順に重ねる(SR-44)。各層は先に `use` のテンプレートを敷く。
/// 無いテンプレートと、テンプレートの中の `use` は警告にする。
/// `[look]` だけは、作り手の勧める既定(印。`Origin::by_author`)の層を全体より広い範囲として先に重ね、そのあとに
/// 人の選んだ層を重ねる(screen.profile-scopes-marker-look)。それぞれの中の順は `layers` のまま。
pub fn resolve(layers: &[Layer], templates: &Templates, w: &mut Vec<String>) -> Resolved {
    let mut r = Resolved::default();
    let author = layers.iter().filter(|l| l.origin.by_author);
    let person = layers.iter().filter(|l| !l.origin.by_author);
    for layer in author.chain(person) {
        for (p, o) in parts(layer, templates, None) {
            r.apply_look(&p.look, &o);
        }
    }
    for layer in layers {
        for (p, o) in parts(layer, templates, Some(&mut *w)) {
            r.apply_rest(p, &o);
        }
    }
    r
}

/// `キー = 値` の1行(表の値は1行の表 `{ light = …, dark = … }` で書く)。
pub fn key_line(k: &str, v: &toml::Value) -> String {
    let mut one = toml::Table::new();
    one.insert(k.to_string(), toml::Value::Boolean(true));
    let key = toml::to_string(&one).unwrap_or_default();
    let key = key.trim_end().trim_end_matches("true").trim_end();
    format!("{key} {v}\n")
}

/// 決まった値を `--print-config --resolved` の TOML にする(CLI-21): 区画ごとに、各項目の上に出どころのコメント。
pub fn resolved_toml(r: &Resolved) -> String {
    let t = r.to_profile().to_table();
    let mut out = String::new();
    // cli.resolved-config-origin-nested: 層が表を丸ごと書く項目(`rules.<列>.icons` など)は、その表の道筋にだけ
    // 出どころを持つので、中の項目は近い親の道筋の出どころを使う。
    let origin = |path: &str| -> String {
        r.origins
            .iter()
            .filter(|(k, _)| *k == path || k.starts_with(&format!("{path}.")))
            .map(|(_, o)| o.describe())
            .next()
            .or_else(|| {
                path.match_indices('.')
                    .rev()
                    .find_map(|(i, _)| r.origins.get(&path[..i]))
                    .map(Origin::describe)
            })
            .unwrap_or_else(|| "default".to_string())
    };
    fn scalar_lines(
        out: &mut String,
        t: &toml::Table,
        path: &str,
        origin: &dyn Fn(&str) -> String,
    ) -> Vec<(String, toml::Table)> {
        let mut subs = Vec::new();
        for (k, v) in t {
            let p = join(path, k);
            match v {
                toml::Value::Table(s) if !(path == "look" && k == "theme") => {
                    subs.push((p, s.clone()));
                }
                _ => {
                    out.push_str(&format!("# {}\n", origin(&p)));
                    out.push_str(&key_line(k, v));
                }
            }
        }
        subs
    }
    let mut queue: Vec<(String, toml::Table)> = Vec::new();
    for (k, v) in &t {
        if let toml::Value::Table(s) = v {
            queue.push((k.clone(), s.clone()));
        }
    }
    while let Some((path, table)) = (!queue.is_empty()).then(|| queue.remove(0)) {
        if path == "new_note" {
            out.push_str(&format!("\n# {}\n", origin("new_note")));
            let mut one = toml::Table::new();
            one.insert("new_note".into(), toml::Value::Table(table));
            out.push_str(&toml::to_string(&one).unwrap_or_default());
            continue;
        }
        out.push_str(&format!("\n[{path}]\n"));
        let subs = scalar_lines(&mut out, &table, &path, &origin);
        for s in subs.into_iter().rev() {
            queue.insert(0, s);
        }
    }
    out
}

#[cfg(test)]
#[path = "test_profile_unit.rs"]
mod tests;
