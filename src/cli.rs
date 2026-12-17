//! Command line: arguments, input files, exit codes (README, docs/contract.md).

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::context::Context;
use crate::evaluate::evaluate;
use crate::input::{read_file, ReadError, CONFIG_LIMIT};
use crate::policy::Policy;
use crate::{json, render};

pub const USAGE_ERROR: u8 = 2;

const HELP: &str = "\
pr-verification-report　承認済みの検査一覧と実行記録を突き合わせ、PRの検証状況を報告する

使い方:
  pr-verification-report --policy <FILE> --context <FILE> --results <DIR> [--format markdown|json]

引数:
  --policy <FILE>    承認済みの検査一覧（policy.json）
  --context <FILE>   比較の基準（context.json）: 対象SHA・実行ID・一覧の版・AIの申告
  --results <DIR>    実行記録のディレクトリ。入手先ごとに <source-id>.json を置く
  --format <FORMAT>  markdown（既定）または json。標準出力にレポートを1件だけ出す
  -h, --help         このヘルプを表示する
  -V, --version      版を表示する

終了コード:
  0  人のレビューへ   必須がすべて確認済みで、不一致なし
  1  差し戻し         採用できた記録に不一致が1件以上
  3  保留             不一致はないが、必須に未確認が1件以上
  2  入力エラー       引数・一覧・基準の不正。レポートは出さない

このツールは入力ファイルを読んで集計するだけで、検査の実行、AIの呼び出し、
外部への送信、PRへの投稿は行いません。
";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Markdown,
    Json,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Help,
    Version,
    Run { policy: PathBuf, context: PathBuf, results: PathBuf, format: Format },
}

/// Parse arguments (without the program name).
pub fn parse_args(args: impl IntoIterator<Item = OsString>) -> Result<Command, String> {
    let args: Vec<OsString> = args.into_iter().collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        return Ok(Command::Help);
    }
    if args.iter().any(|a| a == "-V" || a == "--version") {
        return Ok(Command::Version);
    }

    let (mut policy, mut context, mut results, mut format) = (None, None, None, None);
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        let text = arg.to_str().ok_or("引数をUTF-8として読めません")?.to_string();
        let (name, inline) = match text.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n.to_string(), Some(OsString::from(v))),
            _ => (text, None),
        };
        let slot = match name.as_str() {
            "--policy" => &mut policy,
            "--context" => &mut context,
            "--results" => &mut results,
            "--format" => &mut format,
            n if n.starts_with('-') => return Err(format!("未知のオプションです: {}", safe_flag(n))),
            _ => return Err("余分な引数があります".into()),
        };
        if slot.is_some() {
            return Err(format!("{name} が2回指定されています"));
        }
        let value = match inline {
            Some(v) => v,
            None => it.next().ok_or_else(|| format!("{name} の値がありません"))?,
        };
        if value.is_empty() {
            return Err(format!("{name} の値が空です"));
        }
        *slot = Some(value);
    }

    let format = match format.as_ref().map(|f| f.to_str()) {
        None | Some(Some("markdown")) => Format::Markdown,
        Some(Some("json")) => Format::Json,
        Some(_) => return Err("--format は markdown か json です".into()),
    };
    let need = |v: Option<OsString>, name: &str| v.map(PathBuf::from).ok_or_else(|| format!("{name} は必須です"));
    Ok(Command::Run {
        policy: need(policy, "--policy")?,
        context: need(context, "--context")?,
        results: need(results, "--results")?,
        format,
    })
}

/// Name an unknown flag only if it looks like one.
fn safe_flag(s: &str) -> String {
    if s.len() <= 32 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        s.to_string()
    } else {
        "（表示しません）".to_string()
    }
}

/// The report and the exit code, or a short reason for exit code 2.
pub fn run(policy: &Path, context: &Path, results: &Path, format: Format) -> Result<(String, u8), String> {
    let policy_value = load_config(policy, "--policy")?;
    let policy = Policy::from_value(&policy_value).map_err(|e| format!("--policy: {e}"))?;
    let context_value = load_config(context, "--context")?;
    let context = Context::from_value(&context_value).map_err(|e| format!("--context: {e}"))?;
    if context.revision != policy.revision {
        return Err("--context: revision が検査一覧の revision と一致しません".into());
    }

    let results_dir = match std::fs::metadata(results) {
        Ok(m) if m.is_dir() => Some(results),
        Ok(_) => return Err("--results: ディレクトリではありません".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => return Err("--results: ディレクトリを読み込めません".into()),
    };

    let report = evaluate(&policy, &context, results_dir);
    let text = match format {
        Format::Markdown => render::markdown(&report),
        Format::Json => render::json(&report),
    };
    Ok((text, report.decision.exit_code()))
}

fn load_config(path: &Path, flag: &str) -> Result<serde_json::Value, String> {
    let bytes = read_file(path, CONFIG_LIMIT, true).map_err(|e| match e {
        ReadError::TooLarge => format!("{flag}: サイズの上限（1 MiB）を超えています"),
        other => format!("{flag}: {}", other.describe()),
    })?;
    json::parse(&bytes).map_err(|e| format!("{flag}: {e}"))
}

/// Entry point used by `main`. Returns the process exit code.
pub fn main(args: impl IntoIterator<Item = OsString>) -> u8 {
    let command = match parse_args(args) {
        Ok(c) => c,
        Err(msg) => return fail(&format!("{msg}\n使い方は --help を参照してください。")),
    };
    let (text, code) = match command {
        Command::Help => (HELP.to_string(), 0),
        Command::Version => (format!("pr-verification-report {}\n", env!("CARGO_PKG_VERSION")), 0),
        Command::Run { policy, context, results, format } => match run(&policy, &context, &results, format) {
            Ok(r) => r,
            Err(msg) => return fail(&msg),
        },
    };
    let mut stdout = std::io::stdout().lock();
    if stdout.write_all(text.as_bytes()).and_then(|_| stdout.flush()).is_err() {
        return fail("標準出力に書き込めません");
    }
    code
}

fn fail(msg: &str) -> u8 {
    let _ = writeln!(std::io::stderr(), "pr-verification-report: {msg}");
    USAGE_ERROR
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Command, String> {
        parse_args(args.iter().map(OsString::from))
    }

    #[test]
    fn help_and_version_need_no_inputs() {
        assert_eq!(parse(&["--help"]), Ok(Command::Help));
        assert_eq!(parse(&["--policy", "p", "-V"]), Ok(Command::Version));
    }

    #[test]
    fn accepts_both_spellings_and_defaults_to_markdown() {
        let c = parse(&["--policy=p.json", "--context", "c.json", "--results", "r"]).unwrap();
        assert_eq!(
            c,
            Command::Run {
                policy: "p.json".into(),
                context: "c.json".into(),
                results: "r".into(),
                format: Format::Markdown
            }
        );
    }

    #[test]
    fn rejects_bad_arguments() {
        assert!(parse(&["--policy", "p", "--context", "c"]).unwrap_err().contains("--results"));
        assert!(parse(&["--policy", "p", "--policy", "q"]).unwrap_err().contains("2回"));
        assert!(parse(&["--format", "html", "--policy", "p", "--context", "c", "--results", "r"]).is_err());
        assert!(parse(&["--polcy", "p"]).unwrap_err().contains("--polcy"));
        assert!(parse(&["--policy"]).unwrap_err().contains("値がありません"));
        assert!(parse(&["stray"]).is_err());
    }
}
