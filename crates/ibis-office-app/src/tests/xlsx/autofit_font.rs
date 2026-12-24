// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) ibis inc. and tas-oikawa (contributed under the ibisOffice CLA, https://github.com/ibisjp/ibis-office/issues/504)
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.
//! 列幅の自動調整 (a double-click on a column's line) of a cell in a typeface other than the workbook's default: メイリオ 9 pt kana in a book of 游ゴシック 11 pt
//! were fitted to 0.88 of their width (Excel's digit, 0.55 em of the default font, over メイリオ's own 0, 0.62 em), so the text ran past the column's right line.

use std::sync::Arc;

use ibis_doc_model::{CellKind, CellStyle, CellValue, Sheet, SheetCell};

fn style(font: &str, size_pt: u32) -> CellStyle {
    CellStyle { font: Some(font.to_string()), font_size: size_pt * 100, ..CellStyle::default() }
}

/// The width a column is fitted to for text `text_pt` wide (`headers::fitted_width`): the text and 5 pt, in quarter points.
fn fitted_pt(text_pt: f32) -> f32 {
    ((text_pt + 5.0) * 4.0).ceil() / 4.0
}

/// How far (pt) the text of a cell in `cell` runs past the right line of a column `width_pt` wide, as the sheet lays it out (`printed_text_regions`); 0 when it stays in.
fn overflow_pt(cell: &CellStyle, text: &str, width_pt: f32, res: &crate::render::shape_view::Resources) -> f32 {
    let emu = (width_pt * 12_700.0) as i64;
    let sheet = Arc::new(Sheet {
        columns: vec![emu, 64 * 12_700, 64 * 12_700, 64 * 12_700],
        rows: vec![20 * 12_700],
        default_column: 64 * 12_700,
        default_row: 20 * 12_700,
        styles: vec![cell.clone()],
        cells: vec![SheetCell { row: 0, column: 0, value: CellValue::Text(text.to_string()), text: text.to_string(), kind: CellKind::Text, formula: None, style: 0, phonetic: None, runs: None }].into(),
        ..Sheet::default()
    });
    crate::xlsx::sheet_view::printed_text_regions(&sheet, res).iter().map(|r| (r.right() - emu) as f32 / 12_700.0).fold(0.0, f32::max)
}

#[test]
fn a_cell_in_another_typeface_is_fitted_to_its_text_as_drawn() {
    let (_platform, mut app) = crate::export::headless_app();
    app.allow_parking();
    app.update(|cx| {
        let res = crate::render::shape_view::Resources::new(&ibis_doc_model::Presentation::new(), cx);
        if !res.has_typeface("Meiryo") {
            eprintln!("メイリオ is not installed: skipped"); // i18n-ok（試験の出力）
            return;
        }
        let ts = cx.text_system().clone();
        let default = style("游ゴシック", 11); // i18n-ok（ブックの既定フォント）
        let text = "ああああああああああああ"; // i18n-ok（試験の入力の和文）
        for (name, size) in [("メイリオ", 9), ("Meiryo", 9), ("メイリオ", 11), ("Meiryo UI", 9)] { // i18n-ok（フォント名）
            let cell = style(name, size);
            let drawn = crate::xlsx::sheet_view::text_width_pt(text, &cell, &res, &ts);
            let fitted = crate::xlsx::sheet_view::excel_fit_width_pt(text, &cell, Some(&default), &res, &ts);
            assert!(fitted >= drawn - 0.01, "{name} {size} pt: fitted to {fitted} pt, the text is drawn {drawn} pt wide");
        }
        // The workbook's own typeface keeps Excel's digit: its text is fitted as Excel fits it (a little narrower than drawn here at 11 pt).
        let drawn = crate::xlsx::sheet_view::text_width_pt("0", &default, &res, &ts);
        let fitted = crate::xlsx::sheet_view::excel_fit_width_pt("0", &default, Some(&default), &res, &ts);
        assert!((fitted - 6.0).abs() < 0.01, "游ゴシック 11 pt: a digit is Excel's 6 pt, not {fitted} (drawn {drawn})"); // i18n-ok（試験の出力）
    });
}

/// Every typeface installed of a list, at sizes 8–20 pt, plain and bold, with kana, Latin, digits and a mix: the text laid out in a column fitted to it stays in the column.
/// Printed (`--nocapture`): the cases that ran past it with the scale used before (Excel's digit over the drawn one, whatever the typeface) and now.
#[test]
fn a_fitted_column_holds_its_text_in_every_typeface() {
    let (_platform, mut app) = crate::export::headless_app();
    app.allow_parking();
    app.update(|cx| {
        crate::xlsx::sheet_view::release_layouts();
        let mut res = crate::render::shape_view::Resources::new(&ibis_doc_model::Presentation::new(), cx);
        res.print = true;
        let ts = cx.text_system().clone();
        let default = style("游ゴシック", 11); // i18n-ok（ブックの既定フォント）
        let fonts = [
            ("游ゴシック", "Yu Gothic"), ("游明朝", "Yu Mincho"), ("メイリオ", "Meiryo"), ("Meiryo UI", "Meiryo UI"), // i18n-ok（フォント名）
            ("ＭＳ ゴシック", "MS Gothic"), ("ＭＳ Ｐゴシック", "MS PGothic"), ("ＭＳ 明朝", "MS Mincho"), ("BIZ UDPゴシック", "BIZ UDPGothic"), // i18n-ok（フォント名）
            ("Arial", "Arial"), ("Calibri", "Calibri"), ("Times New Roman", "Times New Roman"), ("Segoe UI", "Segoe UI"), ("Consolas", "Consolas"), ("Century", "Century"),
        ];
        let texts = [
            "ああああああああああああ", // i18n-ok（試験の入力の和文）
            "The quick brown fox jumps over the lazy dog",
            "12345678901234567890",
            "第1四半期 Sales 2026年度（予算）", // i18n-ok（試験の入力の和文）
            "WWWWWWWWWWMMMMMMMMMM",
            "iiiiiiiiiilllllllllll1111111111",
        ];
        let (mut checked, mut before, mut now, mut in_default) = (0, Vec::new(), Vec::new(), Vec::new());
        for (name, installed) in fonts {
            if !res.has_typeface(installed) {
                eprintln!("{name}: not installed, skipped");
                continue;
            }
            for size in [8, 9, 10, 11, 12, 14, 16, 20] {
                for bold in [false, true] {
                    let cell = CellStyle { bold, ..style(name, size) };
                    for text in texts {
                        let fitted = fitted_pt(crate::xlsx::sheet_view::excel_fit_width_pt(text, &cell, Some(&default), &res, &ts));
                        // As it was: every typeface scaled by Excel's digit over its own drawn 0.
                        let excel_digit = crate::xlsx::sheet_view::excel_digit_pt(&cell, Some(&default));
                        let drawn_digit = crate::xlsx::sheet_view::text_width_pt("0", &cell, &res, &ts).max(0.1);
                        let old = fitted_pt(crate::xlsx::sheet_view::text_width_pt(text, &cell, &res, &ts) * excel_digit / drawn_digit);
                        let label = format!("{name} {size}{} {text:?}", if bold { " bold" } else { "" });
                        let over_old = overflow_pt(&cell, text, old, &res);
                        if over_old > 0.0 {
                            before.push(format!("{label}: column {old} pt, {over_old:.2} pt past"));
                        }
                        let over = overflow_pt(&cell, text, fitted, &res);
                        if over > 0.0 {
                            // The workbook's own typeface keeps the widths tried in Excel (`fit_glyphs`): only counted.
                            if crate::xlsx::sheet_view::in_default_typeface(&cell, Some(&default)) {
                                in_default.push(format!("{label}: column {fitted} pt, {over:.2} pt past"));
                            } else {
                                now.push(format!("{label}: column {fitted} pt (was {old}), {over:.2} pt past"));
                            }
                        }
                        checked += 1;
                    }
                }
            }
        }
        eprintln!("{checked} cases; past the column before: {}, now: {} (and {} in the default typeface)", before.len(), now.len(), in_default.len());
        for line in &before {
            eprintln!("before  {line}");
        }
        for line in &now {
            eprintln!("now     {line}");
        }
        for line in &in_default {
            eprintln!("default {line}");
        }
        assert!(checked > 0);
        assert!(now.is_empty(), "{} of {checked} fitted columns are narrower than their text:\n{}", now.len(), now.join("\n"));
    });
}
