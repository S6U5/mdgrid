//! 試験が使う小さな道具(lib・実行ファイル・結合の試験の3つから呼ぶので、lib に置く)。

/// この環境では、ファイルの許可(読むだけ・書けないフォルダ)が効かないか。root で動かすと、書けないはずの
/// 所にも書けてしまうので、許可に頼る試験は前提が崩れる。そういう試験は、これが true なら飛ばす
/// (クラウドのセッションやコンテナは root のことが多い。CI は root でないので、そこで確かめる)。
/// 実際に、書けないフォルダへ書けるかを試して決める。
#[must_use]
pub fn permissions_ignored() -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("mdgrid-perm-probe-{}", std::process::id()));
        if std::fs::create_dir_all(&dir).is_err() {
            return false;
        }
        let locked = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).is_ok();
        let wrote = locked && std::fs::write(dir.join("probe"), b"").is_ok();
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755));
        let _ = std::fs::remove_dir_all(&dir);
        wrote
    }
    #[cfg(not(unix))]
    {
        false
    }
}

/// 許可が効かない環境なら、飛ばすことを標準エラーに出して true を返す。試験の頭で
/// `if mdgrid::testkit::skip_without_permissions("...") { return; }` と使う。
#[must_use]
pub fn skip_without_permissions(test: &str) -> bool {
    let skip = permissions_ignored();
    if skip {
        eprintln!("skipped: {test} (file permissions do not bind here; running as root)");
    }
    skip
}
