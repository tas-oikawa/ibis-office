# ibisOffice — Claude Code 作業メモ

このフォーク（origin = tas-oikawa/ibis-office, upstream = ibisjp/ibis-office）での主な作業は
**脆弱性の検査・バグの発見・パフォーマンス改善**。専用スキル：
`/security-audit` `/fuzz` `/bug-hunt` `/perf-profile`（`.claude/skills/`）。

## 構成
- Rust workspace（edition 2024, stable）。GPUI のフォークは `forks/` の git submodule（workspace には入れず `[patch.crates-io]`）。
  クローン直後は `git submodule update --init --recursive`。
- 信頼できない入力を受けるパーサ（攻撃面の中心）:
  - `crates/ibis-formats` … `read(&[u8])`（pptx/docx/xlsx/旧バイナリ/暗号化の判定と読み込み）、`decrypt`
  - `crates/ibis-ooxml` … ZIP・XML ツリー・CFB（`cfb::stream`）・暗号化・署名（`signature/x509.rs`）
  - `crates/ibis-odf` `ibis-jtd` `ibis-pdf` `ibis-xps` `ibis-ofd` `ibis-xdw-read` `ibis-emf` `ibis-eot` `j2k-rs`
  - `crates/ibis-calc`（数式）・`ibis-m-lang`（Power Query M インタプリタ）… 文書内の式を評価する
- その他の外部境界: `crates/ibis-mcp`（stdio / `--http` 127.0.0.1、許可フォルダー・Origin 検査）、
  `crates/ibis-office-updater`（ダウンロードしたものでアプリを置き換える）、`www/`（Web 版の TS ホスト）。
- `unsafe` が多いのは `ibis-office-shell` `ibis-office-render` `ibis-office-app` `ibis-office-base` と `tools/ibis-bench`。

## コマンド（Git Bash。PATH に `~/.cargo/bin` が無ければ `export PATH="$HOME/.cargo/bin:$PATH"`）
- 型チェック: `cargo check --workspace --exclude ibis-appimage`（`--all-targets` の既知の失敗は下の節）
- テスト: `cargo nextest run -p <crate>`（全体は重い。まず対象の crate だけ）／`cargo test -p <crate>`
- Lint: `cargo clippy -p <crate> --all-targets`（`clippy.toml` で `Instant::now`/`SystemTime::now` 禁止 — 各 crate の `clock` を使う）
- 依存の監査: `cargo deny check`（licenses と advisories。ignore は `deny.toml` に理由つきで）、`cargo audit`
- Web: `npm ci`（`.npmrc` で install スクリプト無効・14 日未満の版は取らない）、`npm run build:ts`、`npm audit`
- ヘッドレス書き出し（再現・性能測定に使う）: `cargo run --release -p ibis-office-app --bin ibisOffice -- --export pdf --out-dir <dir> <FILE>`
  （オプションは `docs/cli-options.md`）
- 配布と同じ最適化での計測は `source scripts/dist-profile.sh` してから build（LTO・incremental を切る）。

## 公開リポジトリで欠けているもの（既知の失敗。環境の問題ではない）
上流の非公開フォルダー `test/editing/` `tasks/` `publish/` `test/corpus-report/` などは公開版に入っていない。そのため:
- コンパイルできない: `ibis-doc-model` の lib test、`ibis-formats` の test `xlsx_edit`、`ibis-office-shell`/`-docx`/`-xlsx` の lib test、
  `scenarios` feature（`--workspace --all-targets` だと ibis-office-app の dev-dependency 経由で有効になり、docx/xlsx の lib も落ちる）。
- 実行時に失敗: `ibis-calc::function_audit`、`ibis-mcp` の http/cli/protocol、`ibis-ooxml` の signature/office_encrypted/standard_encryption など
  （2026-12-02 時点で 8 crate 421 件中 25 件。すべて fixture の読み込みで panic）。
- `ibis-appimage` は Linux 専用（Windows ではコンパイル不可）。
→ ワークスペース全体の確認は `cargo check --workspace --exclude ibis-appimage`（lib/bin のみ）。テストは crate 単位で、
  失敗が fixture 欠落かどうかを先に見分ける。MCP 境界・署名・暗号化を検査するときは、必要な fixture を自分で作る（scratchpad か `test/private/`）。

## 守ること
- **見つけた脆弱性を公開の issue / PR / コミットメッセージに書かない。** 開示は `docs/SECURITY.md` の非公開窓口。
  PoC ファイルは scratchpad か `test/private/`（gitignore 済み）に置き、リポジトリにコミットしない。
- 依存を足すときは `deny.toml` のライセンス方針（コピーレフト不可）を守る。`cargo deny check licenses` で確認。
- 新しいソースファイルにはライセンスヘッダーが要る（`crates/ibis-office-app/tests/license_header.rs` が検査）。
  既存ファイルの先頭 3 行に倣う。
- wasm でも動く crate では時刻・スレッド・ファイル API の使い方に注意（`clock_rule.rs` などのルールテストあり）。
- 修正には、再現するテスト（失敗→成功）を同じ crate の `tests/` か `#[cfg(test)]` に付ける。
- 性能改善は必ず before/after を同条件で計測し、数値を示す（推測で「速くなった」と言わない）。
- コミットは英語・1 行目に要点（既存の履歴に倣う）。push / PR はユーザーに言われたときだけ。
