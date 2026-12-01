---
name: security-audit
description: ibisOffice の脆弱性検査。信頼できない文書ファイル（docx/xlsx/pptx/odf/jtd/pdf/xps/ofd/xdw/emf/eot/j2k）を読むパーサ、MCP サーバー、アップデーター、Web 版の攻撃面を、依存監査・静的な読み込み・再現テストで調べる。「脆弱性」「セキュリティ」「攻撃面」「監査」と言われたとき、または特定の crate / ファイルの安全性を問われたときに使う。
---

# ibisOffice セキュリティ監査

引数で crate・ファイル・観点が指定されたらそこに絞る。無ければ「1. 依存監査」→「2. 攻撃面の優先順」の順に進め、
1 回の実行では 1〜2 個の crate を深く見る（浅く全部より、深く一部）。

## 0. 前提
- PATH: `export PATH="$HOME/.cargo/bin:$PATH"`
- **発見内容を公開の場所（GitHub issue / PR / コミットメッセージ / 公開 artifact）に書かない。** `docs/SECURITY.md` の非公開窓口で開示する。
- PoC は `test/private/`（gitignore 済み）か scratchpad に置く。

## 1. 依存の監査（毎回最初に、数分）
```sh
cargo deny check advisories bans sources licenses
cargo audit
npm audit
```
- `deny.toml` の `ignore` は理由とともに残っている。その理由（例: RUSTSEC-2026-0387 は署名の「検証」だけ）がまだ成り立つかを確かめる。
- 新しい advisory は、その関数が実際に到達可能かをコードで確かめてから重大度を付ける。

## 2. 攻撃面（優先順）
脅威モデル: 攻撃者は **文書ファイル 1 個** を渡せる（メール添付・Web 版でのアップロード・MCP 経由の AI 操作）。
`docs/SECURITY.md` の対象: 任意コード実行、メモリ破壊、アプリ外のファイルの読み書き、**強制終了させるファイル（panic・無限ループ・メモリ枯渇も対象）**、Web 版で他サイト/他利用者に影響するもの。

| 優先 | 場所 | 見る観点 |
|---|---|---|
| 1 | `crates/ibis-ooxml`（zip, xml, cfb, encryption, signature） | zip bomb（展開後サイズ・個数の上限）、パーツ名の `..`/絶対パス、XML の深い入れ子（再帰でのスタック溢れ）、エンティティ展開、CFB のセクタ連鎖のループ・範囲外、暗号化ヘッダーの長さフィールド、spinCount の上限（CPU DoS）、X.509 DER の長さ |
| 2 | `crates/ibis-formats` `read()` とその下 | 関係（rels）の Target による外部参照・ファイルパス、OLE/外部リンク/マクロを**実行しない**こと、巨大な行・列番号や画像サイズからの確保（`Vec::with_capacity(n)` に未検証の n）、旧バイナリ（xls/ppt/doc）のレコード長 |
| 3 | `j2k-rs` `ibis-emf` `ibis-eot` `ibis-jtd` `ibis-xdw-read` `ibis-pdf` `ibis-xps` `ibis-ofd` `ibis-odf` | 自前のバイナリデコーダ: 整数オーバーフロー（`as usize`、`*`、`<<`）、スライスの範囲外 index、幅×高さ×チャンネルの乗算、MTX/LZ 系の展開サイズ、PDF の xref/オブジェクト参照の循環、ストリームの Filter 連鎖 |
| 4 | `ibis-calc` `ibis-m-lang` | 文書内の式の評価: 再帰の深さ、巨大配列（`SEQUENCE(1e9)` 等）、循環参照、M 言語の遅延評価の無限ループ、ファイル/ネットワークアクセスする関数の有無 |
| 5 | `ibis-mcp` `ibis-doc-service` | 許可フォルダー外へのアクセス（`..`、シンボリックリンク、ジャンクション、`\\?\`、8.3 短縮名、大文字小文字、ADS `file.docx:stream`）、`--http` の Host/Origin 検査（DNS rebinding）、read-only モードの抜け、limits の効き |
| 6 | `ibis-office-updater` | ダウンロードの検証（署名/ハッシュ）が置き換え前に必ず行われるか、TOCTOU、置き換え先パスの決め方、ロールバック |
| 7 | `www/*.ts` | `postMessage` の origin 検査、HTML 書き出し（`--export html`）のエスケープ漏れ、文書由来の URL（`javascript:`）の扱い |
| 8 | `unsafe`（shell/render/app/base） | `grep -rn "unsafe" crates/<crate>/src` で一覧 → 各ブロックの前提（長さ・整列・生存期間・FFI の戻り値）を確認 |

## 3. 調べ方
1. 入口から下へ読む。`&[u8]` を受ける関数（`grep -n "pub fn .*&\[u8\]" crates/<crate>/src -r`）を起点に、長さ・個数・オフセットがファイル由来の値を追う。
2. 危険パターンの grep（候補探しであって結論ではない）:
   ```sh
   rg -n "with_capacity\(|vec!\[.*; *[a-z_]+\]|\.resize\(" crates/<crate>/src     # 未検証サイズでの確保
   rg -n "\[[a-z_]+ *(\+|\.\.)[^\]]*\]" crates/<crate>/src                       # 計算したインデックス
   rg -n " as (usize|u32|i32)|<<|wrapping_|unchecked" crates/<crate>/src
   rg -n "\.unwrap\(\)|\.expect\(|unreachable!|panic!" crates/<crate>/src         # 入力由来なら DoS
   rg -n "fn .*\(.*\) .*\{" -A3 crates/<crate>/src | rg "self\.parse|recurse"       # 再帰
   rg -n "Command::new|std::process|ShellExecute|open::that|std::fs::(write|remove|rename)" crates
   ```
3. 疑いを見つけたら **再現してから報告**: 最小の入力をコードで作る（既存の fixture を zip で開いて 1 箇所だけ変える等）→
   `#[test]` で panic / 過大確保 / タイムアウトを確かめる。確保量はテストで `catch_unwind` と時間計測、または `--export` を `timeout` 付きで実行。
4. 量産的に探すなら `/fuzz` スキルへ。

## 4. 報告の形（会話内か、非公開のファイルに）
各発見について:
- 重大度（Critical: コード実行/メモリ破壊・High: アプリ外ファイルアクセス/MCP の境界抜け・Medium: 1 ファイルで落ちる/固まる/メモリ枯渇・Low: その他）
- 場所 `path:line`、到達経路（どのファイル形式のどの要素から）、再現手順と PoC の置き場所、修正案
- 確かめたが問題なかった観点も短く列挙する（次回の重複を避ける）

修正するときは、再現テストを先に追加して失敗を確認 → 修正 → 成功を確認。上限値は既存の定数・limits の流儀に合わせる。
