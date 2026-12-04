//! モダンな見た目(SR-33): lazygit のように、選びは反転でなく背景の色、窓の枠とキーはアクセントの色、
//! 説明は薄い色。色と飾りだけを変え、画面の文字・印・構成は変えない(SR-26)。
//!
//! 色を使わない表示(SR-10)と `look = "classic"` では None を返し、各部品は今までどおり(反転)に描く。
//! 色はテーマ(SR-26)の色の表から。既定のテーマ(色の表なし)は、端末の地の色を変えない控えめな組。

use super::app::{App, ColorMode};
use mdgrid::theme::{indexed_rgb, to_indexed, Palette};
use ratatui::style::{Color, Modifier, Style};

/// モダンな見た目の色。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Look {
    /// 枠・キー・見出し・選んだタブの札。
    pub accent: Color,
    /// 説明・選んでいないタブ・表の列の区切り。
    pub dim: Color,
    /// 下の帯の上の薄い文字(帯の地の上で読める濃さ)。
    pub band_dim: Color,
    /// 選んでいる行・候補・項目の背景。
    pub sel_bg: Color,
    /// その文字(None なら変えない)。
    pub sel_fg: Option<Color>,
    /// 十字の選び(SR-36 の `cross`)で、今の列の淡い背景。
    pub soft_bg: Color,
    /// アクセントの背景の上の文字(選んだタブの札)。
    pub on_accent: Color,
    /// テーマの色の表があるとき、下の帯の (地, 文字)。ヘッダーと帯の色はテーマのまま(SR-26)。
    pub band: Option<(Color, Color)>,
}

/// 2つの色の中間(t は b の割合)。
pub(crate) fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let m = |x: u8, y: u8| (f32::from(x) * (1.0 - t) + f32::from(y) * t).round() as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2])]
}

/// SR-1・NV-23: 余白の端数を半分の塗りの字で描くときの、帯(とヘッダー)の地の色。色を使わない表示では None。
/// テーマの色の表があれば端末の地と選びの地の間(ボタンの地 `soft_bg` より地に近い)、無ければ控えめな暗い灰色
/// (ボタンの地 `Rgb(40, 40, 48)`・`Indexed(235)` より一段暗く、ボタンが帯の上で見分けられる)。classic でも敷く。
pub(crate) fn bar_bg(app: &App) -> Option<Color> {
    let indexed = match app.color {
        ColorMode::None => return None,
        ColorMode::Indexed => true,
        ColorMode::Rgb => false,
    };
    let c = |rgb: [u8; 3]| {
        if indexed {
            Color::Indexed(to_indexed(rgb))
        } else {
            Color::Rgb(rgb[0], rgb[1], rgb[2])
        }
    };
    Some(match app.palette() {
        Some(p) => c(mix(p.bg, p.sel_bg, 0.25)),
        None if indexed => Color::Indexed(234),
        None => Color::Rgb(30, 30, 36),
    })
}

/// GA-2: ガントの時間軸の地の帯の色。`level` の 1 の位(1)は月か年ごとに交互に敷く帯、2 の位(2)は日の単位の
/// 土日(帯の上にも重ねる)。0・色を使わない表示(SR-15)・テーマが default(色の表なし。端末の地を変えない。SR-40、
/// 決定 gantt-bands-default-theme)では None。
///
/// 色はテーマの地を明暗の逆へ寄せる。段は土日 → 帯 → 帯の上の土日の順に決め、帯は土日より、帯の上の土日は帯より
/// 地から遠くする(帯が主で、土日は控えめ)。寄せ幅は土日 9・帯 18・帯の上の土日 27 から始め(前の段より 9 は先)、
/// 地・選びの地・決めた段のどれとも RGB の成分で 8 以上離れる所まで寄せる。選びの地は、今日の数の反転と選んでいる行の
/// 地(モダンでも classic でも最後は `sel_bg`)で、帯と近いと帯の月で今日の印が見えない(sumi・slate)。
/// 256 色では、番号が違っても色がほぼ同じ組(立方体の 188 = 215 と灰の 253 = 218 など)があるので、番号を色に戻して
/// (`theme::indexed_rgb`)比べる。一行おきの色(24 ビットの (58, 58, 58)、256 色の 237)は `theme::paint` が塗り
/// 替えるので使わない。最初は地と選びの地の間で作ったが、2つが近いテーマで差が数しか出なかった。
pub(crate) fn axis_band(app: &App, level: u8) -> Option<Color> {
    let indexed = match app.color {
        ColorMode::None => return None,
        ColorMode::Indexed => true,
        ColorMode::Rgb => false,
    };
    let p = app.palette()?;
    let level = usize::from(level.min(3));
    if level == 0 {
        return None;
    }
    let light = p.bg.iter().map(|x| u32::from(*x)).sum::<u32>() > 3 * 128;
    let shift = |d: i32| -> [u8; 3] {
        p.bg.map(|x| {
            let v = i32::from(x) + if light { -d } else { d };
            u8::try_from(v.clamp(0, 255)).unwrap_or(0)
        })
    };
    let far = |a: [u8; 3], b: [u8; 3]| (0..3).any(|i| a[i].abs_diff(b[i]) >= 8);
    // (段, 始めの寄せ幅): 土日 → 帯 → 帯の上の土日。
    const ORDER: [(usize, i32); 3] = [(2, 9), (1, 18), (3, 27)];
    if !indexed {
        let mut taken = vec![p.bg, p.sel_bg];
        let mut prev = 0;
        for (l, start) in ORDER {
            let mut d = start.max(prev + 9);
            let mut c = shift(d);
            while (c == [58, 58, 58] || !taken.iter().all(|t| far(c, *t))) && d < 160 {
                d += 1;
                c = shift(d);
            }
            if l == level {
                return Some(Color::Rgb(c[0], c[1], c[2]));
            }
            taken.push(c);
            prev = d;
        }
        return None;
    }
    let far_n = |a: u8, b: u8| match (indexed_rgb(a), indexed_rgb(b)) {
        (Some(x), Some(y)) => far(x, y),
        _ => a != b,
    };
    let mut taken = vec![to_indexed(p.bg), to_indexed(p.sel_bg)];
    let mut prev = 0;
    for (l, start) in ORDER {
        let mut d = start.max(prev + 9);
        let mut n = to_indexed(shift(d));
        while (n == 237 || !taken.iter().all(|t| far_n(n, *t))) && d < 160 {
            d += 2;
            n = to_indexed(shift(d));
        }
        if l == level {
            return Some(Color::Indexed(n));
        }
        taken.push(n);
        prev = d;
    }
    None
}

/// NV-23: 画面の地の色。テーマが画面の地を塗るときはその色、塗らないときは端末の地の色(問い合わせた答え。
/// `App::term_bg`)。色を使わない表示と、分からないときは None。
pub(crate) fn screen_bg(app: &App) -> Option<Color> {
    let indexed = match app.color {
        ColorMode::None => return None,
        ColorMode::Indexed => true,
        ColorMode::Rgb => false,
    };
    let rgb = match app.palette() {
        Some(p) => p.bg,
        None => app.term_bg?,
    };
    Some(if indexed {
        Color::Indexed(to_indexed(rgb))
    } else {
        Color::Rgb(rgb[0], rgb[1], rgb[2])
    })
}

/// 今の設定のモダンな見た目の色。classic か色なしなら None。
pub(crate) fn look(app: &App) -> Option<Look> {
    if app.look_classic {
        return None;
    }
    let indexed = match app.color {
        ColorMode::None => return None,
        ColorMode::Indexed => true,
        ColorMode::Rgb => false,
    };
    let c = |rgb: [u8; 3]| {
        if indexed {
            Color::Indexed(to_indexed(rgb))
        } else {
            Color::Rgb(rgb[0], rgb[1], rgb[2])
        }
    };
    Some(match app.palette() {
        Some(Palette {
            bg,
            fg,
            sel_bg,
            sel_fg,
            colhead,
            band_bg,
            band_fg,
            ..
        }) => Look {
            accent: c(colhead),
            // 薄い文字は地と文字の色から(地との差を 3:1 ほどに保つ)。帯の上は帯の色から。
            dim: c(mix(fg, bg, 0.3)),
            band_dim: c(mix(band_fg, band_bg, 0.3)),
            sel_bg: c(sel_bg),
            sel_fg: Some(c(sel_fg)),
            soft_bg: c(mix(bg, sel_bg, 0.5)),
            on_accent: c(bg),
            band: Some((c(band_bg), c(band_fg))),
        },
        // SR-40: テーマが default なら、端末の地と文字は変えず、accent と selection の上書きだけを使う。
        None => Look {
            accent: app.colors.role("accent").map_or(Color::Cyan, c),
            dim: Color::DarkGray,
            band_dim: Color::DarkGray,
            sel_bg: match app.colors.role("selection") {
                Some(s) => c(s),
                None if indexed => Color::Indexed(237),
                None => Color::Rgb(58, 58, 70),
            },
            sel_fg: None,
            soft_bg: if indexed {
                Color::Indexed(235)
            } else {
                Color::Rgb(40, 40, 48)
            },
            on_accent: Color::Black,
            band: None,
        },
    })
}

impl Look {
    /// 選んでいるものの見た目(反転の代わり)。
    pub(crate) fn selected(&self) -> Style {
        let st = Style::default()
            .bg(self.sel_bg)
            .add_modifier(Modifier::BOLD);
        match self.sel_fg {
            Some(f) => st.fg(f),
            None => st,
        }
    }

    /// 反転を含む見た目を、モダンな見た目に置き換える(反転でなければそのまま)。
    pub(crate) fn swap_reverse(&self, st: Style) -> Style {
        if st.add_modifier.contains(Modifier::REVERSED) {
            let mut s = st;
            s.add_modifier.remove(Modifier::REVERSED);
            s.patch(self.selected())
        } else {
            st
        }
    }

    /// 枠の線の見た目。
    pub(crate) fn border(&self) -> Style {
        Style::default().fg(self.accent)
    }

    /// 薄い文字。
    pub(crate) fn faint(&self) -> Style {
        Style::default().fg(self.dim)
    }

    /// キー(下の帯)。
    pub(crate) fn key(&self) -> Style {
        Style::default()
            .fg(self.accent)
            .add_modifier(Modifier::BOLD)
    }

    /// SR-36: タブの見た目(`on` は選んでいるタブ)。文字は変えない。
    pub(crate) fn tab(&self, tabs: mdgrid::style::Tabs, on: bool) -> Style {
        use mdgrid::style::Tabs;
        let bold = Style::default().add_modifier(Modifier::BOLD);
        match (tabs, on) {
            (Tabs::Pill, true) => self.pill(),
            (Tabs::Underline, true) => bold.fg(self.accent).add_modifier(Modifier::UNDERLINED),
            (Tabs::Segment, true) => self.selected(),
            (Tabs::Segment, false) => self.faint().bg(self.soft_bg),
            (Tabs::Brackets | Tabs::Dim, true) => bold,
            (Tabs::Dim, false) => Style::default().add_modifier(Modifier::DIM),
            (_, false) => self.faint(),
        }
    }

    /// SR-36: 下の帯のキーの見た目。
    pub(crate) fn band_key(&self, band: mdgrid::style::Band) -> Style {
        use mdgrid::style::Band;
        match band {
            Band::Keys => self.key(),
            Band::Boxed => self.key().bg(self.soft_bg),
            Band::Quiet => Style::default().add_modifier(Modifier::BOLD),
        }
    }

    /// 選んだタブの札。
    pub(crate) fn pill(&self) -> Style {
        Style::default()
            .bg(self.accent)
            .fg(self.on_accent)
            .add_modifier(Modifier::BOLD)
    }
}

/// navigation.group-separator: まとまりの区切りの形。色を使わない見た目(classic と色なし)では、帯は色が要るので
/// 横線にする。
pub(crate) fn groups(app: &App) -> mdgrid::style::Groups {
    use mdgrid::style::Groups;
    match (look(app), app.style.groups) {
        (None, Groups::Band) => Groups::Rule,
        (_, g) => g,
    }
}

/// 区切りの横線の字(幅1)。`─` は East Asian Ambiguous なので、`ambiguous_wide`(CV-6)と ASCII の枠では `-`。
pub(crate) fn rule_char(app: &App) -> &'static str {
    if app.ambiguous_wide || app.style.frames == mdgrid::style::Frames::Ascii {
        "-"
    } else {
        "─"
    }
}

/// SR-36: 表の線(モダンな見た目のときだけ。classic と色なしでは線なし)。
pub(crate) fn rules(app: &App) -> mdgrid::style::Rules {
    match look(app) {
        Some(_) => app.style.rules,
        None => mdgrid::style::Rules::None_,
    }
}

/// SR-36: 選びの形(モダンな見た目のときだけ。classic と色なしでは None で、今までの反転)。
pub(crate) fn select(app: &App) -> Option<mdgrid::style::Select> {
    look(app).map(|_| app.style.select)
}
