---
name: bug-hunt
description: ibisOffice のバグを探して再現する。テスト・clippy の追加 lint・miri・往復（読み→保存→読み）テスト・ヘッドレス書き出しでの差分を使い、再現するテストを付けて報告または修正する。「バグを探して」「不具合調査」「この挙動がおかしい」と言われたとき、または特定 crate の正しさを点検するときに使う。
---

# ibisOffice バグ探し

引数で crate・機能・症状が指定されたらそこから。無ければ 1→2→3 の順に、1 つの crate を対象にする。

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

## 1. 既存のテストと lint を通す（壊れているものを先に知る）
```sh
cargo nextest run -p <crate> --no-fail-fast
cargo clippy -p <crate> --all-targets -- -W clippy::unwrap_used -W clippy::indexing_slicing \
  -W clippy::arithmetic_side_effects -W clippy::cast_possible_truncation -W clippy::cast_sign_loss \
  -W clippy::float_cmp -W clippy::large_stack_arrays
```
- 追加 lint は **候補探し用**。警告そのものを大量に直すコミットはしない（既存スタイルを尊重）。
  入力由来の値が関わる箇所だけ拾って、実際に起こるかを確かめる。
- `crates/ibis-office-app/tests/*_rule.rs` はコード規約のテスト（時刻 API、ライセンスヘッダー等）。失敗したら規約違反を疑う。
- GUI まわりは `cargo test -p ibis-office-app --test scenarios`（scenario ドライバ）。

## 2. 未定義動作（unsafe を持つ純粋な crate）
```sh
cargo +nightly miri test -p ibis-calc        # ibis-office-base なども。FFI/GPU を呼ぶ crate は miri では動かない
```
miri が対応しない関数で止まったら、そのテストだけ `#[cfg_attr(miri, ignore)]` を検討する前にユーザーに確認する。

## 3. 性質で探す
- **往復**: `read(bytes) → write → read` で意味が変わらないか。比較は `ibis_ooxml::canon::diff_packages(a, b, &[])`（意味での比較）。
  `test/fixtures/` と `test/benchmark/` のファイルで回す。差分が出たらどの要素が落ちた/変わったかを特定。
- **描画の差分**: `cargo run --release -p ibis-office-app --bin ibisOffice -- --export png --out-dir <dir> <file>` を修正前後で取り、
  `ibis-imgdiff`（PNG の差分領域を TSV で出す crate）で比べる。
- **境界値**: 空ファイル・0 行/0 ページ・最大行（1,048,576 行の CSV は `scripts/benchmark-data/gen_csv.py`）・巨大な数値・
  日付のシリアル値の境界（1900 年うるう年バグ、1904 システム）・全角/サロゲートペア/結合文字・右から左の文字。
- **数式**（ibis-calc）: Excel の仕様と比べる。浮動小数点の丸め、空セルと 0 と "" の違い、エラー値の伝播、配列の大きさの不一致。
- **並行性**: `Mutex` の取り方の順序、`RefCell` の二重 borrow（GPUI の entity update の入れ子）を grep: `rg -n "borrow_mut\(\)|\.lock\(\)" crates/<crate>/src`

## 4. 報告と修正
- **再現できないものは報告しない**。再現手順（コマンドと入力ファイル）か、失敗するテストを必ず付ける。
- 修正するとき: 失敗するテストを先に追加 → 失敗を確認 → 最小の修正 → `cargo nextest run -p <crate>` と `cargo clippy -p <crate>` を通す。
  影響が他 crate に及ぶ変更なら `cargo check --workspace --all-targets` も。
- 報告の形: 症状 / 原因 `path:line` / 再現 / 修正案（または修正済みの差分） / 確かめた範囲。
- セキュリティに関わるもの（入力ファイルで落ちる・固まる、を含む）は `/security-audit` の公開しないルールに従う。
