//! mdgrid の実行ファイル: 引数(CLI-1・CLI-2・CLI-4。clap で読み、補完と man も同じ定義から出す CLI-13)、設定の読み込み(CLI-3)、端末の準備と後始末、イベントのループ。

#![cfg_attr(test, allow(clippy::disallowed_methods))]

mod apply;
mod body_cli;
mod diff;
mod edit;
mod mcp;
mod reopen;
mod ui;
mod ws_cli;

use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::{CommandFactory, Parser, ValueEnum, ValueHint};
use clap_complete::Shell;
use mdgrid::base::{self, Base};
use mdgrid::condition;
use mdgrid::config::{self, Config};
use mdgrid::i18n::{self, Lang, Language, Msg};
use mdgrid::print;
use mdgrid::resume::Reopen;
use mdgrid::source::csv::Csv;
use mdgrid::source::markdown::Markdown;
use mdgrid::source::{Source, Value};
use mdgrid::views;
use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::event::{self, Event, KeyModifiers, MouseButton, MouseEventKind};
use ratatui::crossterm::terminal::{
    self, BeginSynchronizedUpdate, EndSynchronizedUpdate, EnterAlternateScreen,
    LeaveAlternateScreen,
};
use ratatui::crossterm::{cursor, execute};
use ratatui::Terminal;
use std::ffi::OsString;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};
use ui::stack::StackRequest;
use ui::startup::Startup;
use ui::{App, ColorMode};

/// 使い方(`--help`。CLI-2)の日本語(試験が中身を見る)。文は台帳(SR-23)にある。
#[cfg(test)]
const USAGE: &str = Msg::Usage.ja();

/// 今の言語の使い方(SR-23)。
fn usage() -> &'static str {
    // 言語を名指ししない(台帳を足すだけで言語が増えるように。SR-23)。
    Msg::Usage.text()
}

/// 1回に読むノートの数(BV-16)。描画のたびにこの分だけ進める。
const LOAD_BUDGET: usize = 200;

#[derive(Debug, PartialEq, Eq)]
enum Command {
    Help,
    Version,
    /// CLI-11: 既定の設定を出す。
    PrintConfig,
    /// CLI-21: その表で効く設定を、出どころのコメント付きで出す(開くパス)。
    PrintResolved(Vec<PathBuf>),
    /// CLI-20: 設定ファイルを今の形に写して出す。
    MigrateConfig,
    /// CLI-13: シェルの補完の定義を出す。
    Completions(Shell),
    /// CLI-13: man ページを出す。
    Man,
    /// ai.agent-guide: AI エージェント向けの手引きを出す。
    AgentGuide,
    /// CLI-17: CSV・JSON の値をノートに当てる(開くパスと、読むファイルと、書くか)。
    Apply(Vec<PathBuf>, PathBuf, bool, Option<String>),
    /// ai.body-edit-command: 本文の直しの並びをノートに当てる(開くパスと、読むファイルと、書くかと、AI の理由)。
    EditBody(Vec<PathBuf>, PathBuf, bool, Option<String>),
    /// CLI-5: 画面を出さずにビューの表を出す(開くパスと形と、先頭にパスの列を足すか(CLI-14)と、
    /// 絞り込みの式と並べ替え(CLI-16))。
    Print(Vec<PathBuf>, PrintFormat, bool, Vec<String>, Vec<String>),
    /// CLI-23: 画面を出さずに、ビューの行の問題(型と決まりに合わない値)を出す(開くパス)。
    /// cli.check-template: 真なら、本文と雛形の見出しも比べる。
    Check(Vec<PathBuf>, bool),
    /// condition.count: 画面を出さずに、ビューの行の数を出す(開くパスと絞り込みの式)。
    Count(Vec<PathBuf>, Vec<String>),
    Mcp(Vec<PathBuf>),
    /// notice.cli: 画面を出さずに、通知の欄の項目を出す(開くパス)。
    Notices(Vec<PathBuf>),
    Notify(Vec<PathBuf>),
    /// routine.cli: 画面を出さずに、来ているルーチンの回を作る(開くパス)。
    Runs(Vec<PathBuf>),
    /// OUT-3: 画面(`/dev/tty`)で選んだ行のパスか列の値を出す(開くパスと出すもの)。
    Pick(Vec<PathBuf>, Pick),
    /// WS-3・WS-7: ワークスペースの操作(画面を出さない)。
    Workspace(ws_cli::Op),
    /// cli.new-note-create: 画面を出さずに新しいノートを作る(開くフォルダと名前と `列=値` の並び)。
    NewNote(Vec<PathBuf>, String, Vec<String>, Option<String>),
    /// cli.recent-cli: 画面を出さずに、最近開いた表を出す。
    Recent,
    Run(Vec<PathBuf>),
}

/// `--pick` で出すもの(OUT-3)。
#[derive(Debug, Clone, PartialEq, Eq)]
enum Pick {
    /// ノートのパス(起動の引数のフォルダにノートの相対のパスをつないだもの)。
    Path,
    /// 列の値(列の名前)。
    Column(String),
}

impl Pick {
    fn of(what: String) -> Pick {
        if what == "path" {
            Pick::Path
        } else {
            Pick::Column(what)
        }
    }
}

/// `--print` の形(CLI-5)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum PrintFormat {
    Csv,
    Tsv,
    Json,
    Md,
}

impl PrintFormat {
    fn lib(self) -> print::Format {
        match self {
            PrintFormat::Csv => print::Format::Csv,
            PrintFormat::Tsv => print::Format::Tsv,
            PrintFormat::Json => print::Format::Json,
            PrintFormat::Md => print::Format::Md,
        }
    }
}

/// 引数の定義(CLI-2・CLI-13)。読み取り・補完・man はこの1つから作る。
/// `--help` は clap の英語の案内でなく USAGE を出すので、clap の help と version の旗は切る。
#[derive(Debug, Parser)]
#[command(
    name = "mdgrid",
    bin_name = "mdgrid",
    version,
    about = "Markdown のフロントマターを端末の表で見て直す",
    long_about = "フォルダの中の Markdown のノートを行、フロントマターのキーを列にした表を開く。\n.base を渡すと、その table ビューで開く(ノートはルートフォルダの下から探す)。\n.md のファイルを渡すと、そのフォルダを開いてその行を選ぶ。\n.csv・.tsv のファイルを渡すと、1行目を列の名前にした表として開く。\n引数が無ければ今のフォルダを開く(places.toml に登録した表があれば、その一覧を重ねる)。\n印 .mdgrid/workspace.toml の open に表を書いたフォルダは、その表を開く。",
    disable_help_flag = true,
    disable_version_flag = true,
    args_override_self = true,
    group(clap::ArgGroup::new("writes").args(["apply", "edit_body"]).multiple(false))
)]
struct Cli {
    /// 開く .base(1つ)かフォルダ(1つ以上)か .md のファイル(そのフォルダを開いてその行を選ぶ)。無ければ今のフォルダ
    #[arg(value_name = Msg::ValuePath.ja(), value_hint = ValueHint::AnyPath)]
    paths: Vec<PathBuf>,
    /// .base のそのビューで開く(無ければ先頭のビュー。--print では mdgrid のビューも探す)
    #[arg(long, value_name = Msg::ValueName.ja(), allow_hyphen_values = true)]
    view: Option<String>,
    /// このワークスペースで開く(パスが無ければその最初の表。WS-3)
    #[arg(short = 'w', long, value_name = Msg::ValueName.ja(), allow_hyphen_values = true)]
    workspace: Option<String>,
    /// 印の open の表ではなく、フォルダそのものを開く(CLI-1)
    #[arg(long)]
    raw: bool,
    /// 印 .mdgrid/workspace.toml(-w があればそのワークスペース)のこの名前の表を、open の表の代わりに開く(cli.table-open)
    #[arg(long, value_name = Msg::ValueName.ja(), allow_hyphen_values = true, conflicts_with_all = ["raw", "session", "resume", "sessions", "recent", "workspaces", "add_to", "remove_from", "remove_workspace", "init_workspace", "starters"])]
    table: Option<String>,
    /// ワークスペースのページ([[page]])を、表を縦に並べた形で開く(stack.page-cli)
    #[arg(long, value_name = Msg::ValueName.ja(), allow_hyphen_values = true, conflicts_with_all = ["view", "print", "pick", "check", "count", "notices", "notify", "runs", "apply", "workspaces", "add_to", "remove_from", "remove_workspace", "init_workspace", "starters", "new_note"])]
    page: Option<String>,
    /// 読むだけで開く(編集も保存もしない)
    #[arg(long)]
    readonly: bool,
    /// 色なしで出す
    #[arg(long)]
    no_color: bool,
    /// 今のフォルダで最後に開いていた表とビューで開く(無ければ引数なしと同じ。resume.continue)
    #[arg(long = "continue", conflicts_with_all = ["paths", "view", "workspace", "raw", "page", "print", "pick", "check", "apply", "workspaces", "add_to", "remove_from", "remove_workspace", "init_workspace", "starters", "new_note", "print_config", "migrate_config", "completions", "man"])]
    resume: bool,
    /// その名前で保存したセッション(sessions.toml)の表示で開く(表・ビュー・絞り込み・並び・列。cli.session-save)
    #[arg(short = 's', long, value_name = Msg::ValueName.ja(), allow_hyphen_values = true, conflicts_with_all = ["view", "raw", "resume", "print", "pick", "check", "count", "notices", "notify", "runs", "apply", "workspaces", "add_to", "remove_from", "remove_workspace", "init_workspace", "starters", "new_note", "print_config", "migrate_config", "completions", "man"])]
    session: Option<String>,
    /// 保存したセッション(sessions.toml)の名前と開くフォルダを1行ずつ出す(cli.session-screen-list)
    #[arg(long, conflicts_with_all = ["paths", "session", "view", "workspace", "raw", "resume", "print", "pick", "check", "count", "notices", "notify", "runs", "apply", "workspaces", "add_to", "remove_from", "remove_workspace", "init_workspace", "starters", "new_note", "print_config", "migrate_config", "completions", "man"])]
    sessions: bool,
    /// 画面で開いた表を新しい順に「パス(タブ)ビューの名前(タブ)最後に開いた日時」の1行ずつ出す(cli.recent-cli)
    #[arg(long, conflicts_with_all = ["paths", "view", "workspace", "raw", "resume", "print", "pick", "check", "count", "notices", "notify", "runs", "apply", "workspaces", "add_to", "remove_from", "remove_workspace", "init_workspace", "starters", "new_note", "print_config", "migrate_config", "completions", "man"])]
    recent: bool,
    /// この設定ファイルを読む(既定は $XDG_CONFIG_HOME/mdgrid/config.toml)
    #[arg(long, value_name = Msg::ValuePath.ja(), allow_hyphen_values = true, value_hint = ValueHint::FilePath)]
    config: Option<PathBuf>,
    /// 画面を出さずに、ビューの表を標準出力に出す(ノートは書き換えない)
    #[arg(long)]
    print: bool,
    /// --print の形(既定は csv)
    #[arg(long, value_name = Msg::ValueFormat.ja(), value_enum, requires = "print")]
    format: Option<PrintFormat>,
    /// --print の表の先頭に各行のノートのパスの列(path)を足す
    #[arg(long, requires = "print")]
    with_path: bool,
    /// .base の式が真の行だけを --print・--count に出す(何度でも。.base のビューでは、その絞り込みと両方)
    #[arg(long, value_name = Msg::ValueExpr.ja(), allow_hyphen_values = true)]
    filter: Vec<String>,
    /// --print をこの列で並べる(列[:asc|:desc]。何度でも。ビューの並べ替えの代わり)
    #[arg(long, value_name = Msg::ValueSort.ja(), requires = "print", allow_hyphen_values = true)]
    sort: Vec<String>,
    /// 画面を出さずに、ビューの行の型と決まりに合わない値を1行ずつ出す(あれば終了コード 1)
    #[arg(long, conflicts_with_all = ["print", "pick"])]
    check: bool,
    /// 画面を出さずに、ビューの行の数を出す(condition.count)
    #[arg(long, conflicts_with_all = ["print", "pick", "check", "apply"])]
    count: bool,
    /// 標準入出力で MCP(JSON-RPC)を話し、AI に台帳を読む・直す道具を渡す(ai.mcp-server)
    #[arg(long, conflicts_with_all = ["print", "pick", "check", "apply", "count"])]
    mcp: bool,
    /// --print・--pick・--count で、いつも隠す名前の条件(hide)を当てない(condition.show-hidden-cli)
    #[arg(long)]
    show_hidden: bool,
    /// 画面を出さずに、通知の欄([[notices]])の項目を1行ずつ出す(notice.cli)
    #[arg(long, conflicts_with_all = ["print", "pick", "check", "apply", "count"])]
    notices: bool,
    /// 画面を出さずに、[[notify]] の項目を1回確かめて、新しく当たった行を知らせる(notify.cli)
    #[arg(long, conflicts_with_all = ["print", "pick", "check", "apply", "count", "notices"])]
    notify: bool,
    /// 画面を出さずに、ルーチンの表(印の runs)の来ている回のノートを作り、作ったパスを1行ずつ出す(routine.cli。
    /// 旗の名前は仮決め: tbd~routine.names)
    #[arg(long, conflicts_with_all = ["print", "pick", "check", "apply", "count", "notices", "notify"])]
    runs: bool,
    /// --print の形の CSV・JSON(- で標準入力)の値をノートに当てる(既定は差分だけ。--yes で書く)
    #[arg(long, value_name = Msg::ValuePath.ja(), conflicts_with_all = ["print", "pick"], allow_hyphen_values = true, value_hint = ValueHint::FilePath)]
    apply: Option<PathBuf>,
    /// 本文の直し(JSON の並び。- で標準入力)をノートに当てる(既定は差分だけ。--yes で書く。ai.body-edit-command)
    #[arg(long, value_name = Msg::ValuePath.ja(), conflicts_with_all = ["print", "pick", "check", "count", "mcp", "notices", "notify", "runs", "new_note", "workspaces"], allow_hyphen_values = true, value_hint = ValueHint::FilePath)]
    edit_body: Option<PathBuf>,
    /// --apply・--edit-body で、差分を出すだけでなく書く
    #[arg(long, requires = "writes")]
    yes: bool,
    /// --apply・--edit-body を AI の書き込みにする: 設定 ai.write の列は書き、ほかは理由を添えて台帳の案にする(ai.propose-command)
    #[arg(long, value_name = Msg::ValueName.ja(), requires = "writes", conflicts_with = "yes", allow_hyphen_values = true)]
    propose: Option<String>,
    /// --check で、本文が [new_note] body の雛形の見出しに沿っているかも確かめる(cli.check-template)
    #[arg(long, requires = "check")]
    template: bool,
    /// 画面(端末)で選んだ行のパスか列の値を標準出力に出して終わる
    #[arg(long, value_name = Msg::ValuePick.ja(), conflicts_with = "print")]
    pick: Option<String>,
    /// ワークスペース(workspaces.toml)の一覧を出す
    #[arg(long, conflicts_with_all = ["print", "pick", "apply"])]
    workspaces: bool,
    /// 開くパスの表を、このワークスペースに足す(無ければ作る)
    #[arg(long, value_name = Msg::ValueName.ja(), allow_hyphen_values = true, conflicts_with_all = ["print", "pick", "apply", "workspaces"])]
    add_to: Option<String>,
    /// --add-to で足す表の名前(無ければフォルダの名前)
    #[arg(long = "as", value_name = Msg::ValueName.ja(), allow_hyphen_values = true, requires = "add_to")]
    as_name: Option<String>,
    /// 開くパスの表を、このワークスペースから外す
    #[arg(long, value_name = Msg::ValueName.ja(), allow_hyphen_values = true, conflicts_with_all = ["print", "pick", "apply", "workspaces", "add_to"])]
    remove_from: Option<String>,
    /// このワークスペースを消す(表のノートには触らない)
    #[arg(long, value_name = Msg::ValueName.ja(), allow_hyphen_values = true, conflicts_with_all = ["print", "pick", "apply", "workspaces", "add_to", "remove_from"])]
    remove_workspace: Option<String>,
    /// 開くパスのフォルダ(無ければ今のフォルダ)に、ワークスペースの印 .mdgrid/workspace.toml を作る
    #[arg(long, conflicts_with_all = ["print", "pick", "apply", "workspaces", "add_to", "remove_from", "remove_workspace"])]
    init_workspace: bool,
    /// --init-workspace で、このスターター(組み込みか、設定のフォルダの starters/<名前>)から台帳を作る(ST-4)
    #[arg(long, value_name = Msg::ValueName.ja(), requires = "init_workspace")]
    starter: Option<String>,
    /// --starter で、見本のノートも入れる(ST-4)
    #[arg(long, requires = "starter")]
    with_samples: bool,
    /// --starter で、スターターを写さずに印に名前だけを書き、スターターの直しが効き続ける台帳を作る(starter.follow-init)
    #[arg(long, requires = "starter")]
    follow: bool,
    /// --starter で、スターターのオプションを付ける(何度でも。--follow と同じ形で作る)
    #[arg(long, value_name = Msg::ValueName.ja(), requires = "starter")]
    option: Vec<String>,
    /// スターターの一覧(名前と1行の説明)を出す(ST-3)
    #[arg(long, conflicts_with_all = ["print", "pick", "apply", "workspaces", "add_to", "remove_from", "remove_workspace", "init_workspace"])]
    starters: bool,
    /// 画面を出さずに、フォルダ(無ければ今のフォルダ)に新しいノートを作る(設定の [new_note] を使い、作ったパスを出す)
    #[arg(long, value_name = Msg::ValueName.ja(), allow_hyphen_values = true, conflicts_with_all = ["print", "pick", "apply", "check", "workspaces", "add_to", "remove_from", "remove_workspace", "init_workspace", "starters"])]
    new_note: Option<String>,
    /// --new-note で、その列の値を入れる(列=値。何度でも。リストの列は , で区切る)
    #[arg(long, value_name = Msg::ValueSet.ja(), requires = "new_note", allow_hyphen_values = true)]
    set: Vec<String>,
    /// --new-note で、列の値を JSON のオブジェクトで入れる(MCP の `create` が使う内向きの旗。数・真偽・並びを型のまま渡す)
    #[arg(long, value_name = "JSON", requires = "new_note", hide = true)]
    set_json: Option<String>,
    /// 設定の全項目を既定値と説明付きの TOML で出す
    #[arg(long)]
    print_config: bool,
    /// --print-config で、その表で効く設定を出どころのコメント付きで出す
    #[arg(long, requires = "print_config")]
    resolved: bool,
    /// 設定ファイルを今の形に写した TOML を出す(ファイルは書かない)
    #[arg(long, conflicts_with = "print_config")]
    migrate_config: bool,
    /// シェルの補完の定義を出す
    #[arg(long, value_name = Msg::ValueShell.ja())]
    completions: Option<Shell>,
    /// man ページ(roff)を出す
    #[arg(long)]
    man: bool,
    /// AI エージェント向けの手引き(画面を出さずにノートを読む・直す手順)を出す(ai.agent-guide。
    /// 旗の名前は仮決め: tbd~ai.agent-guide-name)
    #[arg(long)]
    agent_guide: bool,
    /// 使い方を出す
    #[arg(short = 'h', long)]
    help: bool,
    /// 版を出す
    #[arg(short = 'V', long)]
    version: bool,
}

/// 引数を clap で読む。読めなければ理由を1行で返す(CLI-4)。
fn parse_cli(args: &[OsString]) -> Result<Cli, String> {
    let cli =
        Cli::try_parse_from(std::iter::once(OsString::from("mdgrid")).chain(args.iter().cloned()))
            .map_err(|e| clap_reason(&e, args))?;
    // condition.count・condition.show-hidden-cli: 2つの旗のどちらかが要る旗は、clap の requires で書けないので手で確かめる。
    if !cli.filter.is_empty() && !cli.print && !cli.count {
        return Err(Msg::CliRequiredBy.fill(&[&"--filter", &"--print | --count"]));
    }
    if cli.show_hidden && !cli.print && !cli.count && cli.pick.is_none() {
        return Err(Msg::CliRequiredBy.fill(&[&"--show-hidden", &"--print | --pick | --count"]));
    }
    // cli.session-errors: `-s` とパスの引数は、どちらを開くか曖昧なので一緒に受けない。
    if cli.session.is_some() && !cli.paths.is_empty() {
        return Err(Msg::SessionWithPaths.text().into());
    }
    // cli.table-bad-args: `--table` は表を1つ開く(パスは印を探す所で1つまで。`-w` ならワークスペースから選ぶのでパスなし)。
    if cli.table.is_some() && cli.workspace.is_some() && !cli.paths.is_empty() {
        return Err(Msg::TableWithWsPaths.text().into());
    }
    if cli.table.is_some() && cli.paths.len() > 1 {
        return Err(Msg::TableOnePath.text().into());
    }
    Ok(cli)
}

/// clap の値の名前(`Cli` の `value_name`。文は文言の表)。
const VALUE_NAMES: [Msg; 7] = [
    Msg::ValuePath,
    Msg::ValueName,
    Msg::ValueFormat,
    Msg::ValuePick,
    Msg::ValueShell,
    Msg::ValueExpr,
    Msg::ValueSort,
];

/// clap が誤りに入れる値の名前(`<パス>`・`[パス]` など、日本語)を、今の言語の名前にする(SR-23)。
fn value_names(s: &str) -> String {
    let mut out = s.to_string();
    if i18n::current() == Lang::Ja {
        return out;
    }
    for m in VALUE_NAMES {
        for (open, close) in [('<', '>'), ('[', ']')] {
            out = out.replace(
                &format!("{open}{}{close}", m.ja()),
                &format!("{open}{}{close}", m.text()),
            );
        }
    }
    out
}

/// clap の誤り(英語の複数行)を、今の言語の理由1行に直す(CLI-4・SR-23)。
/// `args` は渡された引数(`--print` が要る旗のどれが渡されたかを名指すのに使う)。
fn clap_reason(e: &clap::Error, args: &[OsString]) -> String {
    let text = |k| match e.get(k) {
        Some(ContextValue::String(s)) => Some(s.clone()),
        _ => None,
    };
    let arg = text(ContextKind::InvalidArg).unwrap_or_default();
    let sep = Msg::ListSep.text();
    match e.kind() {
        ErrorKind::UnknownArgument => Msg::CliUnknownOption.fill(&[&value_names(&arg)]),
        ErrorKind::InvalidValue => {
            // InvalidArg は `--config <パス>` の形なので、オプションの名前だけにする。
            let opt = arg.split([' ', '=']).next().unwrap_or_default();
            match text(ContextKind::InvalidValue).filter(|v| !v.is_empty()) {
                None => {
                    let what = match opt {
                        "--view" => Msg::CliWhatView,
                        "--config" => Msg::CliWhatConfig,
                        "--completions" => Msg::CliWhatShell,
                        "--format" => Msg::CliWhatFormat,
                        "--pick" => Msg::CliWhatPick,
                        _ => Msg::CliWhatValue,
                    };
                    Msg::CliMissingValue.fill(&[&value_names(opt), &what.text()])
                }
                Some(v) => {
                    let valid = match e.get(ContextKind::ValidValue) {
                        Some(ContextValue::Strings(s)) => s.join(sep),
                        _ => String::new(),
                    };
                    Msg::CliUnknownValue.fill(&[&value_names(opt), &v, &valid])
                }
            }
        }
        ErrorKind::InvalidUtf8 => Msg::CliInvalidUtf8.text().into(),
        // `--pick` と `--print` を一緒に渡したとき。
        ErrorKind::ArgumentConflict => {
            let opt = |s: &str| s.split([' ', '=']).next().unwrap_or_default().to_string();
            let prior = match e.get(ContextKind::PriorArg) {
                Some(ContextValue::String(s)) => opt(s),
                Some(ContextValue::Strings(s)) => {
                    s.iter().map(|x| opt(x)).collect::<Vec<_>>().join(sep)
                }
                _ => String::new(),
            };
            Msg::CliConflict.fill(&[&opt(&arg), &prior])
        }
        // `--format`・`--with-path` だけで `--print` が無いとき。
        ErrorKind::MissingRequiredArgument => {
            let missing = match e.get(ContextKind::InvalidArg) {
                Some(ContextValue::Strings(s)) => s.join(sep),
                _ => String::new(),
            };
            match needs_print(args) {
                Some(by) => Msg::CliRequiredBy.fill(&[&by, &value_names(&missing)]),
                None => Msg::CliRequired.fill(&[&value_names(&missing)]),
            }
        }
        // `--readonly=1` など。clap の英語の文は使わず、どの引数かだけを出す。
        _ if !arg.is_empty() => match text(ContextKind::InvalidValue) {
            Some(v) => Msg::CliTakesNoValue.fill(&[&value_names(&arg), &v]),
            None => Msg::CliBadArgument.fill(&[&value_names(&arg)]),
        },
        _ => {
            let s = e.to_string();
            let line = s.lines().next().unwrap_or_default();
            Msg::CliUnreadable.fill(&[&value_names(line.trim_start_matches("error: "))])
        }
    }
}

/// `--print` が要る旗(`requires = "print"`)のうち、渡された最初のもの。`--` のあとは見ない。
fn needs_print(args: &[OsString]) -> Option<&'static str> {
    for a in args {
        let a = a.to_string_lossy();
        if a == "--" {
            break;
        }
        let name = a.split('=').next().unwrap_or_default();
        if let Some(by) = ["--format", "--with-path", "--filter", "--sort"]
            .into_iter()
            .find(|f| *f == name)
        {
            return Some(by);
        }
    }
    None
}

impl Cli {
    /// 命令を決める。旗が重なったら help・version・print-config・completions・man の順に先のもの。
    fn into_command(self, here: PathBuf) -> Command {
        if self.help {
            Command::Help
        } else if self.version {
            Command::Version
        } else if self.print_config && self.resolved {
            Command::PrintResolved(if self.paths.is_empty() {
                vec![here]
            } else {
                self.paths
            })
        } else if self.print_config {
            Command::PrintConfig
        } else if self.migrate_config {
            Command::MigrateConfig
        } else if let Some(s) = self.completions {
            Command::Completions(s)
        } else if self.man {
            Command::Man
        } else if self.agent_guide {
            Command::AgentGuide
        } else if self.recent {
            Command::Recent
        } else if self.workspaces {
            Command::Workspace(ws_cli::Op::List)
        } else if self.starters {
            Command::Workspace(ws_cli::Op::Starters)
        } else if let Some(name) = self.remove_workspace {
            Command::Workspace(ws_cli::Op::Delete(name))
        } else {
            let paths = if self.paths.is_empty() {
                vec![here]
            } else {
                self.paths
            };
            if let Some(name) = self.add_to {
                Command::Workspace(ws_cli::Op::Add(name, paths, self.as_name))
            } else if let Some(name) = self.remove_from {
                Command::Workspace(ws_cli::Op::Remove(name, paths))
            } else if self.init_workspace {
                Command::Workspace(ws_cli::Op::Init(
                    paths,
                    self.starter.map(|name| ws_cli::FromStarter {
                        name,
                        with_samples: self.with_samples,
                        follow: self.follow,
                        options: self.option,
                    }),
                ))
            } else if let Some(name) = self.new_note {
                Command::NewNote(paths, name, self.set, self.set_json)
            } else if self.check {
                Command::Check(paths, self.template)
            } else if let Some(file) = self.apply {
                Command::Apply(paths, file, self.yes, self.propose)
            } else if let Some(file) = self.edit_body {
                Command::EditBody(paths, file, self.yes, self.propose)
            } else if self.mcp {
                Command::Mcp(paths)
            } else if self.count {
                Command::Count(paths, self.filter)
            } else if self.notices {
                Command::Notices(paths)
            } else if self.notify {
                Command::Notify(paths)
            } else if self.runs {
                Command::Runs(paths)
            } else if self.print {
                Command::Print(
                    paths,
                    self.format.unwrap_or(PrintFormat::Csv),
                    self.with_path,
                    self.filter,
                    self.sort,
                )
            } else if let Some(what) = self.pick {
                Command::Pick(paths, Pick::of(what))
            } else {
                Command::Run(paths)
            }
        }
    }

    /// CLI-2 のオプションを除いた残りの引数(命令の旗とパス)。`-` で始まるパスからは前に `--` を置く。
    fn rest(&self) -> Vec<OsString> {
        let mut out = Vec::new();
        for (on, flag) in [
            (self.help, "--help"),
            (self.version, "--version"),
            (self.print_config, "--print-config"),
            (self.resolved, "--resolved"),
            (self.migrate_config, "--migrate-config"),
            (self.man, "--man"),
            (self.agent_guide, "--agent-guide"),
            (self.print, "--print"),
            (self.check, "--check"),
            (self.template, "--template"),
            (self.count, "--count"),
            (self.mcp, "--mcp"),
            (self.notices, "--notices"),
            (self.notify, "--notify"),
            (self.runs, "--runs"),
            (self.with_path, "--with-path"),
            (self.workspaces, "--workspaces"),
            (self.init_workspace, "--init-workspace"),
            (self.with_samples, "--with-samples"),
            (self.follow, "--follow"),
            (self.starters, "--starters"),
            (self.recent, "--recent"),
        ] {
            if on {
                out.push(OsString::from(flag));
            }
        }
        if let Some(f) = self.format.and_then(|f| f.to_possible_value()) {
            out.push("--format".into());
            out.push(f.get_name().into());
        }
        if let Some(what) = &self.pick {
            out.push("--pick".into());
            out.push(what.into());
        }
        for f in &self.filter {
            out.push(format!("--filter={f}").into());
        }
        if let Some(f) = &self.apply {
            out.push("--apply".into());
            out.push(f.clone().into_os_string());
        }
        if let Some(f) = &self.edit_body {
            out.push("--edit-body".into());
            out.push(f.clone().into_os_string());
        }
        if self.yes {
            out.push("--yes".into());
        }
        if let Some(r) = &self.propose {
            out.push("--propose".into());
            out.push(r.into());
        }
        for (flag, v) in [
            ("--add-to", &self.add_to),
            ("--as", &self.as_name),
            ("--remove-from", &self.remove_from),
            ("--remove-workspace", &self.remove_workspace),
            ("--starter", &self.starter),
        ] {
            if let Some(v) = v {
                out.push(format!("{flag}={v}").into());
            }
        }
        for o in &self.option {
            out.push(format!("--option={o}").into());
        }
        for s in &self.sort {
            out.push(format!("--sort={s}").into());
        }
        if let Some(n) = &self.new_note {
            out.push(format!("--new-note={n}").into());
        }
        for s in &self.set {
            out.push(format!("--set={s}").into());
        }
        if let Some(j) = &self.set_json {
            out.push(format!("--set-json={j}").into());
        }
        if let Some(s) = self.completions.and_then(|s| s.to_possible_value()) {
            out.push("--completions".into());
            out.push(s.get_name().into());
        }
        let mut only_paths = false;
        for p in &self.paths {
            let s = p.as_os_str();
            if !only_paths && s.len() > 1 && s.to_string_lossy().starts_with('-') {
                out.push("--".into());
                only_paths = true;
            }
            out.push(s.to_os_string());
        }
        out
    }
}

/// resume.continue: `--continue` を、今のフォルダの最後の画面の表の引数に読み替え、覚えたビューの名前を返す。
/// 最後の画面が無い・壊れている・表がもう無いときは `--continue` を外すだけ(引数なしの起動。resume.continue-fallback)。
/// 引数が読めない(`--continue` とパスを一緒に渡したなど)ときは何もしない(あとで理由1行。resume.continue-conflict)。
fn continue_args(args: &mut Vec<OsString>) -> Option<String> {
    let cli = parse_cli(args).ok()?;
    if !cli.resume {
        return None;
    }
    args.retain(|a| a != "--continue");
    let dir = config::state_dir()?;
    let here = std::env::current_dir().ok()?;
    let mut last = mdgrid::resume::load_last(&dir, &here)?;
    if !last.paths.iter().all(|p| mdgrid::workspace::openable(p)) {
        return None;
    }
    // 起動で渡した旗は、覚えた旗と重ねない(同じ旗を2回渡すと読めない)。
    if cli.readonly {
        last.readonly = false;
    }
    if cli.no_color {
        last.no_color = false;
    }
    if cli.config.is_some() {
        last.config = None;
    }
    args.extend(last.args(false).into_iter().map(OsString::from));
    last.view
}

/// 引数を読む(CLI-1)。読めなければ理由を1行で返す(CLI-4)。パスが無ければ今のフォルダ(`.`)。
fn parse_args(args: &[OsString]) -> Result<Command, String> {
    parse_args_in(args, PathBuf::from("."))
}

/// `parse_args` の本体。パスが無いときに開くフォルダ `here` を差し替えられる(試験では一時フォルダ)。
fn parse_args_in(args: &[OsString], here: PathBuf) -> Result<Command, String> {
    Ok(parse_cli(args)?.into_command(here))
}

/// CLI-2 のオプション。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Options {
    view: Option<String>,
    readonly: bool,
    no_color: bool,
    config: Option<PathBuf>,
    workspace: Option<String>,
}

/// オプションを引数から取り出す(CLI-2)。残りは命令の旗と、`--` の後ろに並べたパス(`parse_args` が読む)。
/// `--view=<名前>` の形も受け、`--` の後ろはパスのまま。
fn take_options(args: &mut Vec<OsString>) -> Result<Options, String> {
    let cli = parse_cli(args)?;
    *args = cli.rest();
    Ok(Options {
        view: cli.view,
        readonly: cli.readonly,
        no_color: cli.no_color,
        config: cli.config,
        workspace: cli.workspace,
    })
}

/// 補完の定義(CLI-13)。引数の定義(`Cli`)から作る。`--table` の値(台帳ごとの表の名前)は出さない
/// (tbd~cli.table-completion)。
fn completions(shell: Shell) -> Vec<u8> {
    let mut buf = Vec::new();
    clap_complete::generate(shell, &mut Cli::command(), "mdgrid", &mut buf);
    buf
}

/// man ページ(CLI-13)。引数の定義(`Cli`)から作る。
fn man_page() -> io::Result<Vec<u8>> {
    let mut buf = Vec::new();
    clap_mangen::Man::new(Cli::command()).render(&mut buf)?;
    Ok(buf)
}

/// AI エージェント向けの手引き(ai.agent-guide): プラグインのスキル mdgrid の SKILL.md を実行ファイルに埋め、
/// 頭のフロントマター(スキルの名前と説明)を除いた本文を出す。プラグインを入れていない AI にも、入っている版の
/// 旗と同じ手引きが届く。出すのは CLI の手引きのスキルだけ(tbd~ai.agent-guide-scope)。終わりに、プラグインが
/// あることの案内(`PLUGIN_NOTE`)を添える。
fn agent_guide() -> String {
    let body = skill_body(include_str!("../plugins/mdgrid/skills/mdgrid/SKILL.md"));
    format!("{}\n\n{PLUGIN_NOTE}", body.trim_end())
}

/// 手引きの終わりに添える、プラグインの案内(ai.agent-guide)。読むのは AI なので英語だけ(SKILL.md と同じ)。
/// 入れ方は README の「AI エージェントと使う」と同じ。
const PLUGIN_NOTE: &str = "## The mdgrid plugin

This guide also comes as a plugin for Claude Code and Codex, in the repository S6U5/mdgrid. With the plugin, the agent gets this guide as a skill without being told to read it, a second skill (mdgrid-views) for setting up how a folder of notes is shown, and, in Claude Code, an MCP connection to the tables registered in mdgrid. If the user will use mdgrid with an agent again, tell them the plugin exists; do not install it without asking.

In Claude Code:

```text
/plugin marketplace add S6U5/mdgrid
/plugin install mdgrid@mdgrid
```

In Codex, add the repository as a plugin marketplace and install `mdgrid`.
";

/// スキルの文から、頭のフロントマター(`---` の行から次の `---` の行まで)と、続く空の行を除く。
/// フロントマターが無ければ(閉じていなくても)そのまま返す。
fn skill_body(text: &str) -> &str {
    let Some(rest) = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))
    else {
        return text;
    };
    let mut at = 0;
    for line in rest.split_inclusive('\n') {
        at += line.len();
        if line.trim_end() == "---" {
            return rest[at..].trim_start_matches(['\n', '\r']);
        }
    }
    text
}

/// 作ったものを標準出力に出す(CLI-13)。
fn emit(out: io::Result<Vec<u8>>) -> ExitCode {
    let mut stdout = io::stdout();
    match out.and_then(|b| stdout.write_all(&b).and_then(|()| stdout.flush())) {
        Ok(()) => ExitCode::SUCCESS,
        // `| head` などで読み手が先に閉じたときは、黙って終わる。
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => fail(&Msg::CannotWriteOutput.fill(&[&e])),
    }
}

/// 設定を読む(CLI-3)。`--config` のパスは無ければ理由1行、既定の置き場は無ければ既定。
/// 壊れた TOML は理由1行(終了コード 2 は呼ぶ側の fail)。知らない項目は警告にして返す。
fn load_config(
    explicit: Option<&Path>,
    default: Option<PathBuf>,
) -> Result<(Config, Vec<String>), String> {
    let path = match explicit {
        Some(p) => p.to_path_buf(),
        None => match default {
            Some(p) if p.exists() => p,
            _ => return Ok((Config::default(), Vec::new())),
        },
    };
    let text = mdgrid::textfile::read_text(&path)
        .map_err(|e| Msg::ConfigUnreadable.fill(&[&path.display(), &e]))?;
    let name = path.file_name().map_or_else(
        || config::CONFIG_FILE.to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    let (mut c, w) =
        config::parse_named(&text, &name).map_err(|e| format!("{}: {}", path.display(), e))?;
    // notice.note-item: 連絡のノートの `~` はホーム、相対は設定のファイルのフォルダから。
    let home = std::env::var_os("HOME").map(PathBuf::from);
    mdgrid::notice::resolve_notes(&mut c.notices, path.parent(), home.as_deref());
    Ok((c, w))
}

/// 設定ファイルの文(CLI-20 の `--migrate-config`)。`--config` のパスか既定の置き場。無ければ空。
fn config_text(explicit: Option<&Path>, default: Option<PathBuf>) -> Result<String, String> {
    let path = match explicit {
        Some(p) => p.to_path_buf(),
        None => match default {
            Some(p) if p.exists() => p,
            _ => return Ok(String::new()),
        },
    };
    mdgrid::textfile::read_text(&path)
        .map_err(|e| Msg::ConfigUnreadable.fill(&[&path.display(), &e]))
}

/// 画面を出さない命令(`--apply`・`--print-config --resolved`)のための、開く表で効く設定(SR-44): config.toml・
/// ui.toml・ワークスペース・表・(`--view` があれば)ビューの層を重ねる。警告も返す。
fn resolve_table(
    config: &Config,
    paths: &[PathBuf],
    opts: &Options,
) -> (mdgrid::profile::Resolved, Vec<String>) {
    use mdgrid::profile::{Layer, Origin, Place};
    let mut warnings = Vec::new();
    let mut layers = vec![config.layer()];
    let mut templates = config.templates.clone();
    let dir = config_dir();
    if let Some(d) = &dir {
        let (ui, w) = mdgrid::uifile::load(d);
        warnings.extend(w);
        if !ui.profile.is_empty() {
            layers.push(ui.layer());
        }
        templates.extend(ui.templates);
    }
    let target = state_target(paths);
    let first = paths.first().cloned().unwrap_or_else(|| target.clone());
    let apps = dir
        .as_deref()
        .map(|d| mdgrid::workspace::load(d).0)
        .unwrap_or_default();
    if let Ok(Some(scope)) = mdgrid::workspace::resolve(
        &first,
        opts.workspace.as_deref(),
        &apps,
        &config.workspace_detect,
    ) {
        // 印の警告(知らない項目・無いスターターやオプション)は、画面を出さないコマンドでも出す。
        warnings.extend(scope.warnings.iter().cloned());
        layers.extend(scope.layer());
        layers.extend(scope.table_layer(&first));
    }
    if let Some(d) = &dir {
        let (p, w) = mdgrid::views::load_table_profile(d, &target);
        warnings.extend(w);
        if !p.is_empty() {
            let name = mdgrid::workspace::stem_of(&first);
            layers.push(Layer {
                origin: Origin::new(
                    Place::TableApp,
                    format!("{} ({name})", mdgrid::views::FILE_NAME),
                ),
                profile: p,
            });
        }
    }
    if let (Some(view), Some(state)) = (&opts.view, config::state_dir()) {
        let mut s = config::load_state(&state, &target, view).settings;
        if s.is_default() {
            if let Some(d) = &dir {
                let (views, _) = mdgrid::views::load_views(d, &target);
                if let Some(nv) = views.into_iter().find(|v| &v.name == view) {
                    s = nv.settings;
                }
            }
        }
        let p = s.profile();
        if !p.is_empty() {
            layers.push(Layer {
                origin: Origin::new(Place::View, format!("view {view}")),
                profile: p,
            });
        }
    }
    let r = mdgrid::profile::resolve(&layers, &templates, &mut warnings);
    (r, warnings)
}

/// 見た目の状態の対象(SR-12): `.base` ならそのパス、フォルダ1つならそのパス、
/// 複数なら実体のパスを改行でつないだもの(並びも含めて同じ組み合わせだけが同じ状態を引く)。
fn state_target(paths: &[PathBuf]) -> PathBuf {
    if let Some(b) = paths.iter().find(|p| is_base(p)) {
        return b.clone();
    }
    if paths.len() == 1 {
        return paths[0].clone();
    }
    let parts: Vec<String> = paths
        .iter()
        .map(|p| {
            std::fs::canonicalize(p)
                .unwrap_or_else(|_| p.clone())
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    PathBuf::from(parts.join("\n"))
}

/// CLI-15: 起動の引数のうち、在る `.md` のファイル(拡張子の大文字小文字を問わない)を、そのファイルの
/// あるフォルダ(親が空なら `.`)に置き換える。置き換えたノートの最初の1つを返す(画面で選ぶ)。
/// 無い `.md` はそのまま残し、`check_paths` が理由1行にする(CLI-4)。`--pick path` の形(OUT-3)は
/// 置き換えたフォルダを起動の引数とみなす。
fn md_to_folder(paths: Vec<PathBuf>) -> (Vec<PathBuf>, Option<PathBuf>) {
    let mut first = None;
    let out = paths
        .into_iter()
        .map(|p| {
            let is_md = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("md"));
            if !is_md || !p.is_file() {
                return p;
            }
            let dir = match p.parent() {
                Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
                _ => PathBuf::from("."),
            };
            first.get_or_insert(p);
            dir
        })
        .collect();
    (out, first)
}

fn is_base(p: &Path) -> bool {
    p.extension().is_some_and(|e| e == "base")
}

/// SC-15: CSV・TSV のファイル(拡張子の大文字小文字を問わない)。
fn is_csv(p: &Path) -> bool {
    Csv::handles(p)
}

/// 開けるパスか確かめる(CLI-4)。フォルダの並びか、`.base` 1つ(フォルダと並べない)。
fn check_paths(paths: &[PathBuf]) -> Result<(), String> {
    for p in paths {
        // WS-9: 印の表に中身を書いた `.base`(ファイルは無い)。
        if is_base(p) && mdgrid::workspace::inline_base(p).is_some() {
            if paths.len() > 1 {
                return Err(Msg::BaseAlone.fill(&[&p.display()]));
            }
            continue;
        }
        let meta =
            std::fs::metadata(p).map_err(|e| Msg::PathUnopenable.fill(&[&p.display(), &e]))?;
        if meta.is_dir() {
            continue;
        }
        if is_base(p) {
            if paths.len() > 1 {
                return Err(Msg::BaseAlone.fill(&[&p.display()]));
            }
            continue;
        }
        if is_csv(p) {
            if paths.len() > 1 {
                return Err(Msg::CsvAlone.fill(&[&p.display()]));
            }
            continue;
        }
        return Err(Msg::NotAFolder.fill(&[&p.display()]));
    }
    Ok(())
}

/// 開く対象: 読み込み口と、`.base` なら (定義, ヘッダーの名前, `--view` で選んだビューの添字)。
struct Target {
    src: Box<dyn Source>,
    base: Option<(Base, String, Option<usize>)>,
    /// BV-2: `.base` の上に `.obsidian/` が無いとき、推した根(`.base` のフォルダ)。
    guessed_root: Option<PathBuf>,
}

/// 対象を開く(CLI-1・CLI-2・CLI-4)。`.base` が読めない・`--view` のビューが無いときは理由1行。
fn open_target(paths: &[PathBuf], view: Option<&str>) -> Result<Target, String> {
    let base_path = paths.iter().find(|p| is_base(p));
    let Some(bp) = base_path else {
        if let Some(v) = view {
            return Err(Msg::ViewNeedsBase.fill(&[&v]));
        }
        // SC-15: CSV・TSV は1つのファイルを表にする。
        let src: Box<dyn Source> = match paths {
            [p] if is_csv(p) => Box::new(Csv::open(p).map_err(|e| Msg::CannotOpen.fill(&[&e]))?),
            _ => Box::new(Markdown::open(paths).map_err(|e| Msg::CannotOpen.fill(&[&e]))?),
        };
        return Ok(Target {
            src,
            base: None,
            guessed_root: None,
        });
    };
    // WS-9: 印の表に書いた中身なら、印のファイルを `this` にし、印の根で開く。
    let inline = mdgrid::workspace::inline_base(bp);
    let text = match &inline {
        Some((t, _)) => t.clone(),
        None => mdgrid::textfile::read_text(bp)
            .map_err(|e| Msg::BaseUnreadable.fill(&[&bp.display(), &e]))?,
    };
    let base =
        base::parse(&text).map_err(|e| format!("{}: {}", bp.display(), e.replace('\n', " ")))?;
    let idx = match view {
        None => None,
        Some(v) => Some(base.views.iter().position(|x| x.name == v).ok_or_else(|| {
            let names: Vec<&str> = base.views.iter().map(|x| x.name.as_str()).collect();
            let have = Msg::ViewsAre.fill(&[&names.join(", ")]);
            Msg::NoSuchView.fill(&[&v, &have])
        })?),
    };
    let src = match &inline {
        Some(_) => Markdown::open_vault_dir(
            bp.parent()
                .filter(|d| !d.as_os_str().is_empty())
                .unwrap_or(Path::new(".")),
        ),
        None => Markdown::open_vault(bp),
    }
    .map_err(|e| Msg::CannotOpen.fill(&[&e]))?;
    // BV-2: 印に中身を書いた表(WS-9)の根は印のフォルダで、推した根ではない(starter.builtin-empty-quiet)。
    let guessed_root = match src.roots() {
        _ if inline.is_some() => None,
        [r] if !r.ancestors().any(|a| a.join(".obsidian").is_dir()) => Some(r.clone()),
        _ => None,
    };
    // BV-22: `.base` を直接開いたときの this はその `.base` のファイル。
    let mut base = base;
    base.set_this(src.this_file(inline.as_ref().map_or(bp.as_path(), |(_, m)| m.as_path())));
    // WS-9: 印の表に中身を書いた表は、ファイルが無いので `.base` を付けずに表の名前だけを見せる。
    let shown = match &inline {
        Some(_) => bp.file_stem(),
        None => bp.file_name(),
    };
    let name = shown.map_or_else(
        || bp.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    Ok(Target {
        src: Box::new(src),
        base: Some((base, name, idx)),
        guessed_root,
    })
}

/// 画面を出せるか(SR-10): 標準の入出力が端末でなければ理由を返す。
fn check_tty(stdin: bool, stdout: bool) -> Result<(), String> {
    if stdin && stdout {
        Ok(())
    } else {
        Err(Msg::NotATerminal.text().into())
    }
}

fn fail(msg: &str) -> ExitCode {
    eprintln!("mdgrid: {msg}");
    ExitCode::from(2)
}

/// 文言の言語(SR-23)を決める: 設定の `language`(`--config` のファイル、無ければ既定の置き場)が
/// en・ja ならそれ、auto(と、設定が無い・読めない)なら環境変数。誤りと警告は `load_config` が出す。
fn language(explicit: Option<&Path>, default: Option<PathBuf>) -> Lang {
    let path = explicit.map(Path::to_path_buf).or(default);
    let setting = path
        .and_then(|p| mdgrid::textfile::read_text(p).ok())
        .map_or(Language::Auto, |t| config::peek_language(&t));
    i18n::resolve(setting, |k| std::env::var(k).ok())
}

/// condition.marker: 開く表(`paths` の最初)の印の名前の条件を全体の設定の条件に重ね、今の条件に置く。
fn install_table_conditions(paths: &[PathBuf], config: &Config) {
    condition::install(table_conds(paths, &config.conditions));
}

/// condition.define: 設定の名前の条件(警告は捨てる。設定を読むところで同じ警告が出る)。
fn conditions(explicit: Option<&Path>, default: Option<PathBuf>) -> condition::Conditions {
    explicit
        .map(Path::to_path_buf)
        .or(default)
        .and_then(|p| mdgrid::textfile::read_text(p).ok())
        .map(|t| condition::peek(&t))
        .unwrap_or_default()
}

fn main() -> ExitCode {
    // BV-6・CE-21: 今日と今は地域の時刻。時差は糸がまだ1本のうちに決める(time はそうでないと断る)。
    print::set_local_offset(
        time::UtcOffset::current_local_offset().map_or(0, |o| i64::from(o.whole_seconds())),
    );
    // SR-23: 引数の誤りは設定を読む前に出るので、まず環境から決める。
    i18n::set_default(i18n::resolve(Language::Auto, |k| std::env::var(k).ok()));
    let mut args: Vec<OsString> = std::env::args_os().skip(1).collect();
    // resume.continue: 今のフォルダの最後の画面の表に読み替える(ビューは開いてから選ぶ)。無ければ引数なしの起動。
    let continue_view = continue_args(&mut args);
    // CLI-1: `--raw` は印の `open` を使わない(命令の旗でもオプションでもないので、先に読んでおく)。
    // `-w` だけ(パスなし)かは、命令の旗(`--print` など)を除いた位置の引数で見る。
    let (raw, no_paths) = parse_cli(&args).map_or((false, true), |c| (c.raw, c.paths.is_empty()));
    // condition.show-hidden-cli: `--show-hidden`(`--print`・`--pick`・`--count` と一緒のときだけ受ける)。
    let show_hidden = parse_cli(&args).is_ok_and(|c| c.show_hidden);
    // cli.session-save・cli.session-screen-list: `-s <名前>` と `--sessions`(オプションと同じく、先に読んでおく)。
    let (session_name, list_sessions) =
        parse_cli(&args).map_or((None, false), |c| (c.session, c.sessions));
    // stack.page-cli: `--page <名前>`(オプションでも命令の旗でもないので、先に読んでおく)。
    let page = parse_cli(&args).ok().and_then(|c| c.page);
    // cli.table-open: `--table <名前>`(オプションの構造体の外に持つ。命令の旗でもないので、先に読んでおく)。
    let table = parse_cli(&args).ok().and_then(|c| c.table);
    let opts = match take_options(&mut args) {
        Ok(o) => o,
        Err(e) => return fail(&e),
    };
    // SR-23: 設定の language で決め直す(--help と起動できない理由もこの言語)。
    i18n::set_default(language(opts.config.as_deref(), config::config_path()));
    // condition.define: 名前の条件を、表(`.base` の式)を読む前に置く(`cond("名前")` がどこでも効くように)。
    condition::install(std::sync::Arc::new(conditions(
        opts.config.as_deref(),
        config::config_path(),
    )));
    // `--help`・`--version` は、ほかの命令と同じくセッションより先にする(残りの引数に旗のまま残っている)。
    let asks_usage = args.iter().any(|a| a == "--help" || a == "--version");
    // cli.session-screen-list: 保存したセッションの一覧(画面を出さない)。
    if list_sessions && !asks_usage {
        return sessions_cli();
    }
    // cli.session-save・cli.session-errors: セッションを名前で引き、開くパスを引数の代わりにする(読むだけも足す)。
    let session = match session_name
        .as_deref()
        .filter(|_| !asks_usage)
        .map(find_session)
    {
        None => None,
        Some(Ok(s)) => Some(s),
        Some(Err(e)) => return fail(&e),
    };
    let opts = match &session {
        Some((s, _)) => Options {
            readonly: opts.readonly || s.readonly,
            ..opts
        },
        None => opts,
    };
    if let Some((s, _)) = &session {
        let paths = s.open_paths();
        if paths.iter().any(|p| p.to_string_lossy().starts_with('-')) {
            args.push("--".into());
        }
        args.extend(paths.into_iter().map(PathBuf::into_os_string));
    }
    let no_args = args.is_empty();
    // CLI-1: `-w` だけで(パスなしで)開くワークスペースの最初の表には、印の `open` を使わない。
    // セッションは開いた表そのものを持つので、フォルダの印の `open` に置き換えない。
    let use_marker = !(raw || opts.workspace.is_some() && no_paths) && session.is_none();
    let (paths, pick) = match parse_args(&args) {
        Ok(Command::Help) => {
            println!("{}", usage());
            return ExitCode::SUCCESS;
        }
        Ok(Command::Version) => {
            println!("mdgrid {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Ok(Command::PrintConfig) => return emit(Ok(config::default_toml().into_bytes())),
        // CLI-21: その表で効く設定(画面は出さない)。
        Ok(Command::PrintResolved(paths)) => {
            // CLI-1: 印の根なら、印の `open` の表で効く設定。cli.table-commands: `--table` ならその表。
            let (paths, view, _, marker_warns) = match &table {
                Some(name) => match named_table(&paths, name, opts.workspace.as_deref()) {
                    Ok(t) => (vec![t.path], t.view, true, Vec::new()),
                    Err(e) => return fail(&e),
                },
                None if use_marker => marker_paths(paths, &opts),
                None => (paths, None, false, Vec::new()),
            };
            let opts = Options {
                view: opts.view.clone().or(view),
                ..opts.clone()
            };
            let (config, mut warnings) =
                match load_config(opts.config.as_deref(), config::config_path()) {
                    Ok(c) => c,
                    Err(e) => return fail(&e),
                };
            let (r, w) = resolve_table(&config, &paths, &opts);
            warnings.extend(marker_warns);
            warnings.extend(w);
            // cli.resolved-config-ledger: 印から重ねた名前の条件・通知の欄・知らせも、出どころを添えて出す。
            let home = std::env::var_os("HOME").map(PathBuf::from);
            let target = paths.first().cloned().unwrap_or_else(|| PathBuf::from("."));
            let (ledger, w) = config::for_table(&config, &target, home.as_deref());
            warnings.extend(w);
            for w in &warnings {
                eprintln!("mdgrid: {w}");
            }
            let mut out = config::app_toml(&config);
            out.push_str(&mdgrid::profile::resolved_toml(&r));
            out.push_str(&config::ledger_toml(&ledger));
            return emit(Ok(out.into_bytes()));
        }
        // CLI-20: 今の形に写した設定(ファイルは書かない)。
        Ok(Command::MigrateConfig) => {
            return match config_text(opts.config.as_deref(), config::config_path())
                .and_then(|t| config::migrate(&t))
            {
                Ok(out) => emit(Ok(out.into_bytes())),
                Err(e) => fail(&e),
            }
        }
        // CLI-13・SR-10: 画面を出さないので、標準出力がパイプでも出す。
        Ok(Command::Completions(shell)) => return emit(Ok(completions(shell))),
        Ok(Command::Man) => return emit(man_page()),
        Ok(Command::AgentGuide) => return emit(Ok(agent_guide().into_bytes())),
        // cli.recent-cli・SR-10: 画面を出さないので、標準出力がパイプでも出す。
        Ok(Command::Recent) => return emit(Ok(recent_lines().into_bytes())),
        // WS-3・SR-10: 画面を出さないので、標準出力がパイプでも出す。
        Ok(Command::Workspace(op)) => {
            return match ws_cli::run(op, config_dir().as_deref()) {
                Ok(out) => emit(Ok(out.into_bytes())),
                Err(e) => fail(&e),
            }
        }
        // CLI-5・SR-10: 画面を出さないので、端末かどうかを確かめる前に分ける。
        Ok(Command::Print(p, f, w, filter, sort)) => {
            // CLI-15: 渡した `.md` のノートの行だけを出す(フォルダの表と同じ列)。
            let only = md_files(&p);
            // WS-3: `-w` は `--print` でも名前を確かめ、パスが無ければその最初の表を出す。
            // cli.table-commands: `--table` ならその表(`--view` が無ければその表の view)。
            let (p, opts) = match headless_paths(p, &opts, table.as_deref(), use_marker, no_args) {
                Ok(x) => x,
                Err(e) => return fail(&e),
            };
            let out = ViewOut::Print(f.lib(), w);
            return print_view(
                &md_to_folder(p).0,
                &opts,
                show_hidden,
                out,
                &filter,
                &sort,
                &only,
            );
        }
        Ok(Command::Mcp(p)) => {
            // ai.mcp-places: パスも `-w`・`--table`・セッションも渡さない起動だけが、登録した表を名前で選ぶ口になる。
            let by_place =
                no_paths && opts.workspace.is_none() && table.is_none() && session.is_none();
            return mcp::serve(&p, table.as_deref(), opts.view.as_deref(), by_place);
        }
        Ok(Command::Count(p, filter)) => {
            let only = md_files(&p);
            let (p, opts) = match headless_paths(p, &opts, table.as_deref(), use_marker, no_args) {
                Ok(x) => x,
                Err(e) => return fail(&e),
            };
            return print_view(
                &md_to_folder(p).0,
                &opts,
                show_hidden,
                ViewOut::Count,
                &filter,
                &[],
                &only,
            );
        }
        Ok(Command::Notices(p)) => {
            let (p, opts) = match headless_paths(p, &opts, table.as_deref(), use_marker, no_args) {
                Ok(x) => x,
                Err(e) => return fail(&e),
            };
            return notices_cli(&md_to_folder(p).0, &opts);
        }
        Ok(Command::Notify(p)) => {
            let (p, opts) = match headless_paths(p, &opts, table.as_deref(), use_marker, no_args) {
                Ok(x) => x,
                Err(e) => return fail(&e),
            };
            return notify_cli(&md_to_folder(p).0, &opts);
        }
        Ok(Command::Runs(p)) => {
            let (p, opts) = match headless_paths(p, &opts, table.as_deref(), use_marker, no_args) {
                Ok(x) => x,
                Err(e) => return fail(&e),
            };
            return runs_cli(&md_to_folder(p).0, &opts);
        }
        Ok(Command::Check(p, template)) => {
            // CLI-15: 渡した `.md` のノートだけを確かめる(`--print` と同じ。pre-commit で変えたノートだけを渡せる)。
            let only = md_files(&p);
            // cli.check-problems: `--view` を渡さなければ、表の全部の行(印の表の view も当てない)。
            let out = if opts.view.is_some() {
                ViewOut::Check(template)
            } else {
                ViewOut::CheckAll(template)
            };
            let (p, opts) = match headless_paths(p, &opts, table.as_deref(), use_marker, no_args) {
                Ok(x) => x,
                Err(e) => return fail(&e),
            };
            let paths = md_to_folder(p).0;
            return print_view(&paths, &opts, false, out, &[], &[], &only);
        }
        Ok(Command::NewNote(p, name, sets, json)) => {
            return new_note_cli(
                &p,
                &opts,
                use_marker,
                &name,
                &sets,
                json.as_deref(),
                table.as_deref(),
            )
        }
        Ok(Command::Apply(p, file, yes, propose)) => {
            // cli.table-commands: `--table` ならその表(`--view` が無ければその表の view)に当てる。
            // cli.launch-marker-headless: 無ければ `--print` と同じに印の `open` の表に当てる(書き出した見出しの
            // 表示名を、同じ表の列として読めるように)。
            let (p, opts) = match headless_paths(p, &opts, table.as_deref(), use_marker, no_args) {
                Ok(x) => x,
                Err(e) => return fail(&e),
            };
            return apply_file(&md_to_folder(p).0, &opts, &file, yes, propose.as_deref());
        }
        Ok(Command::EditBody(p, file, yes, propose)) => {
            // ai.body-edit-command: `--apply` と同じに、`--table` か印の `open` の表のノートを直す。
            let (p, opts) = match headless_paths(p, &opts, table.as_deref(), use_marker, no_args) {
                Ok(x) => x,
                Err(e) => return fail(&e),
            };
            return body_cli::edit_body_file(
                &md_to_folder(p).0,
                &opts,
                &file,
                yes,
                propose.as_deref(),
            );
        }
        Ok(Command::Pick(p, what)) => match &opts.workspace {
            // WS-3: 無い名前は画面を出さずに理由(パスはそのまま)。
            Some(name) => match workspace_paths(name, p, false) {
                Ok(p) => (p, Some(what)),
                Err(e) => return fail(&e),
            },
            None => (p, Some(what)),
        },
        Ok(Command::Run(p)) => match &opts.workspace {
            // WS-3: 無い名前は画面を出さずに理由。パスが無ければその最初の表。
            Some(name) => match workspace_paths(name, p, no_args) {
                Ok(p) => (p, None),
                Err(e) => return fail(&e),
            },
            None => (p, None),
        },
        Err(e) => return fail(&e),
    };
    // cli.table-open: `--table` は名前の表で開く(`.md` を渡していれば、その表でその行を選ぶ)。
    let named_select = table.as_ref().and_then(|_| md_to_folder(paths.clone()).1);
    // CLI-1・WS-7: 印の根のフォルダなら、印の `open` の表で開く(登録した表の一覧は重ねない)。
    let (paths, marker_view, marker, marker_warns) = match &table {
        Some(name) => match named_table(&paths, name, opts.workspace.as_deref()) {
            Ok(t) => (
                vec![t.path],
                t.view.filter(|_| opts.view.is_none()),
                true,
                Vec::new(),
            ),
            Err(e) => return fail(&e),
        },
        None if use_marker => marker_paths(paths, &opts),
        None => (paths, None, false, Vec::new()),
    };
    // CLI-15: `.md` のファイルはそのフォルダに置き換え、読み終えたらその行を選ぶ。
    let (paths, select) = md_to_folder(paths);
    let select = select.or(named_select);
    if let Err(e) = check_paths(&paths) {
        return fail(&e);
    }
    // OUT-3: `--pick` は読むだけ(WB-15)で開く。
    let (mut app, editor) = match open_app(
        &paths,
        opts.view.as_deref(),
        &opts,
        pick.is_some(),
        marker_warns,
    ) {
        Ok(a) => a,
        Err(e) => return fail(&e),
    };
    if let Some(name) = &page {
        // stack.page-cli: 開いた表の範囲のページを、表を縦に並べた形で開く(無い名前は画面を出さずに理由)。
        app = match open_page(&app, name, &opts) {
            Ok(a) => a,
            Err(e) => return fail(&e),
        };
    } else {
        app.select_after_load = select;
        // condition.show-hidden-cli: `--pick --show-hidden` は、いつも隠す名前の条件を当てない。
        if show_hidden {
            app.show_hidden_conditions();
        }
        // WS-7: 印の表の `view` は、登録した表と同じく開いてから選ぶ(`.base` のビューでも mdgrid のビューでもよい)。
        if let Some(v) = &marker_view {
            app.select_view_named(v);
        }
        // resume.continue-fallback: 覚えたビューは開いてから選ぶ(もう無ければ先頭のビューと理由)。
        if let Some(v) = &continue_view {
            app.select_view_named(v);
        }
    }
    // cli.session-save: セッションのビューを開いてから選び(もう無ければ先頭のビューと理由)、表示を当てる。
    if let Some((s, warns)) = session {
        if let Some(v) = &s.view {
            app.select_view_named(v);
        }
        app.apply_session(&s, warns);
    }
    // SR-10: `--pick` は画面を端末(`/dev/tty`)に出すので、標準出力は見ない。
    let tty = match pick {
        Some(_) => check_dev_tty(),
        None => check_tty(io::stdin().is_terminal(), io::stdout().is_terminal()),
    };
    if let Err(e) = tty {
        return fail(&e);
    }
    let Some(what) = pick else {
        // CLI-1・CLI-19: 引数なしで起動し、登録した表があれば一覧を重ねて始める。
        if no_args
            && !marker
            && opts.workspace.is_none()
            && page.is_none()
            && !app.registered.is_empty()
        {
            app.start_open_places(true);
        }
        // workspace.switch-origin: 起動したときに開いた所(切り替えの一覧の「最初に開いた所」)。
        app.mark_origin(opts.workspace.clone());
        let resumer = reopen::Resumer::new(
            Reopen::new(
                &paths,
                opts.workspace.clone(),
                opts.readonly,
                opts.no_color,
                opts.config.as_deref(),
            ),
            app.herdr,
            config::state_dir(),
            std::env::current_dir().ok(),
        );
        return run_switching(app, editor, &opts, resumer);
    };
    // OUT-3: 列の名前は、ノートを読み終えてから表の列で確かめる(無ければ画面を出さずに理由1行)。
    let column = match what {
        Pick::Path => None,
        Pick::Column(name) => {
            while !app.loaded() {
                app.load_step(LOAD_BUDGET);
            }
            match app.find_column(&name) {
                Some(c) => Some(c),
                None => {
                    return fail(&Msg::PickNoColumn.fill(&[&name, &app.column_names().join(", ")]))
                }
            }
        }
    };
    app.start_choosing();
    app.copy_to_tty();
    if let Err(e) = run(&mut app, &editor, Screen::Tty, &mut |_| {}) {
        return fail(&Msg::TerminalError.fill(&[&e]));
    }
    // 画面を戻したあとで、結果を標準出力へ。取りやめは何も出さず終了コード 1。
    let Some(rows) = app.chosen() else {
        return ExitCode::from(1);
    };
    let mut out = String::new();
    for row in rows {
        let line = match &column {
            Some(c) => app.pick_text(row, c),
            None => row_path(&paths, app.src.as_ref(), row),
        };
        out.push_str(&line);
        out.push('\n');
    }
    emit(Ok(out.into_bytes()))
}

/// cli.session-screen-list: 保存したセッションの名前と開くフォルダを1行ずつ出す(無ければ何も出さない)。
/// sessions.toml の警告は標準エラーへ、壊れていれば理由1行と終了コード 2。
fn sessions_cli() -> ExitCode {
    let Some(dir) = config_dir() else {
        return ExitCode::SUCCESS;
    };
    match mdgrid::session::load(&dir) {
        Ok((list, warns)) => {
            for w in &warns {
                eprintln!("mdgrid: {w}");
            }
            emit(Ok(mdgrid::session::list_text(&list).into_bytes()))
        }
        Err(e) => fail(&e),
    }
}

/// cli.session-save・cli.session-errors: 名前のセッションと sessions.toml の警告。無い名前・壊れたファイル・
/// 開くフォルダが無いときは理由1行。
fn find_session(name: &str) -> Result<(mdgrid::session::Session, Vec<String>), String> {
    let (list, warns) = match config_dir() {
        Some(d) => mdgrid::session::load(&d)?,
        None => (Vec::new(), Vec::new()),
    };
    let Some(s) = list.iter().find(|s| s.name == name).cloned() else {
        let names: Vec<&str> = list.iter().map(|s| s.name.as_str()).collect();
        return Err(if names.is_empty() {
            Msg::SessionNoneSaved.fill(&[&name])
        } else {
            Msg::SessionUnknown.fill(&[&name, &names.join(Msg::ListSep.text())])
        });
    };
    let paths = s.open_paths();
    if paths.is_empty() {
        return Err(Msg::SessionNoPaths.fill(&[&name]));
    }
    if let Some(p) = paths.iter().find(|p| !mdgrid::workspace::openable(p)) {
        return Err(Msg::SessionMissingPath.fill(&[&name, &mdgrid::session::home_short(p)]));
    }
    Ok((s, warns))
}

/// 印の表(CLI-1・WS-7): 開くフォルダが1つで印の根なら、印の `open` の表に置き換える(`--raw` のときは呼ばない)。
/// 置き換えた表のビュー(`--view` が無いときだけ)と、置き換えたかと、印の警告も返す。
fn marker_paths(
    paths: Vec<PathBuf>,
    opts: &Options,
) -> (Vec<PathBuf>, Option<String>, bool, Vec<String>) {
    if paths.len() != 1 || !paths[0].is_dir() {
        return (paths, None, false, Vec::new());
    }
    match mdgrid::workspace::marker_open(&paths[0]) {
        (Some(t), w) => (
            vec![t.path],
            t.view.filter(|_| opts.view.is_none()),
            true,
            w,
        ),
        (None, w) => match table_of_folder(&paths[0]) {
            // cli.launch-table-folder: 上の印の表のノートを置くフォルダなら、素のフォルダでなくその表(`.base` の表だけ。
            // フォルダの表はそのフォルダを開けばその表なので置き換えない)。
            Some((t, _, _)) if is_base(&t.path) => (
                vec![t.path],
                t.view.filter(|_| opts.view.is_none()),
                true,
                w,
            ),
            _ => (paths, None, false, w),
        },
    }
}

/// cli.table-open・cli.table-workspace: `--table <名前>` の表の開くパスと `view`。`-w` があればそのワークスペース
/// (workspaces.toml)の表から、無ければ開くパス(無ければ今のフォルダ。ファイルならそのフォルダ)から上へたどって
/// 最初に見つかった印の表から、名前で選ぶ。印の表のパスは、開くパスの書き方のまま(相対なら相対)の印の根につなぐ
/// (印の `open` と同じ形)。無い名前・無い印は、ある表の名前を並べた理由(cli.table-unknown)。
fn named_table(
    paths: &[PathBuf],
    name: &str,
    workspace: Option<&str>,
) -> Result<mdgrid::workspace::WsTable, String> {
    let pick = |tables: &[mdgrid::workspace::WsTable]| {
        let names: Vec<&str> = tables.iter().map(|t| t.name.as_str()).collect();
        (
            tables.iter().find(|t| t.name == name).cloned(),
            names.join(", "),
        )
    };
    if let Some(ws) = workspace {
        let list = config_dir()
            .map(|d| mdgrid::workspace::load(&d).0)
            .unwrap_or_default();
        let w = list
            .iter()
            .find(|w| w.name == ws)
            .ok_or_else(|| Msg::WsUnknown.fill(&[&ws]))?;
        let (found, names) = pick(&w.tables);
        return found.ok_or_else(|| Msg::TableUnknownWs.fill(&[&name, &ws, &names]));
    }
    let (_, root) = table_marker_root(paths)?;
    let (ws, _) = mdgrid::workspace::read_marker(&root);
    let (found, names) = pick(&ws.tables);
    found.ok_or_else(|| Msg::TableUnknown.fill(&[&name, &names]))
}

/// cli.table-open: 開くパス(無ければ今のフォルダ。ファイルならそのフォルダ)と、そこから上へたどって最初に見つかった
/// 印の根(開くパスの書き方のまま)。開くパスが無い・印が無いなら理由。
fn table_marker_root(paths: &[PathBuf]) -> Result<(PathBuf, PathBuf), String> {
    let start = paths.first().cloned().unwrap_or_else(|| PathBuf::from("."));
    let meta =
        std::fs::metadata(&start).map_err(|e| Msg::PathUnopenable.fill(&[&start.display(), &e]))?;
    let dir = if meta.is_dir() {
        start
    } else {
        match start.parent() {
            Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
            _ => PathBuf::from("."),
        }
    };
    let root = marker_root_of(&dir).ok_or_else(|| Msg::TableNoMarker.fill(&[&dir.display()]))?;
    Ok((dir, root))
}

/// フォルダ `dir` から上へたどって最初に見つかった印の根を、`dir` の書き方のまま(相対なら相対。`dir` から段を数えて
/// 上がる)で返す。リンクなどで実体が食い違うときは実体のパス。印が無ければ None。
fn marker_root_of(dir: &Path) -> Option<PathBuf> {
    let real = dir.canonicalize().ok()?;
    let root = mdgrid::workspace::find_marker(&real)?;
    let up = real
        .components()
        .count()
        .saturating_sub(root.components().count());
    let lexical = up_from(dir, up);
    Some(match lexical.canonicalize() {
        Ok(r) if r == root => lexical,
        _ => root,
    })
}

/// `start` から `up` 段だけ上のフォルダを、`start` の書き方のまま返す(`.` から上がれば `..`)。
fn up_from(start: &Path, up: usize) -> PathBuf {
    use std::path::Component;
    let mut parts: Vec<Component<'_>> = start
        .components()
        .filter(|c| *c != Component::CurDir)
        .collect();
    for _ in 0..up {
        match parts.last() {
            Some(Component::Normal(_)) => {
                parts.pop();
            }
            // 根より上へは上がれない。
            Some(Component::RootDir | Component::Prefix(_)) => {}
            _ => parts.push(Component::ParentDir),
        }
    }
    if parts.is_empty() {
        PathBuf::from(".")
    } else {
        parts.iter().collect()
    }
}

/// 画面を出さない起動(CLI-1): 印の表に置き換え、印の表のビューを `--view` の代わりにし、警告は標準エラーへ。
fn marker_for_print(
    paths: Vec<PathBuf>,
    opts: &Options,
    use_marker: bool,
) -> (Vec<PathBuf>, Options) {
    if !use_marker {
        return (paths, opts.clone());
    }
    let (paths, view, _, warns) = marker_paths(paths, opts);
    for w in &warns {
        eprintln!("mdgrid: {w}");
    }
    let opts = Options {
        view: opts.view.clone().or(view),
        ..opts.clone()
    };
    (paths, opts)
}

/// 画面を出さない命令の開くパスとオプション(cli.table-commands): `--table` ならその名前の表(`-w` があればその
/// ワークスペースの表)、無ければ `-w`(WS-3)と印の `open`・表のフォルダ(CLI-1・cli.launch-table-folder)。
/// `--view` が無ければ選んだ表の `view`。
fn headless_paths(
    p: Vec<PathBuf>,
    opts: &Options,
    table: Option<&str>,
    use_marker: bool,
    no_args: bool,
) -> Result<(Vec<PathBuf>, Options), String> {
    if let Some(name) = table {
        let t = named_table(&p, name, opts.workspace.as_deref())?;
        let opts = Options {
            view: opts.view.clone().or(t.view),
            ..opts.clone()
        };
        return Ok((vec![t.path], opts));
    }
    let p = match &opts.workspace {
        Some(name) => workspace_paths(name, p, no_args)?,
        None => p,
    };
    Ok(marker_for_print(p, opts, use_marker))
}

/// `-w <名前>`(WS-3): 名前を workspaces.toml で確かめ、パスが無ければその最初の表を開く。
fn workspace_paths(
    name: &str,
    paths: Vec<PathBuf>,
    no_paths: bool,
) -> Result<Vec<PathBuf>, String> {
    let list = config_dir()
        .map(|d| mdgrid::workspace::load(&d).0)
        .unwrap_or_default();
    let w = list
        .iter()
        .find(|w| w.name == name)
        .ok_or_else(|| Msg::WsUnknown.fill(&[&name]))?;
    if !no_paths {
        return Ok(paths);
    }
    let first = w
        .tables
        .first()
        .ok_or_else(|| Msg::WsEmpty.fill(&[&name]))?;
    Ok(vec![first.path.clone()])
}

/// 表を開いて画面の App を作る(CLI-1・CLI-2・CLI-3): 対象・設定・起動の設定。エディタの名前も返す。
fn open_app(
    paths: &[PathBuf],
    view: Option<&str>,
    opts: &Options,
    pick: bool,
    marker_warns: Vec<String>,
) -> Result<(App, String), String> {
    let (config, mut warnings) = load_config(opts.config.as_deref(), config::config_path())?;
    // condition.marker: 開く表の印の条件を、表(`.base` の式)を読む前に置く(印の警告は App::start が出す)。
    install_table_conditions(paths, &config);
    // cli.view-own-views: `--view` は `.base` のビューを先に引き、無ければ開いてから mdgrid のビューを探す。
    let mut target = open_target(paths, None)?;
    if let (Some(v), Some((b, _, idx))) = (view, &mut target.base) {
        *idx = b.views.iter().position(|x| x.name == v);
    }
    let own_view = view.filter(|_| !matches!(&target.base, Some((_, _, Some(_)))));
    // WS-7: 印の `open` の警告も起動の警告に並べる。
    warnings.extend(marker_warns);
    // SR-43・CLI-3: 画面で選んだ全体の設定(ui.toml。無ければ前の版の look.toml)を config.toml の上に重ねる。
    let ui = match config_dir() {
        Some(dir) => {
            let (ui, warns) = mdgrid::uifile::load(&dir);
            warnings.extend(warns);
            ui
        }
        None => Default::default(),
    };
    // SR-8: 設定の editor > $VISUAL > $EDITOR > vi。
    let editor = config::resolve_editor(
        config.editor.as_deref(),
        std::env::var("VISUAL").ok().as_deref(),
        std::env::var("EDITOR").ok().as_deref(),
    );
    let color = ColorMode::detect(|k| std::env::var(k).ok());
    let mut app = App::new(target.src, color);
    // notify.state: 知らせの記録は見た目の状態の置き場に持つ。
    app.notify.dir = config::state_dir();
    // routine.state: ルーチンの回の記録も見た目の状態の置き場に持つ。
    app.routine.dir = config::state_dir();
    // keyboard.changes-notice: 前に起動した版の記録も見た目の状態の置き場に持つ。
    app.version_dir = config::state_dir();
    app.prof.ui = ui;
    // SR-36: nerd_font = "auto" は端末の名前で決める(丸い端を自分で描く端末だけ)。
    app.prof.term_program = std::env::var("TERM_PROGRAM").ok();
    // SR-39: 明暗の組のテーマは端末の地の明るさで選ぶ(色を使わない表示では問い合わせない。要るときに1回)。
    if config.terminal.color && !opts.no_color && color != ColorMode::None {
        app.prof.probe = Some(Box::new(|| {
            ui::termbg::light(
                |k| std::env::var(k).ok(),
                std::time::Duration::from_millis(200),
            )
        }));
    }
    app.no_emoji = ui::dumb_terminal(|k| std::env::var(k).ok());
    // WS-6: -w で選んだワークスペースは範囲を決める前に渡す。
    app.workspace_choice.clone_from(&opts.workspace);
    app.start(Startup {
        config,
        warnings,
        readonly: opts.readonly || pick,
        no_color: opts.no_color,
        state_dir: config::state_dir(),
        // BV-17・BV-20: mdgrid のビュー(views.toml)は設定の置き場(config.toml と同じフォルダ)。
        config_dir: config_dir(),
        target: state_target(paths),
        base: target.base,
    });
    app.guessed_root = target.guessed_root;
    if let Some(v) = own_view {
        if !app.has_view_named(v) {
            let names = app.view_names();
            let have = if names.is_empty() {
                Msg::NoViews.text().to_string()
            } else {
                Msg::ViewsAre.fill(&[&names.join(", ")])
            };
            return Err(Msg::NoSuchView.fill(&[&v, &have]));
        }
        app.select_view_named(v);
    }
    Ok((app, editor))
}

/// 画面を出す。一覧で別の表を選んで終わったら(CLI-19)、その表で開き直して続ける。開けなければ
/// 前の表に戻って理由を出す。
fn run_switching(
    mut app: App,
    mut editor: String,
    opts: &Options,
    mut resumer: reopen::Resumer,
) -> ExitCode {
    let mut opts = opts.clone();
    // workspace.switch-keep: この起動で開いた表を、移ったあとも覚えておく(戻ったら開き直さない)。
    let mut kept = ui::keep::Kept::default();
    // workspace.switch-screen: 表を移るあいだも代替画面を出たままにしない(移るたびにシェルの画面が見えないように)。
    let mut session = match Session::start(Screen::Stdout) {
        Ok(s) => s,
        Err(e) => {
            resumer.finish();
            return fail(&Msg::TerminalError.fill(&[&e]));
        }
    };
    // screen.editor-companion: 横の nvim を先に立ち上げておく(最初の `e` で待たないように)。
    if app.editor_open == config::EditorOpen::Companion {
        ui::editor_open::start_companion(&editor);
    }
    loop {
        if let Err(e) = session.run(&mut app, &editor, &mut |a| resumer.tick(a)) {
            drop(session);
            ui::editor_open::shutdown();
            resumer.finish();
            return fail(&Msg::TerminalError.fill(&[&e]));
        }
        // stack.add・stack.page-open: 表を開いて今の表の下に並べる・ページを開く。開けなければ理由を出して戻る。
        if let Some(req) = app.stack_request.take() {
            app.quit = false;
            match req {
                StackRequest::Add(place) => match open_app(
                    std::slice::from_ref(&place.path),
                    None,
                    &opts,
                    false,
                    Vec::new(),
                ) {
                    Ok((mut next, _)) => {
                        if let Some(v) = &place.view {
                            next.select_view_named(v);
                        }
                        next.place_name = Some(place.name.clone());
                        app.stack_push(next);
                    }
                    Err(e) => app.message = Some(e),
                },
                StackRequest::Page(name) => match open_page(&app, &name, &opts) {
                    Ok(mut next) => {
                        next.git_pending = std::mem::take(&mut app.git_pending);
                        app = next;
                        resumer.switch(Reopen::new(
                            &ui::stack::target_paths(&app),
                            opts.workspace.clone(),
                            opts.readonly,
                            opts.no_color,
                            opts.config.as_deref(),
                        ));
                    }
                    Err(e) => {
                        app.set_mode(ui::keymap::Mode::Table);
                        app.message = Some(e);
                    }
                },
            }
            continue;
        }
        let Some(place) = app.switch_to.take() else {
            // 端末を戻してから、終わりのメッセージを出す。
            drop(session);
            // screen.editor-companion-close: 横の nvim に閉じるよう送る。
            ui::editor_open::shutdown();
            // resume.herdr-release: 自分で終えた窓は Herdr に返す(立て直しで開き直さない)。
            resumer.finish();
            // write-back.git-when: 終了のときに、まだ git に渡していないノートを流す(失敗は1行で知らせる)。
            if let Some(e) = app.git_flush_at_quit() {
                eprintln!("mdgrid: {e}");
            }
            return ExitCode::SUCCESS;
        };
        // workspace.switch-target: 移る前の表とビューを覚えて、次の表へ持ち越す(切り替えの一覧の移る先)。
        app.leave_visit();
        let visits = std::mem::take(&mut app.visits);
        // REL-4・REL-5: 開き直したあとに選ぶノート。
        let select = app.switch_select.take();
        // CE-25: 関係マップの「+ 新規」で移ったら、開いた表で名前の欄を出す。
        let new_note = std::mem::take(&mut app.switch_new_note);
        // cell-edit.new-linked-note: 移った先の新しいノートの窓で入れるリンクと、作ったあとに戻る表。
        let new_link = app.switch_new_link.take();
        let back = app.switch_return.take();
        let cond = app.switch_cond.take();
        // navigation.across-open: 横断の検索から移った表は、同じ語で検索する(移る先の表に向けたものだけ)。
        let search = app
            .switch_search
            .take()
            .filter(|(p, _)| *p == place.path)
            .map(|(_, w)| w);
        // workspace.switch-keep: 離れる表の鍵(今の表と、今の `-w`)。
        let left =
            ui::drawer::here(&app).map(|p| (ui::keep::KeepKey::new(&p, opts.workspace.clone()), p));
        // WS-2: ワークスペースを開いて移ったら、以後の範囲はそのワークスペース。
        if let Some(ws) = app.switch_workspace.take() {
            opts.workspace = Some(ws);
        } else if std::mem::take(&mut app.switch_leave_workspace) {
            opts.workspace = None;
        }
        // workspace.switch-keep: 移った先で何かを選んだり探したりしない、ただの移動なら、覚えておいた表を使う。
        let plain = select.is_none()
            && !new_note
            && new_link.is_none()
            && back.is_none()
            && cond.is_none()
            && search.is_none();
        let want = ui::keep::KeepKey::new(&place.path, opts.workspace.clone());
        let stamp_of =
            |p: &Path| ui::keep::stamp(config_dir().as_deref(), opts.config.as_deref(), p);
        let reused = if plain {
            kept.take(&want, &stamp_of(&place.path))
        } else {
            kept.forget(&want);
            None
        };
        let opened = match reused {
            Some((next, ed)) => Ok((next, ed, true)),
            None => open_app(
                std::slice::from_ref(&place.path),
                None,
                &opts,
                false,
                Vec::new(),
            )
            .map(|(next, ed)| (next, ed, false)),
        };
        match opened {
            Ok((mut next, ed, was_kept)) => {
                // 別の表へ移っても、まだ git に渡していないノートは持ち越す。
                next.git_pending = std::mem::take(&mut app.git_pending);
                next.visits = visits;
                if was_kept {
                    next.resume_kept();
                }
                let old = std::mem::replace(&mut app, next);
                let old_editor = std::mem::replace(&mut editor, ed);
                if let Some((key, path)) = left {
                    kept.put(key, stamp_of(&path), old, old_editor);
                }
                app.select_after_load = select;
                app.new_note_after_load = new_note;
                app.new_link_after_load = new_link;
                app.return_after_note = back;
                // notice.jump: 通知の欄から移った表は、その名前の条件で絞る。
                if let Some(c) = cond {
                    app.narrow_by_condition(&c);
                }
                if let Some(w) = search {
                    app.search_for(&w);
                }
                if let Some(v) = &place.view {
                    app.select_view_named(v);
                }
                // workspace.switch-origin: 起動の一覧で選んで移ったら、移った先を最初に開いた所にする。
                if std::mem::take(&mut app.visits.retarget) {
                    app.mark_origin(opts.workspace.clone());
                }
                // resume.herdr-follow: 移った表で開き直す命令にする(ビューは次の tick で画面から取る)。
                resumer.switch(Reopen::new(
                    std::slice::from_ref(&place.path),
                    opts.workspace.clone(),
                    opts.readonly,
                    opts.no_color,
                    opts.config.as_deref(),
                ));
            }
            Err(e) => {
                app.quit = false;
                app.visits = visits;
                app.visits.retarget = false;
                app.set_mode(ui::keymap::Mode::Table);
                app.message = Some(e);
            }
        }
    }
}

/// cli.recent-cli: 最近開いた表の行(新しい順。無くなった表は外す。見た目の状態の置き場が無ければ空)。
fn recent_lines() -> String {
    let mut out = String::new();
    if let Some(dir) = config::state_dir() {
        for r in mdgrid::recent::present(&dir) {
            out.push_str(&r.line());
            out.push('\n');
        }
    }
    out
}

/// stack.page-open・stack.page-cli: 範囲のページ `name` を、表を縦に並べた形で開く。`app` は範囲とページを読んだ
/// 表(ページの表はそれぞれ開き直す)。無い名前は「ある名前」を添えた理由。開けない表は飛ばしてメッセージ行に
/// 出し、1つも開けなければ理由。
fn open_page(app: &App, name: &str, opts: &Options) -> Result<App, String> {
    let Some(page) = app.pages.iter().find(|p| p.name == name) else {
        let names: Vec<&str> = app.pages.iter().map(|p| p.name.as_str()).collect();
        return Err(if names.is_empty() {
            Msg::PageNone.fill(&[&name])
        } else {
            Msg::PageUnknown.fill(&[&name, &names.join(", ")])
        });
    };
    let tables = app.scope.as_ref().map_or(&[][..], |s| s.tables.as_slice());
    let mut apps = Vec::new();
    let mut weights = Vec::new();
    let mut errs = Vec::new();
    for t in &page.tables {
        let Some(wt) = tables.iter().find(|x| x.name == t.table) else {
            continue;
        };
        match open_app(
            std::slice::from_ref(&wt.path),
            None,
            opts,
            false,
            Vec::new(),
        ) {
            Ok((mut a, _)) => {
                if let Some(v) = t.view.as_ref().or(wt.view.as_ref()) {
                    a.select_view_named(v);
                }
                a.place_name = Some(t.table.clone());
                apps.push(a);
                weights.push(t.height);
            }
            Err(e) => errs.push(format!("{}: {e}", t.table)),
        }
    }
    let failed = Msg::PageOpenFailed.fill(&[&name, &errs.join(" / ")]);
    let mut out =
        App::stack_of(apps, weights, Some(name.to_string())).ok_or_else(|| failed.clone())?;
    if !errs.is_empty() {
        out.message = Some(match out.message.take() {
            Some(m) => format!("{m} / {failed}"),
            None => failed,
        });
    }
    Ok(out)
}

/// `--pick path` の1行(OUT-3): ノートの実体のパスが起動の引数のフォルダ(`.base` ならそのフォルダ)を
/// 正規化した場所の下なら「引数の文字 + 相対」、どれの下でもなければ実体の絶対パス。`.csv`・`.tsv` もそのフォルダ。
pub(crate) fn pick_path(args: &[PathBuf], note: &Path) -> String {
    for arg in args {
        let dir = if is_base(arg) || is_csv(arg) {
            arg.parent().unwrap_or(Path::new(""))
        } else {
            arg.as_path()
        };
        let real = if dir.as_os_str().is_empty() {
            std::fs::canonicalize(".")
        } else {
            std::fs::canonicalize(dir)
        };
        if let Some(rel) = real
            .ok()
            .and_then(|r| note.strip_prefix(r).ok().map(Path::to_path_buf))
        {
            return slash(dir.join(rel).to_string_lossy().into_owned());
        }
    }
    slash(note.to_string_lossy().into_owned())
}

/// 行の `--pick path`・`--with-path` の文字: 行のあるファイルの `pick_path` に、ファイルの中の位置の印
/// (CSV の `#行の番号`。`Source::locate`)を付けたもの。
pub(crate) fn row_path(args: &[PathBuf], src: &dyn Source, row: &mdgrid::source::RowId) -> String {
    let (file, at) = src.locate(row);
    pick_path(args, &file) + &at
}

/// パスの区切りを `/` にする(Windows でも。CLI-14 の `--with-path` を OS をまたいで `--apply` で戻せるように)。
fn slash(p: String) -> String {
    if cfg!(windows) {
        p.replace('\\', "/")
    } else {
        p
    }
}

/// mdgrid のビュー(views.toml)の置き場。config.toml と同じフォルダ(BV-17・BV-20)。
fn config_dir() -> Option<PathBuf> {
    config::config_path().and_then(|p| p.parent().map(std::path::Path::to_path_buf))
}

/// ビューの行から出すもの: 表(CLI-5。形と、先頭にパスの列を足すか(CLI-14))か、問題(CLI-23)。
#[derive(Clone, Copy, PartialEq)]
enum ViewOut {
    Print(print::Format, bool),
    /// `--view` で選んだビューの行の問題(真なら本文と雛形の見出しも比べる。cli.check-template)。
    Check(bool),
    /// cli.check-problems: `--view` の無い `--check`。表の全部の行(どのビューの絞り込みも当てない)の問題。
    CheckAll(bool),
    /// condition.count: 行の数。
    Count,
}

/// notice.cli: 画面を出さずに、通知の欄の項目を1行ずつ出す。表は画面と同じ道で開き(範囲も同じ)、
/// 読むだけ・色なしにする。項目が無ければ何も出さない。
fn notices_cli(paths: &[PathBuf], opts: &Options) -> ExitCode {
    let opts = Options {
        no_color: true,
        readonly: true,
        ..opts.clone()
    };
    let (mut app, _) = match open_app(paths, opts.view.as_deref(), &opts, true, Vec::new()) {
        Ok(a) => a,
        Err(e) => return fail(&e),
    };
    while !app.loaded() {
        app.load_step(LOAD_BUDGET);
    }
    let lines = app.notice_report();
    let mut out = String::new();
    for l in lines {
        out.push_str(&l);
        out.push('\n');
    }
    emit(Ok(out.into_bytes()))
}

/// notify.cli・notify.fail: 画面を出さずに `[[notify]]` の項目を1回確かめて鳴らす。表は画面と同じ道で開く
/// (範囲も同じ)。端末の合図は標準出力が端末のときだけ送り、ほかは何も出さない。届けられなかった出す先と
/// 読めない表の理由は標準エラーに1行ずつ出して終了コード 1、記録を作り直した旨は標準エラーに出して 0。
fn notify_cli(paths: &[PathBuf], opts: &Options) -> ExitCode {
    let opts = Options {
        no_color: true,
        readonly: true,
        ..opts.clone()
    };
    let (app, _) = match open_app(paths, opts.view.as_deref(), &opts, true, Vec::new()) {
        Ok(a) => a,
        Err(e) => return fail(&e),
    };
    // notify.marker-no-command: 印の知らせの警告(コマンドの出し先を外したなど)は、画面が無いので標準エラーに出す。
    if let Ok((config, _)) = load_config(opts.config.as_deref(), config::config_path()) {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let (_, marker_warns) = config::for_table(&config, &state_target(paths), home.as_deref());
        let mut err = io::stderr();
        for line in &marker_warns {
            let _ = writeln!(err, "{}", ui::width::sanitize(line));
        }
    }
    let (today, now) = mdgrid::clock::today_now(|k| std::env::var(k).ok());
    let tty = io::stdout().is_terminal();
    let report = app.notify_once(today, now, &mut |b| {
        // notify.terminal: パイプやファイルには送らない(届けられなかったとは数えない)。
        if tty {
            let mut out = io::stdout();
            out.write_all(&b)
                .and_then(|()| out.flush())
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    });
    let mut err = io::stderr();
    for line in report.failures.iter().chain(&report.warnings) {
        let _ = writeln!(err, "{}", ui::width::sanitize(line));
    }
    if report.failures.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

/// routine.cli・routine.fail・routine.readonly: 画面を出さずに、範囲のルーチンの表の来ている回を全部、確かめずに
/// 作る。表は画面と同じ道で開く(範囲も同じ)。作ったノートのパスを標準出力に1行ずつ出す。印の警告・記録を
/// 作り直した旨は標準エラーに出し、作れなかった回と読めない表・決まりがあれば理由を1行ずつ出して終了コード 1。
/// 読むだけ(`--readonly`)では何も書かずに理由1行と終了コード 2。
fn runs_cli(paths: &[PathBuf], opts: &Options) -> ExitCode {
    if opts.readonly {
        return fail(Msg::RoutineReadonly.text());
    }
    let opts = Options {
        no_color: true,
        readonly: true,
        ..opts.clone()
    };
    let (app, _) = match open_app(paths, opts.view.as_deref(), &opts, true, Vec::new()) {
        Ok(a) => a,
        Err(e) => return fail(&e),
    };
    let (today, now) = mdgrid::clock::today_now(|k| std::env::var(k).ok());
    let report = app.routine_once(today, now);
    let mut err = io::stderr();
    // 印の警告は、ほかの画面を出さない起動(marker_for_print)と同じく頭に mdgrid: を付ける。
    for line in &app.routine.warnings {
        let _ = writeln!(err, "mdgrid: {}", ui::width::sanitize(line));
    }
    for line in report.warnings.iter().chain(&report.failures) {
        let _ = writeln!(err, "{}", ui::width::sanitize(line));
    }
    let mut out = String::new();
    for p in &report.made {
        out.push_str(&p.display().to_string());
        out.push('\n');
    }
    let code = emit(Ok(out.into_bytes()));
    if report.failures.is_empty() {
        code
    } else {
        ExitCode::from(1)
    }
}

/// condition.marker-layer・condition.columns-present: ほかの表を数える・確かめるときの、その表の条件(その表の印を
/// 全体の設定の条件 `global` に重ねたもの)。表の `.base` の式の `cond()` もこの条件で読む(糸ごとに置く)。
fn table_conds(
    paths: &[PathBuf],
    global: &std::sync::Arc<condition::Conditions>,
) -> std::sync::Arc<condition::Conditions> {
    paths
        .first()
        .map_or_else(|| global.clone(), |p| config::table_conditions(p, global))
}

/// condition.columns-present: 読み終えた表で、列 `col` が表の行(`.base` の最上位の絞り込みのあと)にあるか。
/// 画面の `App::has_table_column` と同じ判定(ノートのキーは値を持つ行が1つでもあれば、`formula.x` は表の式に x があれば)。
fn table_has(src: &dyn Source, base: Option<&Base>, col: &str, today: i64, now: i64) -> bool {
    if let Some(f) = col.strip_prefix("formula.") {
        return base.is_some_and(|b| b.formula_names().iter().any(|n| n == f));
    }
    let prop = |r: &mdgrid::source::RowId, k: &str| src.get(r, k).value;
    src.columns().iter().any(|c| c == col)
        && src.rows().iter().any(|r| {
            src.get(r, col).value.is_some()
                && base.is_none_or(|b| b.keeps(src, &prop, r, today, now))
        })
}

/// notice.scope・notice.count-rows・notice.unreadable・notice.columns-present: 表ごとに、表の行(`.base` の最上位の
/// 絞り込みと、いつも隠す条件のあと)のうち名前 `cond` の条件に当たる行を数える。条件はその表の印を `global` に
/// 重ねたもので、その表に無い条件と、その表で使えない条件(condition.columns-present)は数えない(0)。開けない表は
/// 理由にする。通知の欄(裏の糸)と `--notices` が使う。
pub(crate) fn count_tables(
    places: &[(String, PathBuf)],
    cond: &str,
    global: &std::sync::Arc<condition::Conditions>,
    today: i64,
    now: i64,
) -> Vec<(String, PathBuf, Result<usize, String>)> {
    places
        .iter()
        .map(|(name, path)| {
            let conds = table_conds(std::slice::from_ref(path), global);
            let _here = condition::scoped(conds.clone());
            let counted = open_target(std::slice::from_ref(path), None).map(|t| {
                let mut src = t.src;
                while !src.load(LOAD_BUDGET).done {}
                let base = t.base.map(|(b, _, _)| b);
                let Some(e) = conds.expr(cond).filter(|e| {
                    condition::usable(e, &|c| {
                        table_has(src.as_ref(), base.as_ref(), c, today, now)
                    })
                }) else {
                    return 0;
                };
                let hides = hide_exprs(&conds);
                let prop = |r: &mdgrid::source::RowId, k: &str| src.get(r, k).value;
                let hits = |r: &mdgrid::source::RowId, e: &mdgrid::expr::Expr| {
                    let v = match &base {
                        Some(b) => b.eval_row(src.as_ref(), &prop, r, e, today, now),
                        None => base::eval_plain(src.as_ref(), &prop, r, e, today, now),
                    };
                    mdgrid::expr::passes(&v)
                };
                src.rows()
                    .iter()
                    .filter(|r| {
                        base.as_ref()
                            .is_none_or(|b| b.keeps(src.as_ref(), &prop, r, today, now))
                    })
                    .filter(|r| !hides.iter().any(|e| hits(r, e)))
                    .filter(|r| hits(r, e))
                    .count()
            });
            (name.clone(), path.clone(), counted)
        })
        .collect()
}

/// いつも隠す条件の式(condition.hide-always)。
fn hide_exprs(conds: &condition::Conditions) -> Vec<mdgrid::expr::Expr> {
    conds
        .list()
        .iter()
        .filter(|c| c.hide)
        .filter_map(|c| conds.expr(&c.name).cloned())
        .collect()
}

/// notify.item・notify.text・notify.new-match・notify.columns-present: 表ごとに、表の行(`.base` の最上位の絞り込みと、
/// いつも隠す条件のあと)のうち項目の条件に当たる行を、項目の題と文を埋めて返す。条件はその表の印を `global` に
/// 重ねたもので、その表に無い条件と、その表で使えない条件(condition.columns-present)は確かめない(当たる行なし)。
/// 開けない表は理由にする。表の見分けは開くパスの並び。行の見分けは、ノートはファイルのパス、CSV・TSV は表の
/// パスと行の値の並び(tbd~notify.csv-row-id)。開いている画面(裏の糸)と `--notify` が使う。
pub(crate) fn notify_hits(
    places: &[(String, Vec<PathBuf>)],
    global: &std::sync::Arc<condition::Conditions>,
    item: &mdgrid::notify::Item,
    label: &str,
    today: i64,
    now: i64,
) -> Vec<(String, Result<Vec<mdgrid::notify::Hit>, String>)> {
    use mdgrid::notify::{fill, Hit};
    places
        .iter()
        .map(|(name, paths)| {
            let key = paths
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join("\n");
            let conds = table_conds(paths, global);
            let _here = condition::scoped(conds.clone());
            let hits = open_target(paths, None).map(|t| {
                let mut src = t.src;
                while !src.load(LOAD_BUDGET).done {}
                let base = t.base.map(|(b, _, _)| b);
                let Some(cond) = conds.expr(&item.cond).filter(|e| {
                    condition::usable(e, &|c| {
                        table_has(src.as_ref(), base.as_ref(), c, today, now)
                    })
                }) else {
                    return Vec::new();
                };
                let hides = hide_exprs(&conds);
                let prop = |r: &mdgrid::source::RowId, k: &str| src.get(r, k).value;
                let eval = |r: &mdgrid::source::RowId, e: &mdgrid::expr::Expr| match &base {
                    Some(b) => b.eval_row(src.as_ref(), &prop, r, e, today, now),
                    None => base::eval_plain(src.as_ref(), &prop, r, e, today, now),
                };
                let notes = src.notes();
                let columns = src.columns();
                src.rows()
                    .iter()
                    .filter(|r| {
                        base.as_ref()
                            .is_none_or(|b| b.keeps(src.as_ref(), &prop, r, today, now))
                    })
                    .filter(|r| !hides.iter().any(|e| mdgrid::expr::passes(&eval(r, e))))
                    .filter(|r| mdgrid::expr::passes(&eval(r, cond)))
                    .map(|r| {
                        let plain = |k: &str| src.get(r, k).value.as_ref().map(print::value_plain);
                        // notify.text: `{列の名前}` はその行の値。`file.*`・`formula.*` は式として評価する。無い列は空。
                        let value = |k: &str| {
                            let computed = ["file.", "formula.", "note."]
                                .iter()
                                .any(|p| k.starts_with(p));
                            if computed {
                                if let Ok(e) = mdgrid::expr::parse(k) {
                                    return Some(print::val_plain(&eval(r, &e)));
                                }
                            }
                            Some(plain(k).unwrap_or_default())
                        };
                        let (path, _) = src.locate(r);
                        let (id, name) = if notes {
                            let name = src.file(r).map(|f| f.basename).unwrap_or_default();
                            (r.0.clone(), name)
                        } else {
                            let values: Vec<String> = columns
                                .iter()
                                .map(|c| plain(c).unwrap_or_default())
                                .collect();
                            let first = values.first().cloned().unwrap_or_default();
                            (
                                format!("{}\u{1f}{}", path.display(), values.join("\u{1f}")),
                                first,
                            )
                        };
                        Hit {
                            id,
                            path,
                            title: item
                                .title
                                .as_deref()
                                .map_or_else(|| label.to_string(), |t| fill(t, &value)),
                            text: item.text.as_deref().map_or(name, |t| fill(t, &value)),
                        }
                    })
                    .collect()
            });
            // notify.fail: 読めない表は、どの表かが分かるよう名前を添える。
            (key, hits.map_err(|e| format!("{name}: {e}")))
        })
        .collect()
}

/// condition.hide-everywhere・condition.view-settings: いつも隠す名前の条件に当たる行と、mdgrid のビューに
/// 掛けた名前の条件に合わない行を、表から除く(画面の grid.rs の重ねと同じ判定)。
fn drop_by_conditions(
    table: &mut print::Table,
    view: print::ViewDef<'_>,
    src: &dyn Source,
    show_hidden: bool,
    today: i64,
    now: i64,
) {
    let conds = condition::current();
    let hide: Vec<&mdgrid::expr::Expr> = if show_hidden {
        Vec::new()
    } else {
        conds
            .list()
            .iter()
            .filter(|c| c.hide)
            .filter_map(|c| conds.expr(&c.name))
            .collect()
    };
    let named: Vec<(Option<&mdgrid::expr::Expr>, bool)> = match view {
        print::ViewDef::Native(nv) => nv
            .settings
            .named
            .iter()
            .map(|n| (conds.expr(&n.name), n.hide))
            .collect(),
        _ => Vec::new(),
    };
    if hide.is_empty() && named.is_empty() {
        return;
    }
    let prop = |r: &mdgrid::source::RowId, k: &str| src.get(r, k).value;
    let hits = |r: &mdgrid::source::RowId, e: &mdgrid::expr::Expr| {
        let v = match view {
            print::ViewDef::Base(b, _) => b.eval_row(src, &prop, r, e, today, now),
            _ => base::eval_plain(src, &prop, r, e, today, now),
        };
        mdgrid::expr::passes(&v)
    };
    let keep: Vec<bool> = table
        .row_ids
        .iter()
        .map(|r| {
            !hide.iter().any(|e| hits(r, e))
                && named
                    .iter()
                    .all(|(e, h)| e.is_some_and(|e| hits(r, e)) != *h)
        })
        .collect();
    let mut k = keep.iter();
    table.rows.retain(|_| *k.next().unwrap_or(&false));
    let mut k = keep.iter();
    table.row_ids.retain(|_| *k.next().unwrap_or(&false));
}

/// `--print`(CLI-5): ノートを全部読んでから、ビューの表を標準出力に出す。画面の見た目の状態は使わず、
/// 何も書かない(WB-15)。警告(設定・views.toml・評価できない列)は標準エラーに1行ずつ。
/// `with_path`(CLI-14)なら、表の先頭に見出し `path` の列と各行の `--pick path` と同じ形のパスを足す。
/// `ViewOut::Check`(CLI-23)なら、表の代わりにビューの行の問題を出す。
fn print_view(
    paths: &[PathBuf],
    opts: &Options,
    show_hidden: bool,
    out: ViewOut,
    filter: &[String],
    sort: &[String],
    only: &[PathBuf],
) -> ExitCode {
    let (format, with_path) = match out {
        ViewOut::Print(f, w) => (f, w),
        ViewOut::Check(_) | ViewOut::CheckAll(_) | ViewOut::Count => (print::Format::Csv, false),
    };
    // cli.check-problems: 表の全部の行を確かめるときは、ビュー(印の表の view も)を選ばない。
    let whole = matches!(out, ViewOut::CheckAll(_));
    let opts = &Options {
        view: opts.view.clone().filter(|_| !whole),
        ..opts.clone()
    };
    // CLI-16: `列[:asc|:desc]` を先に読む(読めなければ理由1行)。
    let mut sorts = Vec::new();
    for s in sort {
        // 後ろの `:asc`・`:desc` だけを向きと読む(列の名前に `:` があってもよい)。
        let (col, dir) = match s.rsplit_once(':') {
            Some((c, "asc")) => (c, base::Dir::Asc),
            Some((c, "desc")) => (c, base::Dir::Desc),
            _ => (s.as_str(), base::Dir::Asc),
        };
        if col.trim().is_empty() {
            return fail(&Msg::CliBadSort.fill(&[s]));
        }
        sorts.push((col.trim().to_string(), dir));
    }
    let narrowing = !filter.is_empty() || !sorts.is_empty();
    if let Err(e) = check_paths(paths) {
        return fail(&e);
    }
    let (config, mut warnings) = match load_config(opts.config.as_deref(), config::config_path()) {
        Ok(c) => c,
        Err(e) => return fail(&e),
    };
    // condition.marker: 開く表の印の条件を全体の設定の条件に重ね、`--filter` と `.base` の式を読む前に置く。
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let (config, marker_warns) = config::for_table(&config, &state_target(paths), home.as_deref());
    warnings.extend(marker_warns);
    condition::install(config.conditions.clone());
    let target = match open_target(paths, None) {
        Ok(t) => t,
        Err(e) => return fail(&e),
    };
    let guessed_root = target.guessed_root;
    let mut base = target.base.map(|(b, _, _)| b);
    // base-view.table-sort・base-view.table-sort-outputs: 印の表の既定の並べ替え(画面と同じ並び。書き誤りは警告)。
    let (table_sort, sort_warns) = mdgrid::workspace::marker_sort(&state_target(paths));
    warnings.extend(sort_warns);
    let table_sort = table_sort.map(|t| t.rules).unwrap_or_default();
    if let Some(b) = &mut base {
        b.set_table_sort(&table_sort);
    }
    // `--view` は `.base` のビューを先に、無ければ今の対象の mdgrid のビューを名前で探す。
    let mut natives = Vec::new();
    let mut base_view = None;
    let mut native_view = None;
    if let Some(name) = opts.view.as_deref() {
        base_view = base
            .as_ref()
            .and_then(|b| b.views.iter().position(|v| v.name == name));
        if base_view.is_none() {
            if let Some(dir) = config_dir() {
                let (vs, warns) = views::load_views(&dir, &state_target(paths));
                warnings.extend(warns);
                natives = vs;
            }
            native_view = natives.iter().position(|v| v.name == name);
            if native_view.is_none() {
                let names: Vec<&str> = base
                    .iter()
                    .flat_map(|b| b.views.iter().map(|v| v.name.as_str()))
                    .chain(natives.iter().map(|v| v.name.as_str()))
                    .collect();
                let have = if names.is_empty() {
                    Msg::NoViews.text().to_string()
                } else {
                    Msg::ViewsAre.fill(&[&names.join(", ")])
                };
                // ビューが読めずに落ちたときは、読めなかった理由(views.toml の警告)を先に出す。
                for w in &warnings {
                    eprintln!("mdgrid: {w}");
                }
                return fail(&Msg::NoSuchView.fill(&[&name, &have]));
            }
        }
    }
    let mut src = target.src;
    while !src.load(LOAD_BUDGET).done {}
    // CLI-16: .base のビューには絞り込みと並べ替えを足し、フォルダは既定の表の列の .base にして足す。
    if !sorts.is_empty() {
        // 知っている列: ビューの列・ノートのキー・file.*・.base の式。ほかは綴りの誤りとして止める。
        let mut known: std::collections::HashSet<String> = src.columns().into_iter().collect();
        if let Some(b) = &base {
            if let Some(v) = b.views.get(base_view.unwrap_or(0)) {
                known.extend(v.order.iter().cloned());
            }
            known.extend(
                b.formula_names()
                    .into_iter()
                    .map(|n| format!("formula.{n}")),
            );
        }
        for (c, _) in &sorts {
            let bare = c.strip_prefix("note.").unwrap_or(c);
            if !bare.starts_with("file.") && !known.contains(bare) {
                return fail(&Msg::CliUnknownSort.fill(&[c]));
            }
        }
    }
    if narrowing {
        if let Some(k) = native_view {
            return fail(&Msg::CliFilterNativeView.fill(&[&natives[k].name]));
        }
        let b = base.get_or_insert_with(|| base::Base::plain(src.columns()));
        b.narrow(base_view.unwrap_or(0), filter, &sorts);
    }
    // cli.check-problems: 表の全部の行は、最初のビューの絞り込みを外したもの(全体の絞り込みは残す)。
    if whole {
        if let Some(b) = &mut base {
            b.open_first_view();
        }
    }
    let view = match (native_view, &base) {
        (Some(k), _) => print::ViewDef::Native(&natives[k]),
        (None, Some(b)) => print::ViewDef::Base(b, base_view.unwrap_or(0)),
        (None, None) => print::ViewDef::Default,
    };
    let (today, now) = print::today_now(|k| std::env::var(k).ok());
    // cli.print-group-order: 行の並びは画面と同じく、グループ分けの列の値の候補(開く表で効く `[rules.<列>] values`)の
    // 順。並びの要らない数と確かめでは読まない。設定の警告は設定と印を読むところが出すので、ここでは重ねて出さない。
    let rules = match out {
        ViewOut::Print(..) => resolve_table(&config, paths, opts).0.rules,
        ViewOut::Check(_) | ViewOut::CheckAll(_) | ViewOut::Count => Default::default(),
    };
    let values_of = |c: &str| rules.get(c).and_then(|r| r.values.clone());
    let mut table = match print::table_in(src.as_ref(), view, &table_sort, today, now, &values_of) {
        Ok(t) => t,
        Err(e) => return fail(&e.replace('\n', " ")),
    };
    if !only.is_empty() {
        let keep: Vec<bool> = table
            .row_ids
            .iter()
            .map(|id| only.iter().any(|o| Path::new(&id.0) == o))
            .collect();
        let mut k = keep.iter();
        table.rows.retain(|_| *k.next().unwrap_or(&false));
        let mut k = keep.iter();
        table.row_ids.retain(|_| *k.next().unwrap_or(&false));
    }
    // condition.hide-everywhere・condition.view-settings: いつも隠す名前の条件(`--show-hidden` で当てない)と、
    // mdgrid のビューに掛けた名前の条件。表の全部の行を確かめる `--check` でも、いつも隠す条件は当てる
    // (tbd~cli.check-hidden-rows)。
    drop_by_conditions(&mut table, view, src.as_ref(), show_hidden, today, now);
    if out == ViewOut::Count {
        for w in warnings.iter().chain(&table.warnings) {
            eprintln!("mdgrid: {w}");
        }
        return emit(Ok(format!("{}\n", table.rows.len()).into_bytes()));
    }
    if let ViewOut::Check(template) | ViewOut::CheckAll(template) = out {
        return check_rows(
            paths,
            opts,
            &config,
            src.as_ref(),
            &table.row_ids,
            warnings,
            template,
        );
    }
    if with_path {
        let column = base::Column {
            id: "path".into(),
            title: "path".into(),
        };
        table.columns.insert(0, column);
        for (cells, id) in table.rows.iter_mut().zip(&table.row_ids) {
            let p = row_path(paths, src.as_ref(), id);
            cells.insert(0, print::PrintCell::Prop(Some(Value::Str(p))));
        }
        // cli.print-rev: --apply が、書き出したあとに変わった行を見分ける印。
        if !print::add_rev(&mut table, src.as_ref(), format) {
            eprintln!("mdgrid: {}", Msg::PrintRevClash.text());
        }
    }
    for w in warnings.iter().chain(&table.warnings) {
        eprintln!("mdgrid: {w}");
    }
    if let Some(root) = guessed_root.filter(|_| table.rows.is_empty()) {
        eprintln!("mdgrid: {}", Msg::VaultRootGuessed.fill(&[&root.display()]));
    }
    emit(Ok(print::render(&table, format).into_bytes()))
}

/// 起動の引数のうち、ある `.md` のファイルの実体のパス(CLI-15)。
fn md_files(paths: &[PathBuf]) -> Vec<PathBuf> {
    paths
        .iter()
        .filter(|x| x.extension().is_some_and(|e| e.eq_ignore_ascii_case("md")) && x.is_file())
        .filter_map(|x| x.canonicalize().ok())
        .collect()
}

/// `--check`(CLI-23): 行 `rows` の問題を `パス:行: 列: 理由` で出し、数を標準エラーに。あれば終了コード 1。
fn check_rows(
    paths: &[PathBuf],
    opts: &Options,
    config: &Config,
    src: &dyn mdgrid::source::Source,
    rows: &[mdgrid::source::RowId],
    mut warnings: Vec<String>,
    template: bool,
) -> ExitCode {
    let (resolved, w) = resolve_table(config, paths, opts);
    warnings.extend(w);
    for w in &warnings {
        eprintln!("mdgrid: {w}");
    }
    // CE-2・CE-35: 設定の型が先、無ければノートの型(画面と同じ)。
    let kind = |c: &str| match resolved.types.get(c) {
        Some(k) => *k,
        None => src.kind(c).kind,
    };
    let found = mdgrid::rules::check(src, rows, &kind, &resolved.rules);
    // パスと行の順(キーの無い問題はそのパスの後ろ)。
    let mut lines: Vec<(String, usize, String)> = found
        .iter()
        .map(|f| {
            let path = row_path(paths, src, &f.row);
            let at = f.line.map_or(String::new(), |n| format!(":{n}"));
            let text = format!("{path}{at}: {}: {}\n", f.col, f.reason.text());
            (path, f.line.unwrap_or(usize::MAX), text)
        })
        .collect();
    let mut count = found.len();
    // cli.check-unreadable: 読めないノートは値の問題が出ないので、ノートごとに1行出す(理由の文に行の番号がある)。
    for row in rows {
        if let Some(why) = src.unreadable(row) {
            let path = row_path(paths, src, row);
            let text = format!("{path}: _frontmatter: {}\n", print::one_line(&why));
            lines.push((path, usize::MAX, text));
            count += 1;
        }
    }
    // cli.check-template: 本文と雛形の見出しも比べる。
    if template {
        match body_cli::template_lines(paths, src, rows, &resolved.new_note.body) {
            Ok(more) => {
                count += more.len();
                lines.extend(more);
            }
            Err(e) => return fail(&e),
        }
    }
    lines.sort_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
    let out: String = lines.into_iter().map(|(_, _, t)| t).collect();
    if count == 0 {
        return emit(Ok(Vec::new()));
    }
    eprintln!("mdgrid: {}", Msg::CheckCount.fill(&[&count]));
    match emit(Ok(out.into_bytes())) {
        c if c == ExitCode::SUCCESS => ExitCode::from(1),
        c => c,
    }
}

/// `--new-note`(cli.new-note-create): 画面を出さずに、画面の新しいノートと同じ設定(`[new_note]` の folder・
/// set・hidden・body と雛形の変数)でノートを1つ作り、作ったパスを1行出す。`--set 列=値` は窓の答えと同じに扱う
/// (列の型で読む。空の値はその列を書かない)。作れなければ何も書かずに理由1行と終了コード 2。
/// ビューの絞り込みの値は使わない(`tbd~cli.new-note-view-values`)。名前は必ず渡す(`tbd~cli.new-note-name-template`)。
/// 印の根の表のノートを置くフォルダを渡したら、その表として作る(cli.new-note-table-folder)。
fn new_note_cli(
    paths: &[PathBuf],
    opts: &Options,
    use_marker: bool,
    name: &str,
    sets: &[String],
    json: Option<&str>,
    named: Option<&str>,
) -> ExitCode {
    use mdgrid::newnote;
    use mdgrid::source::{Edit, NewValue};
    use mdgrid::types::{self, Kind};
    let [given] = paths else {
        return fail(Msg::NewNoteCliOne.text());
    };
    if let Err(e) = check_paths(paths) {
        return fail(&e);
    }
    if !given.is_dir() {
        return fail(Msg::NewNoteCliOne.text());
    }
    let (config, mut warnings) = match load_config(opts.config.as_deref(), config::config_path()) {
        Ok(c) => c,
        Err(e) => return fail(&e),
    };
    let (root, table, within) = match named {
        // cli.table-new-note: `--table` の表の決まりで、印の根(渡したフォルダの書き方のまま)からの場所に作る。
        // `-w` のワークスペースの表は、フォルダの表ならそのフォルダ、`.base` の表ならそのフォルダを根にする。
        Some(t) => match named_table(paths, t, opts.workspace.as_deref()) {
            Ok(t) => {
                let root = match &opts.workspace {
                    Some(_) if t.path.is_dir() => t.path.clone(),
                    Some(_) => t
                        .path
                        .parent()
                        .map_or_else(|| ".".into(), Path::to_path_buf),
                    None => match table_marker_root(paths) {
                        Ok((_, r)) => r,
                        Err(e) => return fail(&e),
                    },
                };
                (root, vec![t.path], None)
            }
            Err(e) => return fail(&e),
        },
        // cli.new-note-table-folder: 渡したフォルダが印の根の表のノートのフォルダなら、作る場所の根は印の根(渡した
        // フォルダからその表のフォルダの段だけ上がったもの。今のフォルダなら `..`)にして、その表の範囲で設定を重ねる。
        None => match table_of_folder(given).filter(|_| use_marker) {
            Some((t, rel, root)) => (root, vec![t.path], Some(rel)),
            // 設定は画面と同じ範囲で重ねる: 印の `open` の表があればその表の範囲(`--raw` なら フォルダそのもの)。
            None => (
                given.clone(),
                marker_for_print(paths.to_vec(), opts, use_marker).0,
                None,
            ),
        },
    };
    let root = &root;
    let (resolved, w) = resolve_table(&config, &table, opts);
    warnings.extend(w);
    // 列の型は画面と同じ順(設定 → ノートからの推定)。推定は作る場所のノートから(無ければ渡したフォルダ)。
    let folder_dir = root.join(resolved.new_note.folder.trim().trim_matches('/'));
    let read_from = if named.is_some() && folder_dir.is_dir() {
        vec![folder_dir]
    } else {
        paths.to_vec()
    };
    let mut src = match Markdown::open(&read_from) {
        Ok(s) => s,
        Err(e) => return fail(&Msg::CannotOpen.fill(&[&e])),
    };
    while !src.load(LOAD_BUDGET).done {}
    let kind = |c: &str| match resolved.types.get(c) {
        Some(k) => *k,
        None => src.kind(c).kind,
    };
    let mut answers: Vec<Edit> = Vec::new();
    for s in sets {
        let Some((col, v)) = s.split_once('=') else {
            return fail(&Msg::NewNoteCliBadSet.fill(&[s]));
        };
        let col = col.trim();
        if col.is_empty() || newnote::not_a_key(col) {
            return fail(&Msg::NewNoteCliBadSet.fill(&[s]));
        }
        let k = kind(col);
        let value = if v.trim().is_empty() {
            NewValue::Null
        } else if k == Kind::List {
            NewValue::List(
                v.split(',')
                    .map(str::trim)
                    .filter(|x| !x.is_empty())
                    .map(String::from)
                    .collect(),
            )
        } else {
            match newnote::typed(k, v) {
                Some(x) => x,
                // routine.rule-type-writes: 読めない決まりは、列と値と書ける形の例を出して作らない。
                None if k == Kind::Recurrence => {
                    return fail(&format!(
                        "--set {col}={v}: {}",
                        Msg::RuleWriteBad.fill(&[&v])
                    ))
                }
                None => return fail(&Msg::NewNoteCliBadValue.fill(&[&col, &v])),
            }
        };
        answers.retain(|e| e.key != col);
        answers.push(Edit {
            key: col.to_string(),
            value,
        });
    }
    // ai.mcp-create-typed: MCP の `create` の値(JSON)。数と真偽は、型の決まっていない列でもその型のまま入れ、並びは
    // 要素をそのまま(`,` で分けずに)入れる。文字の値は `--set` と同じに列の型で読む。
    if let Some(json) = json {
        let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(json)
        else {
            return fail(&Msg::NewNoteCliBadSet.fill(&[&json]));
        };
        for (col, v) in &map {
            let col = col.trim();
            if col.is_empty() || newnote::not_a_key(col) {
                return fail(&Msg::NewNoteCliBadSet.fill(&[&col]));
            }
            let k = kind(col);
            let shown = match v {
                serde_json::Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            let bad = || {
                // routine.rule-type-writes: 読めない決まりは、列と値と書ける形の例を出す。
                if k == Kind::Recurrence {
                    return fail(&format!("{col}: {}", Msg::RuleWriteBad.fill(&[&shown])));
                }
                fail(&Msg::NewNoteCliBadValue.fill(&[&col, &shown]))
            };
            let value = match v {
                serde_json::Value::Null => continue,
                serde_json::Value::Array(items) => {
                    let mut list = Vec::new();
                    for item in items {
                        match item {
                            serde_json::Value::String(s) => list.push(s.clone()),
                            serde_json::Value::Number(n) => list.push(n.to_string()),
                            serde_json::Value::Bool(b) => list.push(b.to_string()),
                            _ => return bad(),
                        }
                    }
                    if k != Kind::List && k != Kind::Text {
                        return bad();
                    }
                    NewValue::List(list)
                }
                serde_json::Value::Object(_) => return bad(),
                serde_json::Value::Bool(b) if matches!(k, Kind::Text | Kind::Checkbox) => {
                    NewValue::Bool(*b)
                }
                serde_json::Value::Number(n) if matches!(k, Kind::Text | Kind::Number) => {
                    match (n.as_i64(), n.as_f64()) {
                        (Some(i), _) => NewValue::Int(i),
                        (None, Some(f)) if f.is_finite() => NewValue::Float(f),
                        _ => return bad(),
                    }
                }
                _ if shown.trim().is_empty() => NewValue::Null,
                _ if k == Kind::List => NewValue::List(
                    shown
                        .split(',')
                        .map(str::trim)
                        .filter(|x| !x.is_empty())
                        .map(String::from)
                        .collect(),
                ),
                _ => match newnote::typed(k, &shown) {
                    Some(x) => x,
                    None => return bad(),
                },
            };
            answers.retain(|e| e.key != col);
            answers.push(Edit {
                key: col.to_string(),
                value,
            });
        }
    }
    let mut rule = resolved.new_note.clone();
    // cli.new-note-table-folder: 表のフォルダを渡したら、そのフォルダの中に作る(設定のフォルダがその中ならそのまま)。
    if let Some(rel) = &within {
        let folder = rule.folder.trim().trim_matches('/');
        if folder != rel && !folder.starts_with(&format!("{rel}/")) {
            rule.folder.clone_from(rel);
        }
    }
    let (today, now) = print::today_now(|k| std::env::var(k).ok());
    // cli.new-note-name-head: `name_head = "hide"` なら、渡した名前に名前の雛形の頭を付ける(画面の窓と同じ決まり)。
    // cell-edit.template-vars-id-same: 名前の頭・前もって入れる値・本文の `{uuid}`・`{uid}` は1つの値(画面の窓と同じ)。
    let ids = newnote::Ids::new();
    let head = newnote::hidden_head(&rule, today, &ids);
    let full = newnote::attach_head(&head, name, resolved.display.note_name);
    // cell-edit.template-vars-name-head: `{name}` は頭を付ける前の、渡した名前(頭を隠さなければ同じ)。
    let bare = name.trim();
    let bare = bare.strip_suffix(".md").unwrap_or(bare);
    let name = full.as_str();
    let vars = newnote::Vars {
        today,
        minutes: now.rem_euclid(86_400) / 60,
        name: bare.rsplit('/').next().unwrap_or(bare).to_string(),
        folder: rule.folder.trim().trim_matches('/').to_string(),
    };
    // 前もって入れる値の変数を埋め、日付・日時の列の文字は日付として書く(画面と同じ)。
    for (key, v) in &mut rule.set {
        *v = match newnote::expand_value_ids(v, &vars, &ids) {
            NewValue::Str(s)
                if types::date_or_datetime(&s)
                    && matches!(kind(key), Kind::Date | Kind::DateTime) =>
            {
                NewValue::Date(s)
            }
            v => mdgrid::source::date_if_untyped(&src, key, v),
        };
    }
    let path = match newnote::note_path(root, &rule.folder, name) {
        Ok(p) => p,
        Err(e) => return fail(&e),
    };
    let empty = |v: Option<&NewValue>| match v {
        None | Some(NewValue::Null) => true,
        Some(NewValue::Str(s)) => s.trim().is_empty(),
        Some(NewValue::List(items)) => items.is_empty(),
        _ => false,
    };
    let missing = rule.required.iter().find(|c| {
        let answered = answers.iter().find(|e| &e.key == *c).map(|e| &e.value);
        let preset = rule.set.iter().find(|(k, _)| k == *c).map(|(_, v)| v);
        empty(answered.or(preset))
    });
    if let Some(c) = missing {
        return fail(&Msg::NewNoteCliRequired.fill(&[c]));
    }
    // cli.new-note-body-folder: 雛形のフォルダなら、画面で選ばずに作るときと同じ最初の雛形(無ければ本文なし)。
    let body = match newnote::read_body(root, &newnote::default_body(root, &rule.body)) {
        Ok(b) => b,
        Err(e) => return fail(&e),
    };
    let bytes = match newnote::build_with_ids(&rule, &[], &answers, &vars, &ids, body.as_deref()) {
        Ok(b) => b,
        Err(e) => return fail(&e),
    };
    if let Err(e) = newnote::create(&path, &bytes) {
        return fail(&Msg::NoteCannotCreate.fill(&[&path.display(), &e]));
    }
    for w in &warnings {
        eprintln!("mdgrid: {w}");
    }
    // routine.rule-type-writes: 書いた繰り返しの決まりの、次の3回の日。
    for e in &answers {
        if let (Kind::Recurrence, NewValue::Str(s)) = (kind(&e.key), &e.value) {
            if let Some(line) = mdgrid::recurrence::next_runs_line(&e.key, s, today) {
                eprintln!("mdgrid: {line}");
            }
        }
    }
    // cli.new-note-report: 渡したフォルダにつないだ形で出す(表のフォルダを渡したときも)。
    let shown = within
        .as_deref()
        .and_then(|rel| path.strip_prefix(root.join(rel)).ok())
        .map_or_else(|| path.clone(), |rest| given.join(rest));
    emit(Ok(
        format!("{}\n", slash(shown.display().to_string())).into_bytes()
    ))
}

/// cli.new-note-table-folder・cli.launch-table-folder: `folder` が、上の印(自分は印の根でない)に書いた表のノートを
/// 置くフォルダなら、(その表, 印の根からのフォルダ, 印の根)。印の根と表のパスは `folder` の書き方のまま(相対なら
/// 相対。印の `open` と同じ形)。ノートを置くフォルダは、表の `[new_note] folder` と、表の `.base` の絞り込みの
/// `file.inFolder`。当たる表が2つ以上なら印の順で最初のもの。
fn table_of_folder(folder: &Path) -> Option<(mdgrid::workspace::WsTable, String, PathBuf)> {
    use mdgrid::workspace::{self, MARKER_DIR, MARKER_FILE};
    let real = folder.canonicalize().ok()?;
    if real.join(MARKER_DIR).join(MARKER_FILE).is_file() {
        return None;
    }
    let root = workspace::find_marker(&real)?;
    let rel: Vec<String> = real
        .strip_prefix(&root)
        .ok()?
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    let rel = rel.join("/");
    if rel.is_empty() {
        return None;
    }
    let shown = marker_root_of(folder)?;
    let (ws, _) = workspace::read_marker(&shown);
    ws.tables
        .iter()
        .find(|t| {
            let own = t
                .profile
                .new_note
                .as_ref()
                .is_some_and(|n| n.folder.trim().trim_matches('/') == rel);
            own || base_folder(&root, &t.path).is_some_and(|f| f == rel)
        })
        .map(|t| (t.clone(), rel.clone(), shown.clone()))
}

/// 表の `.base`(印に書いた中身か、`.base` のファイル)の絞り込みの `file.inFolder` が指すフォルダの、印の根
/// `root` からの相対(`/` でつなぐ)。`.base` でない・読めない・当たる絞り込みが無い・根の外なら None。
fn base_folder(root: &Path, table: &Path) -> Option<String> {
    let text = match mdgrid::workspace::inline_base(table) {
        Some((t, _)) => t,
        None if is_base(table) => mdgrid::textfile::read_text(table).ok()?,
        None => return None,
    };
    let b = base::parse(&text).ok()?;
    let dir = mdgrid::newnote::view_folder(&b.filter_exprs(&mut Vec::new()))?;
    // file.inFolder はルートフォルダ(`.obsidian` のある最寄りの上。BV-2)から(画面の new_note.rs と同じ読み)。
    let vault = mdgrid::vault::roots(&[root.to_path_buf()])
        .ok()?
        .into_iter()
        .next()?;
    let rel = vault.join(dir.trim_matches('/'));
    let rel = rel.strip_prefix(root).ok()?;
    let parts: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    Some(parts.join("/"))
}

/// `--apply`・`--edit-body` の `path`(`--with-path` と同じ形。起動の引数のフォルダからの相対か絶対。後ろに行の位置の
/// 印があれば `Source::locate` の印)から行を引く。`rows` は実体のパスと印 → 行。
fn find_note(
    paths: &[PathBuf],
    rows: &std::collections::HashMap<String, mdgrid::source::RowId>,
    p: &str,
) -> apply::Found {
    // 全体をパスとして、と、最後の `#` の後ろを位置の印として(ノートの名前に `#` があっても全体を先に試す)。
    let mut splits = vec![(p, "")];
    if let Some(k) = p.rfind('#') {
        splits.push((&p[..k], &p[k..]));
    }
    let mut hits: Vec<String> = Vec::new();
    for (file, at) in splits {
        let file = Path::new(file);
        let mut tries = vec![file.to_path_buf()];
        for arg in paths {
            let dir = if is_base(arg) || is_csv(arg) {
                arg.parent().unwrap_or(Path::new("")).to_path_buf()
            } else {
                arg.clone()
            };
            tries.push(dir.join(file));
        }
        hits.extend(
            tries
                .into_iter()
                .filter_map(|t| t.canonicalize().ok())
                .map(|t| t.to_string_lossy().into_owned() + at)
                .filter(|t| rows.contains_key(t)),
        );
    }
    hits.sort();
    hits.dedup();
    match hits.len() {
        0 => apply::Found::Missing,
        1 => apply::Found::Row(rows[&hits.remove(0)].clone()),
        _ => apply::Found::Ambiguous,
    }
}

/// `--apply`(CLI-17): CSV・JSON を読み、全部を確かめてから、差分を出す(`--yes` なら書く)。
/// 理由が1つでもあれば何も書かずに終了コード 2。書けなかった行(外で変わった等)は終了コード 1。
fn apply_file(
    paths: &[PathBuf],
    opts: &Options,
    file: &Path,
    yes: bool,
    propose: Option<&str>,
) -> ExitCode {
    if opts.readonly {
        return fail(Msg::ApplyReadonly.text());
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
    let input = match apply::read_input(&text) {
        Ok(r) => r,
        Err(e) => return fail(&e),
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
    let mut src = target.src;
    let (resolved, warns) = resolve_table(&config, paths, opts);
    for w in &warns {
        eprintln!("mdgrid: {w}");
    }
    src.set_add_frontmatter(resolved.add_frontmatter);
    while !src.load(LOAD_BUDGET).done {}
    let (today, now) = print::today_now(|k| std::env::var(k).ok());
    // 見出しの名前(表示名か id)から列の id(開いたビューの列。無ければノートのキー)。
    let view = match &target.base {
        Some((b, _, idx)) => print::ViewDef::Base(b, idx.unwrap_or(0)),
        None => print::ViewDef::Default,
    };
    let table = print::table(src.as_ref(), view, today, now).ok();
    let cols: Vec<(String, String)> = table
        .as_ref()
        .map(|t| {
            t.columns
                .iter()
                .map(|c| (c.id.clone(), c.title.clone()))
                .collect()
        })
        .unwrap_or_default();
    // 書けない列の今の表の文字(--apply が捨てる直しを数える)。
    let mut shown_map: std::collections::HashMap<(String, String), String> =
        std::collections::HashMap::new();
    if let Some(t) = &table {
        for (cells, id) in t.rows.iter().zip(&t.row_ids) {
            for (c, cell) in t.columns.iter().zip(cells) {
                if c.id.starts_with("file.") || c.id.starts_with("formula.") {
                    shown_map.insert((id.0.clone(), c.id.clone()), print::plain(cell));
                }
            }
        }
    }
    // 表に無い file.* の文字の列は、ノートのファイルの属性から(名前の変更の直しも数える)。
    let shown = |r: &mdgrid::source::RowId, c: &str| {
        shown_map
            .get(&(r.0.clone(), c.to_string()))
            .cloned()
            .or_else(|| {
                let f = src.file(r)?;
                Some(match c {
                    "file.name" => f.name,
                    "file.basename" => f.basename,
                    "file.ext" => f.ext,
                    "file.path" => f.path,
                    "file.folder" => f.folder,
                    _ => return None,
                })
            })
    };
    // cli.apply-declared-columns: 表を作った人が置いた列(`.base` の `properties` と、どれかのビューの `order` の列。型か
    // 決まりを書いた列)は、今のビューに無くても、まだどのノートに値が無くても、見出しの名前でもキーでも当てる。
    let mut cols = cols;
    let mut keys = src.columns();
    if let Some((b, _, _)) = &target.base {
        for c in b.declared_columns() {
            if !cols.iter().any(|(id, _)| *id == c) {
                cols.push((c.clone(), b.column_title(&c)));
            }
        }
    }
    for k in resolved.types.keys().chain(resolved.rules.keys()) {
        if !keys.contains(k) {
            keys.push(k.clone());
        }
    }
    let ids = match apply::header_ids(&input.headers, &cols, &keys) {
        Ok(ids) => ids,
        Err(problems) => {
            for p in &problems {
                eprintln!("mdgrid: {p}");
            }
            return fail(Msg::ApplyProblems.text());
        }
    };
    // path は --with-path と同じ形(起動の引数のフォルダからの相対か絶対。後ろに行の位置の印があれば
    // `Source::locate` の印)。実体のパスと印で行を引く。
    let rows: std::collections::HashMap<String, mdgrid::source::RowId> = src
        .rows()
        .into_iter()
        .map(|r| {
            let (file, at) = src.locate(&r);
            (file.to_string_lossy().into_owned() + &at, r)
        })
        .collect();
    let find = |p: &str| find_note(paths, &rows, p);
    // 行の名前(保存の間も引けるよう、先に全部の行で作っておく)。
    let labels: std::collections::HashMap<mdgrid::source::RowId, String> = src
        .rows()
        .into_iter()
        .map(|r| (r.clone(), row_path(paths, src.as_ref(), &r)))
        .collect();
    let label = |r: &mdgrid::source::RowId| {
        labels
            .get(r)
            .cloned()
            .unwrap_or_else(|| pick_path(paths, Path::new(&r.0)))
    };
    // ai.then-on-write: `--apply` で直した列の `then` の値も、画面と同じに一緒にためる(`--propose` でも `--yes` でも)。
    let follow = |col: &str| {
        apply::follow_of(
            src.as_ref(),
            resolved.then.get(col),
            today,
            now.rem_euclid(86_400) / 60,
            &resolved.date_format,
        )
    };
    let mut plan = apply::plan(
        src.as_ref(),
        &input,
        &find,
        &ids,
        &shown,
        today,
        &resolved.date_format,
        &follow,
        &resolved.types,
    );
    let (diff, more, files) = apply::diff_text(&plan, src.as_ref(), &label);
    plan.problems.extend(more);
    if !plan.problems.is_empty() {
        for p in &plan.problems {
            eprintln!("mdgrid: {p}");
        }
        return fail(Msg::ApplyProblems.text());
    }
    if plan.ignored.0 > 0 {
        eprintln!(
            "mdgrid: {}",
            Msg::ApplyIgnored.fill(&[&plan.ignored.0, &plan.ignored.1.join(", ")])
        );
    }
    if files == 0 {
        eprintln!("mdgrid: {}", Msg::ApplyNoChanges.text());
        return ExitCode::SUCCESS;
    }
    // ai.propose-command: 設定 ai.write の列は書き、ほかは台帳の案にする。
    if let Some(note) = propose {
        let root = mdgrid::proposals::root_of(&paths[0]);
        let created = {
            let (today, now) = print::today_now(|k| std::env::var(k).ok());
            let secs = now.rem_euclid(86_400);
            format!(
                "{}T{:02}:{:02}",
                mdgrid::types::format_date(today),
                secs / 3600,
                secs % 3600 / 60
            )
        };
        let changes = apply::split_proposal(
            &mut plan,
            src.as_ref(),
            &resolved.ai_write,
            &resolved.then,
            &root,
        );
        let proposed: usize = changes.iter().map(|c| c.set.len()).sum();
        let written = plan.changes.count();
        let (saved, failed) = apply::save(&mut plan, src.as_mut(), &label);
        for s in &saved {
            println!("{s}");
        }
        for f in &failed {
            eprintln!("mdgrid: {f}");
        }
        for h in &plan.hints {
            eprintln!("mdgrid: {h}");
        }
        let file = if changes.is_empty() {
            String::new()
        } else {
            match mdgrid::proposals::write(&root, note, &created, &changes) {
                Ok(p) => p.display().to_string(),
                Err(e) => return fail(&Msg::ProposeFailed.fill(&[&e])),
            }
        };
        println!("{}", Msg::ProposeDone.fill(&[&written, &proposed, &file]));
        return if failed.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::from(1)
        };
    }
    if !yes {
        print!("{diff}");
        eprintln!("mdgrid: {}", Msg::ApplyDryRun.fill(&[&files]));
        return ExitCode::SUCCESS;
    }
    let (saved, failed) = apply::save(&mut plan, src.as_mut(), &label);
    for s in &saved {
        println!("{s}");
    }
    for f in &failed {
        eprintln!("mdgrid: {f}");
    }
    for h in &plan.hints {
        eprintln!("mdgrid: {h}");
    }
    if failed.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

/// 画面の書き先。ふだんは標準出力、`--pick`(OUT-3)は結果を標準出力に出すので端末(`/dev/tty`)。
/// キーの読み取りと raw は crossterm が標準入力(端末でなければ `/dev/tty`)で行うので、書き先だけを分ける。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Stdout,
    Tty,
}

impl Screen {
    /// 書き先を開く。`/dev/tty` は描画のたびの小さな書き込みをまとめる(execute! と ratatui が flush する)。
    fn writer(self) -> io::Result<Box<dyn Write + Send>> {
        Ok(match self {
            Screen::Stdout => Box::new(io::stdout()),
            Screen::Tty => Box::new(io::BufWriter::new(
                std::fs::OpenOptions::new().write(true).open("/dev/tty")?,
            )),
        })
    }
}

/// `--pick` で画面を出せるか(SR-10): 端末(`/dev/tty`)が開けなければ理由を返す。
fn check_dev_tty() -> Result<(), String> {
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/tty")
        .map(|_| ())
        .map_err(|e| Msg::NoDevTty.fill(&[&e]))
}

/// screen.vim-mode-shown: vim モードでカーソルの形を変えたか(変えたときだけ、戻すときに端末の既定の形に戻す)。
static CURSOR_SHAPED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// カーソルの形を端末に送る(vim モードの入力の欄の挿入は棒、ノーマルは四角)。
fn set_cursor_shape(out: &mut impl Write, shape: ui::vim::CursorShape) -> io::Result<()> {
    use ui::vim::CursorShape;
    CURSOR_SHAPED.store(true, std::sync::atomic::Ordering::SeqCst);
    let style = match shape {
        CursorShape::Default => cursor::SetCursorStyle::DefaultUserShape,
        CursorShape::Bar => cursor::SetCursorStyle::SteadyBar,
        CursorShape::Block => cursor::SetCursorStyle::SteadyBlock,
    };
    execute!(out, style)
}

/// 端末を戻す(通常の終わりとパニックの両方から呼ぶ)。
fn restore(screen: Screen) {
    let _ = terminal::disable_raw_mode();
    let Ok(mut out) = screen.writer() else {
        return;
    };
    if CURSOR_SHAPED.load(std::sync::atomic::Ordering::SeqCst) {
        let _ = execute!(out, cursor::SetCursorStyle::DefaultUserShape);
    }
    let _ = out.write_all(b"\x1b[?2004l\x1b[?1006l\x1b[?1002l");
    let _ = execute!(
        out,
        EndSynchronizedUpdate,
        LeaveAlternateScreen,
        cursor::Show
    );
}

/// `editor` はノートを開くエディタ(SR-8。`config::resolve_editor` で決めたもの)。`screen` は画面の書き先。
/// `tick` は、イベントをさばくたびに今の画面を渡す(resume.herdr-follow・resume.last-screen-save)。
fn run(app: &mut App, editor: &str, screen: Screen, tick: &mut dyn FnMut(&App)) -> io::Result<()> {
    // NV-23: 余白の端数を描くのに端末の地の色が要るときだけ、画面を出す前に端末に問い合わせる(短く待つ)。
    // 答えはプロセスで1回だけ問い合わせて覚える(表を開き直しても問い合わせない)。色を使わない設定では
    // 問い合わせない(明暗の問い合わせ `prof.probe` を置かない設定と同じ)。
    if app.prof.probe.is_some() && ui::bands::wants_term_bg(app) {
        app.term_bg = ui::termbg::color_once(std::time::Duration::from_millis(200));
    }
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore(screen);
        hook(info);
    }));
    terminal::enable_raw_mode()?;
    // ここから先は、`?` で抜けても Drop で端末を戻す(パニックのフックと二重に戻しても害は無い)。
    let _guard = Restore(screen);
    enter(screen)?;
    event_loop(app, editor, screen, tick)
}

/// 画面の準備(raw・代替画面・マウス)。起動と $EDITOR から戻ったときに呼ぶ。
fn enter(screen: Screen) -> io::Result<()> {
    terminal::enable_raw_mode()?;
    let mut out = screen.writer()?;
    execute!(out, EnterAlternateScreen, cursor::Hide)?;
    // マウス: ボタンイベントの追跡と SGR(docs/design.md)。
    out.write_all(b"\x1b[?1002h\x1b[?1006h")?;
    // output.paste: 貼り付けの文字を、キーの並びでなく1つのまとまりで受ける(bracketed paste)。
    out.write_all(b"\x1b[?2004h")?;
    out.flush()
}

/// 抜けるときに端末を戻すガード。
struct Restore(Screen);

impl Drop for Restore {
    fn drop(&mut self) {
        restore(self.0);
    }
}

/// workspace.switch-screen: 表を移っても続ける画面。始めに1回だけ raw と代替画面にし、終わり(Drop)で戻す。
/// `run` と違い、表ごとの `event_loop` のあいだで端末を戻さない。
struct Session {
    restore: Restore,
}

impl Session {
    fn start(screen: Screen) -> io::Result<Session> {
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            restore(screen);
            hook(info);
        }));
        terminal::enable_raw_mode()?;
        // ここから先は、`?` で抜けても Drop で端末を戻す。
        let restore_guard = Restore(screen);
        enter(screen)?;
        Ok(Session {
            restore: restore_guard,
        })
    }

    fn run(&mut self, app: &mut App, editor: &str, tick: &mut dyn FnMut(&App)) -> io::Result<()> {
        let screen = self.restore.0;
        // NV-23: `run` と同じ。答えはプロセスで1回だけ問い合わせて覚える。
        if app.prof.probe.is_some() && ui::bands::wants_term_bg(app) {
            app.term_bg = ui::termbg::color_once(std::time::Duration::from_millis(200));
        }
        event_loop(app, editor, screen, tick)
    }
}

type Term = Terminal<CrosstermBackend<Box<dyn Write + Send>>>;

/// 画面を消して次の描画で全部描き直す。`Terminal::clear` はカーソルの位置を標準出力で問い合わせる
/// (crossterm の `cursor::position`)ので、`/dev/tty` に描くときは問い合わせない `resize` で消す。
fn clear_screen(term: &mut Term, screen: Screen) -> io::Result<()> {
    match screen {
        Screen::Stdout => term.clear(),
        Screen::Tty => {
            let size = term.size()?;
            term.resize(ratatui::layout::Rect::new(0, 0, size.width, size.height))
        }
    }
}

fn event_loop(
    app: &mut App,
    editor: &str,
    screen: Screen,
    tick: &mut dyn FnMut(&App),
) -> io::Result<()> {
    let mut term = Terminal::new(CrosstermBackend::new(screen.writer()?))?;
    clear_screen(&mut term, screen)?;
    let mut last_poll = Instant::now();
    // screen.vim-mode-shown: 送ったカーソルの形(vim モードでなければ変えない)。
    let mut shape = ui::vim::CursorShape::Default;
    loop {
        tick(app);
        // notice.background: 裏の糸で数えた通知の欄の数を拾う。
        app.notice_poll();
        // notify.while-open: 裏の糸で確かめた知らせの結果を拾い、時が来ていれば確かめ始める。
        app.notify_poll();
        // routine.screen-offer: 開いたときと日付が変わったときに、来ているルーチンの回を裏で確かめる。
        app.routine_poll();
        // navigation.across-progress: 横断の検索で読み終えた表の結果を拾う。
        app.across_poll();
        if !app.loaded() {
            app.load_step(LOAD_BUDGET);
        } else if last_poll.elapsed() >= app.poll_interval() {
            app.poll();
            last_poll = Instant::now();
        }
        let size = term.size()?;
        app.resize(size.width, size.height);
        execute!(term.backend_mut(), BeginSynchronizedUpdate)?;
        let done = term.draw(|f| ui::draw_screen(f, app))?;
        // cell-view.url-full-target: 切って見せた URL の字を、全体の URL を行き先にして書き直す。
        let links = ui::hyperlink::linked(app, done.buffer, ui::screen_area(done.area));
        ui::hyperlink::write(term.backend_mut(), &links)?;
        execute!(term.backend_mut(), EndSynchronizedUpdate)?;
        // notify.terminal: 端末の通知の合図は、描いたあとに送る(描く途中の出力に混ぜない)。
        let bytes = app.notify_take_term();
        if !bytes.is_empty() {
            term.backend_mut().write_all(&bytes)?;
            term.backend_mut().flush()?;
        }
        if app.cursor_shape() != shape {
            shape = app.cursor_shape();
            set_cursor_shape(term.backend_mut(), shape)?;
        }

        let wait = if app.loaded() {
            let w = app.poll_interval().saturating_sub(last_poll.elapsed());
            // navigation.across-progress: 横断の検索で読んでいる間は、結果と進みをすぐ出すよう短く待つ。
            if app.across_busy() {
                w.min(Duration::from_millis(50))
            } else {
                w
            }
        } else {
            Duration::ZERO
        };
        // たまったイベントを全部さばいてから1回だけ描く。
        if event::poll(wait)? {
            handle(app, event::read()?);
            while event::poll(Duration::ZERO)? {
                handle(app, event::read()?);
            }
        }
        if app.wants_editor() {
            // SR-8: 端末を戻してからエディタを起動し、戻ったら画面を作り直す。
            app.open_editor(editor, &mut |leave| {
                if leave {
                    restore(screen);
                    Ok(())
                } else {
                    enter(screen)?;
                    clear_screen(&mut term, screen)
                }
            });
        }
        if app.quit {
            tick(app);
            return Ok(());
        }
    }
}

fn handle(app: &mut App, ev: Event) {
    match ev {
        Event::Key(k) => app.key(k),
        // output.paste: 端末の貼り付け。
        Event::Paste(s) => app.paste(&s),
        // マウスは App の側でキーと同じ意図に直す(CE-1 の入力の外のクリック・SR-6)。
        Event::Mouse(m) => match m.kind {
            // SR-6: shift を押したホイールは、表では横のホイールと同じ(横を送らない端末とマウスのため)。
            MouseEventKind::ScrollDown if m.modifiers.contains(KeyModifiers::SHIFT) => {
                app.shift_wheel(true);
            }
            MouseEventKind::ScrollUp if m.modifiers.contains(KeyModifiers::SHIFT) => {
                app.shift_wheel(false);
            }
            MouseEventKind::ScrollDown => app.wheel(true),
            MouseEventKind::ScrollUp => app.wheel(false),
            // SR-6: 横のホイール(トラックパッドの横のスワイプ)。
            MouseEventKind::ScrollRight => app.hwheel(true),
            MouseEventKind::ScrollLeft => app.hwheel(false),
            MouseEventKind::Down(MouseButton::Left) => app.click(m.column, m.row),
            // SR-24: セルの右クリックでそのセルを選び、その場の操作の一覧を開く。
            MouseEventKind::Down(MouseButton::Right) => app.right_click(m.column, m.row),
            // SR-3: 列の見出しの境界のドラッグで幅を変える。
            MouseEventKind::Drag(MouseButton::Left) => app.drag(m.column),
            MouseEventKind::Up(MouseButton::Left) => app.release(),
            _ => {}
        },
        _ => {}
    }
}

#[cfg(test)]
#[path = "test_main.rs"]
mod tests;
