# rubicon 0.2.0 の実出力

受け入れ試験と `examples/` が使う `rubicon gate spec.md --format json` の標準出力。手で編集していない。`duration_ms` などの値は採取したときのもの。

すべて [`spec/spec.md`](spec/spec.md)（CSV 出力方式の判定表）を一時ディレクトリにコピーし、実装として `export.sh` を置いて実行した。

| ファイル | 実装と環境 | 終了コード |
|---|---|---|
| `before-fix.json` | `spec/before.sh`（1,000件をキューに送る旧実装）、Git 管理外 | 1 |
| `after-fix.json` | `spec/after.sh`、Git 管理外 | 0 |
| `missing-implementation.json` | `export.sh` を置かない | 1 |
| `all-pass.json` | `spec/after.sh`。一度 gate を走らせて `spec.meta` を作り、`spec.meta` と `spec.md` の SHA-256 を `meta.lock` に書いてコミットした後に再実行 | 0 |
| `protected-files-changed.json` | `all-pass` の作業ツリーで `spec.md` の末尾に空行を足す | 1 |
| `exit-2-conflicting-table.json` | 判定表の2行目を `1000〜1001` にして行を重ねた仕様 | 2 |

`meta.lock` の形式は `sha256sum` と同じ（`<hash>  <path>`）。

```sh
shasum -a 256 spec.meta spec.md > meta.lock
```
