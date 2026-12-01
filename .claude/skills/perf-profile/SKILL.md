---
name: perf-profile
description: ibisOffice の性能を計測し、ボトルネックを特定して改善する。ヘッドレス書き出しの時間計測、samply によるプロファイル、ibis-bench（Windows の起動・表示ベンチ）、cargo-bloat、before/after の比較まで。「遅い」「速くしたい」「パフォーマンス」「プロファイル」「メモリ使用量」と言われたときに使う。
---

# ibisOffice 性能改善

原則: **計測 → 仮説 → 変更 → 同条件で再計測**。数値の無い「速くなったはず」は報告しない。

```sh
export PATH="$HOME/.cargo/bin:$PATH"
```

## 1. ビルド
- 開発中の計測: `cargo build --release -p ibis-office-app --bin ibisOffice`（release は incremental=on、LTO は既定）。
- 配布と同じ条件で確かめるとき: `source scripts/dist-profile.sh && cargo build --release ...`
  （incremental・LTO を切る。キャッシュが変わるので行き来は遅い）。
- プロファイル用にシンボルを付ける: `CARGO_PROFILE_RELEASE_DEBUG=line-tables-only cargo build --release ...`

## 2. 計測対象（重いテストデータ: `test/benchmark/README.md`）
| ファイル | 特徴 |
|---|---|
| `test/benchmark/earnings-presentation.pptx` | 35MB、画像・埋め込みフォントが多い 31 枚 |
| `test/benchmark/coffee-chain-sales-report.xlsx` | 数式 58.9 万個・SUMIFS・重いグラフ 29 個 |
| `test/benchmark/securities-registration-statement.docx` | 140 ページ・表 159 個のレイアウト |
| `test/benchmark/kpi-max-rows.csv` | 1,048,576 行（`python scripts/benchmark-data/gen_csv.py test/benchmark/kpi-max-rows.csv` で生成、git 外） |

## 3. 時間を測る
ヘッドレス書き出しが一番再現性が高い（ウィンドウ不要）:
```sh
cp target/release/ibisOffice.exe "$TMP/ibisOffice-before.exe"   # 変更前のバイナリを退避しておく
hyperfine --warmup 1 --runs 7 --export-markdown "$TMP/bench.md" \
  -n before "$TMP/ibisOffice-before.exe --export pdf --out-dir $TMP/out test/benchmark/earnings-presentation.pptx" \
  -n after  "target/release/ibisOffice.exe --export pdf --out-dir $TMP/out test/benchmark/earnings-presentation.pptx"
```
（`$TMP` は scratchpad。hyperfine は winget で入れてある。新しいシェルで PATH に無ければ VS Code を再起動）。
最大メモリは PowerShell の `(Start-Process -PassThru -Wait ...).PeakWorkingSet64`。
同時に重い処理（cargo build 等）を走らせない。

起動・初回表示・スクロール（GUI）は `tools/ibis-bench`（Windows 専用）:
```sh
cargo run --release -p ibis-bench -- doctor
cargo run --release -p ibis-bench -- suite ibisOffice --plan    # 計画を見る
cargo run --release -p ibis-bench -- run ibisOffice firstview pptx
```

## 4. どこが遅いか
- **CPU プロファイル**: `samply record target/release/ibisOffice.exe --export pdf --out-dir "$TMP/out" <file>`
  （Windows は ETW を使うので管理者権限の PowerShell が要ることがある。権限が無いときはユーザーに実行を頼む）。
  結果は Firefox Profiler で開く。上位の関数 → 呼び出し元の順で読み、自分の crate のフレームに注目。
- **メモリ**: 書き出し時の最大メモリ（上の PeakWorkingSet64）、`Vec` の再確保（`with_capacity` の不足）、clone の多さ（`rg -n "\.clone\(\)" crates/<crate>/src`）、
  大きなファイルを丸ごと `Vec<u8>` に何回コピーしているか。
- **計算量**: 行数・図形数に対して二乗になるループ（`for` の中の `iter().find`/`position`/`contains`、`Vec::remove(0)`、文字列の `+=` 連結）。
  入力を 2 倍にして時間が 4 倍なら二乗。
- **バイナリサイズ**: `cargo bloat --release -p ibis-office-app --bin ibisOffice -n 30`、`--crates`。
- 数式エンジン: `ibis-calc` の再計算の範囲（依存グラフ）、列全体参照（`A:A`）の扱い。

## 5. 改善の進め方
1. ボトルネックを 1 つに絞り、その関数だけを測るテストか小さなベンチを書く（`#[test] #[ignore]` で時間を出すものでよい）。
2. 変更は動作を変えない範囲で。出力が同じことを確かめる: 書き出した PDF/PNG を before/after で比較（PNG は `ibis-imgdiff`）、
   ooxml の保存結果は `ibis_ooxml::canon::diff_packages`。
3. 報告: 条件（ファイル・回数・ビルド設定）、before/after の中央値と差（%）、変更点 `path:line`、出力が同一であることの確認方法。
4. wasm（Web 版）にも効く変更か、ネイティブだけかを書く（`std::thread` や時刻 API は wasm で使えない — CLAUDE.md 参照）。
