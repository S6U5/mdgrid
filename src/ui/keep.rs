//! workspace.switch-keep: この起動のあいだに開いた表(`App`)を、ほかのワークスペースへ移ったあとも覚えておき、
//! 戻ってきたら開き直さずにそのまま使う(変わったノートだけを読み直す。BV-9 の poll)。
//! 覚えるのは、ためた変更が無く、並べた表(stack)でない表だけ。設定のファイルか、表の印(`.mdgrid/workspace.toml`)・
//! `.obsidian/types.json`・開いた `.base` が覚えたあとに変わっていれば使わずに開き直す(古い設定のまま見せないため)。

use super::App;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// 覚えておく表の数の上限。超えたら、いちばん前に覚えたものから捨てる(ノートの中身を持つので、増やしすぎない)。
pub const KEEP_LIMIT: usize = 4;

/// 表を覚える鍵: 開いた所(実体のパス)と、`-w` のワークスペースの名前(離れる表では、その表を開いたときの `-w`。
/// 移る先では、移るときの `-w`)。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeepKey {
    path: PathBuf,
    workspace: Option<String>,
}

impl KeepKey {
    pub fn new(path: &Path, workspace: Option<String>) -> KeepKey {
        KeepKey {
            path: std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf()),
            workspace,
        }
    }
}

/// 設定のファイルの名前と、更新時刻と大きさ(無いファイルは None)。覚えたときと違えば使わない。
pub type Stamp = Vec<(PathBuf, Option<(SystemTime, u64)>)>;

/// 表の見え方に効くファイルの今の印。`config_dir` の直下のファイル(config.toml・ui.toml・views.toml・
/// workspaces.toml など)、`--config` で渡したファイル、開いた所とその上のフォルダの `.mdgrid/workspace.toml` と
/// `.obsidian/types.json`、開いた所そのもの(`.base` のファイルなら中身が変わる)。
pub fn stamp(config_dir: Option<&Path>, explicit: Option<&Path>, target: &Path) -> Stamp {
    let mut files: Vec<PathBuf> = Vec::new();
    if let Some(dir) = config_dir {
        if let Ok(rd) = std::fs::read_dir(dir) {
            let mut here: Vec<PathBuf> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file())
                .collect();
            here.sort();
            files.extend(here);
        }
    }
    files.extend(explicit.map(Path::to_path_buf));
    let real = std::fs::canonicalize(target).unwrap_or_else(|_| target.to_path_buf());
    files.push(real.clone());
    for dir in real.ancestors() {
        files.push(
            dir.join(mdgrid::workspace::MARKER_DIR)
                .join(mdgrid::workspace::MARKER_FILE),
        );
        files.push(dir.join(".obsidian").join("types.json"));
    }
    files
        .into_iter()
        .map(|f| {
            let m = std::fs::metadata(&f)
                .ok()
                .and_then(|m| Some((m.modified().ok()?, m.len())));
            (f, m)
        })
        .collect()
}

struct Entry {
    key: KeepKey,
    /// 表の範囲が workspaces.toml のワークスペース(か `-w` で選んだもの)なら、その名前。`-w` を付けずに開いた
    /// 表でも、範囲がそのワークスペースなら、`-w` を付けて戻るときに同じ表とみなす。
    scope: Option<String>,
    stamp: Stamp,
    app: App,
    editor: String,
}

impl Entry {
    /// 移る先の鍵に使える表か: 同じ所で、`-w` が同じか、`-w` の名前がこの表の範囲のワークスペース。
    fn fits(&self, want: &KeepKey) -> bool {
        self.key.path == want.path
            && (self.key.workspace == want.workspace
                || (want.workspace.is_some() && self.scope == want.workspace))
    }
}

/// 覚えている表の集まり(古い順)。
#[derive(Default)]
pub struct Kept {
    entries: Vec<Entry>,
}

impl Kept {
    /// 覚えてよい表か: ためた変更が無く、並べた表でない(並べた表は開き直しの道が別で、ページの形を持つため)。
    pub fn keepable(app: &App) -> bool {
        app.changes.count() == 0 && app.stack.is_none()
    }

    /// 表を覚える。同じ鍵の古いものは置き換え、上限を超えたら古いものから捨てる。覚えられない表は捨てる。
    pub fn put(&mut self, key: KeepKey, stamp: Stamp, app: App, editor: String) {
        self.forget(&key);
        if !Kept::keepable(&app) {
            return;
        }
        let scope = app.scope.as_ref().and_then(|s| {
            matches!(
                s.source,
                mdgrid::workspace::Source::App | mdgrid::workspace::Source::Chosen
            )
            .then(|| s.name.clone())
        });
        self.entries.push(Entry {
            key,
            scope,
            stamp,
            app,
            editor,
        });
        while self.entries.len() > KEEP_LIMIT {
            self.entries.remove(0);
        }
    }

    /// 鍵の表を取り出す。設定の印が覚えたときと違えば、捨てて None(開き直す)。
    pub fn take(&mut self, key: &KeepKey, now: &Stamp) -> Option<(App, String)> {
        let i = self.entries.iter().position(|e| e.fits(key))?;
        let e = self.entries.remove(i);
        (e.stamp == *now).then_some((e.app, e.editor))
    }

    /// 鍵の表を捨てる。
    pub fn forget(&mut self, key: &KeepKey) {
        self.entries.retain(|e| !e.fits(key));
    }

    /// 覚えている数。
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 覚えていないか。
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl App {
    /// workspace.switch-keep: 覚えておいた表に戻ったとき、移る前の予約と終わりの印を捨てて表の画面に戻し、
    /// 離れているあいだに外で変わったノートを読み直す(BV-9。変わっていないノートは読まない)。
    pub fn resume_kept(&mut self) {
        self.quit = false;
        self.drop_switch();
        self.set_mode(super::keymap::Mode::Table);
        self.message = None;
        self.poll();
    }
}
