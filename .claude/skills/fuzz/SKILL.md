---
name: fuzz
description: ibisOffice のファイルパーサを cargo-fuzz（libFuzzer）でファジングする。ハーネスの作成・コーパスの用意・実行・クラッシュの最小化と原因調査まで。「ファズ」「fuzz」「クラッシュするファイルを探す」と言われたとき、または security-audit で量産的に探すべきパーサが見つかったときに使う。
---

# ibisOffice ファジング

## セットアップ（初回だけ）
ファズ用 crate はリポジトリ直下の `fuzz/`（`cargo fuzz init` が作る。独自の `[workspace]` を持つので本体の workspace とは別）。
```sh
export PATH="$HOME/.cargo/bin:$PATH"
cargo fuzz init --fuzz-dir fuzz          # 既にあれば不要
echo -e "/fuzz/target\n/fuzz/corpus\n/fuzz/artifacts\n/fuzz/coverage" >> .gitignore   # 未追加なら
```
`fuzz/Cargo.toml` の `[dependencies]` に対象を path で足す（例: `ibis-formats = { path = "../crates/ibis-formats" }`）。
本体の `[patch.crates-io]`（GPUI フォーク）は fuzz workspace には効かないので、**GPUI に依存しない crate だけ**を対象にする
（ibis-formats, ibis-ooxml, ibis-odf, ibis-jtd, ibis-pdf, ibis-xps, ibis-ofd, ibis-xdw-read, ibis-emf, ibis-eot, j2k-rs, ibis-calc, ibis-m-lang）。
依存の解決で GPUI が出てきたら `cargo tree -p <crate> -i gpui-pre` で経路を確かめる。

ハーネスの先頭にもライセンスの 3 行を付ける（`crates/*/src/*.rs` の先頭に倣う）。

## ターゲット候補（入口関数）
| ターゲット名 | 呼ぶもの |
|---|---|
| `formats_read` | `ibis_formats::read(data)`（pptx/docx/xlsx/旧バイナリを判定して読む。最優先） |
| `ooxml_cfb` | `ibis_ooxml::cfb::directory(data)` と `cfb::stream(data, "WordDocument")` |
| `ooxml_decrypt` | `ibis_ooxml::encryption::decrypt(data, "pw")`（spinCount の CPU DoS に注意: `-timeout` で検出） |
| `x509` | `ibis_ooxml::signature::x509::parse_certificate(data)` |
| `odf_read` / `jtd_read` | `ibis_odf::read(data)` / `ibis_jtd::read(data)` |
| `j2k_decode` | `j2k_rs::decode::decode(data)` |
| `emf` / `eot` | `ibis_emf::extract_image(data)` / `ibis_eot::decode(data)` |
| `calc_formula` / `m_lang` | 数式文字列・M 言語ソースの parse と eval（`std::str::from_utf8` で文字列化） |
| pdf / xps / ofd / xdw | 各 crate の lib.rs の公開 API を読み、`&[u8]` かパスを受ける入口を使う |

公開されていない関数は呼ばない（本体のコードを fuzz のためだけに `pub` に変えない。必要ならユーザーに確認）。

ハーネスの形:
```rust
#![no_main]
use libfuzzer_sys::fuzz_target;
fuzz_target!(|data: &[u8]| {
    let _ = ibis_formats::read(data);
});
```

## コーパス
- zip 系は種が重要。`test/fixtures/**` と `test/benchmark/*.{docx,xlsx,pptx}`（35MB の pptx は除くか小さいものだけ）、
  crate の `tests/` にある fixture をコピー: `mkdir -p fuzz/corpus/formats_read && cp test/fixtures/*/*.docx fuzz/corpus/formats_read/`
- zip の中の XML を直接ファズしたいときは、XML を受けるターゲットを別に作るほうが効率がよい（zip の CRC で変異が無駄になるため）。
- `-dict=` に XML のタグ名・属性名の辞書を与えると進みが速い。

## 実行（Windows, MSVC）
```sh
cargo +nightly fuzz run formats_read --fuzz-dir fuzz -- -max_len=1048576 -timeout=10 -rss_limit_mb=2048 -max_total_time=1800
```
- 既定は AddressSanitizer 付き。Windows でリンクに失敗したら `-s none` を付ける（Rust の安全なコードの panic・無限ループ・過大確保はそれでも見つかる）。
- 長く回すときは Bash の `run_in_background` で実行し、終わるまで待つ。`-jobs=N -workers=N` で並列化（16 コアある）。
- `-rss_limit_mb` 超え = 入力由来の過大確保、`-timeout` 超え = 無限ループ/計算量爆発。どちらも DoS として扱う。

## クラッシュの扱い
1. `fuzz/artifacts/<target>/crash-*` を最小化: `cargo +nightly fuzz tmin <target> <artifact> --fuzz-dir fuzz`
2. 再現: `cargo +nightly fuzz run <target> <artifact> --fuzz-dir fuzz`、バックトレースで原因の行を特定
3. 同じ原因の重複をまとめる（スタックの上位フレームで分類）
4. 修正する場合: 最小化した入力を **テストに埋め込める大きさなら** 該当 crate の `tests/` に回帰テストとして追加（中身が機密でないことを確かめる）。
   脆弱性として扱うべきもの（メモリ破壊・アプリ外アクセス）は公開の場所に書かない — `/security-audit` の報告ルールに従う。
5. カバレッジを見るなら `cargo +nightly fuzz coverage <target> --fuzz-dir fuzz` → `cargo llvm-cov` 系のツールで未到達の分岐を確認し、種を足す。
