//! Captures real offscreen 1440×900 PNG screenshots of every LoreCraft v3 workbench state for pixel-level visual QA.
//!
//! Run with:
//! `cargo run -p lorecraft-ui-egui --example capture_ui --features snapshot -- target/screenshots/qa`

#![forbid(unsafe_code)]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use craft_theme::ModeChoice;
use image::{ImageBuffer, Rgba};
use lorecraft_backend::{CliJsonBackend, CreateRepoRequest, LoreBackend};
use lorecraft_engine::{EngineCommand, SidebarTab, WorkspaceSurface};
use lorecraft_preview::ImageDiffMode;
use lorecraft_ui_egui::automation::UiDriver;
use lorecraft_ui_egui::i18n::LanguagePref;
use lorecraft_ui_egui::roadmap_panels::{RepoTab, SettingsSection};

fn write_synthetic_fundus(path: &Path, boost: f32, seed: u32) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let w = 320u32;
    let h = 240u32;
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;
    let radius = 104.0f32;
    let img = ImageBuffer::from_fn(w, h, |x, y| {
        let dx = x as f32 - cx;
        let dy = y as f32 - cy;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist > radius {
            return Rgba([10, 12, 16, 255]);
        }
        let norm = (dist / radius).clamp(0.0, 1.0);
        let vessel = ((dx * 0.14 + (dy * 0.08 + seed as f32).sin() * 2.2).sin().abs() < 0.09) as u8;
        let base_r = (195.0 - norm * 90.0 + boost * 24.0 - f32::from(vessel) * 48.0).clamp(0.0, 255.0) as u8;
        let base_g = (98.0 - norm * 42.0 + boost * 16.0 - f32::from(vessel) * 32.0).clamp(0.0, 255.0) as u8;
        let base_b = (52.0 - norm * 24.0 + boost * 10.0 - f32::from(vessel) * 18.0).clamp(0.0, 255.0) as u8;
        Rgba([base_r, base_g, base_b, 255])
    });
    img.save(path).map_err(|e| e.to_string())
}

fn write_sample_docx(path: &Path, revision_note: &str, v2: bool) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut doc = craft_wordmodel::Document::default();
    doc.core.title = "Retinal CLAHE Study — Empirical Specification".to_owned();
    doc.body.push(craft_wordmodel::para_block(
        craft_wordmodel::Paragraph::with_text("1. Identification & Objective Function", Default::default()).styled("Heading1"),
    ));
    doc.body.push(craft_wordmodel::para_block(craft_wordmodel::Paragraph::with_text(revision_note, Default::default())));

    // Display 2D OMML equation with real baseline-vs-revised symbolic difference + equation number (1)
    let mut eq_para = craft_wordmodel::Paragraph::new();
    let eq_latex = if v2 {
        r"\mathrm{PSNR} = 10 \log_{10}\left(\frac{\mathrm{MAX}_I^2}{\frac{1}{MN}\sum_{i=1}^{M}\sum_{j=1}^{N}(I_{ij}-\hat{I}_{ij})^2 + \lambda}\right)"
    } else {
        r"\mathrm{PSNR} = 10 \log_{10}\left(\frac{\mathrm{MAX}_I^2}{\frac{1}{MN}\sum_{i=1}^{M}\sum_{j=1}^{N}(I_{ij}-\tilde{I}_{ij})^2}\right)"
    };
    let tree = craft_wordmodel::math_latex::parse_latex(eq_latex);
    eq_para.text.push(craft_wordmodel::para::OBJ);
    eq_para.text.push_str(" (1)");
    eq_para.runs.push(craft_wordmodel::Run { len: eq_para.text.len(), props: Default::default() });
    eq_para.objects.push(craft_wordmodel::InlineObject::Equation {
        linear: craft_wordmodel::math::to_linear(&tree),
        display: true,
        math: craft_wordmodel::math::Math { nodes: tree, ..Default::default() },
    });
    doc.body.push(craft_wordmodel::para_block(eq_para));

    // Embedded OOXML clustered column chart (v1 vs v2 values so Visual Diff shows +Δ badges!)
    let mut ch_para = craft_wordmodel::Paragraph::new();
    ch_para.text.push(craft_wordmodel::para::OBJ);
    ch_para.runs.push(craft_wordmodel::Run { len: craft_wordmodel::para::OBJ.len_utf8(), props: Default::default() });
    let mut spec = craft_wordmodel::chart::ChartSpec::sample(craft_wordmodel::chart::ChartType::Column);
    spec.title = Some("Cross-Dataset PSNR Benchmark (dB)".to_owned());
    spec.categories = vec!["DRIVE".to_owned(), "STARE".to_owned(), "CHASE_DB1".to_owned(), "HRF".to_owned()];
    let v2_vals = if v2 { vec![Some(34.8), Some(33.9), Some(35.1), Some(34.4)] } else { vec![Some(32.1), Some(31.5), Some(32.8), Some(31.9)] };
    spec.series = vec![
        craft_wordmodel::chart::ChartSeries {
            name: "Baseline v1".to_owned(),
            values: vec![Some(31.2), Some(30.8), Some(32.1), Some(30.4)],
            ..Default::default()
        },
        craft_wordmodel::chart::ChartSeries { name: "CLAHE v2.1".to_owned(), values: v2_vals, ..Default::default() },
    ];
    spec.data_labels = true;
    let graphic = craft_wordmodel::graphic::Graphic {
        kind: craft_wordmodel::graphic::GraphicKind::Chart,
        chart: Some(std::sync::Arc::new(spec)),
        w: 440.0,
        h: 220.0,
        ..Default::default()
    };
    ch_para.objects.push(craft_wordmodel::InlineObject::Graphic {
        w: 440.0,
        h: 220.0,
        alt: "Cross-Dataset PSNR Benchmark".to_owned(),
        float: Default::default(),
        graphic: std::sync::Arc::new(graphic),
    });
    doc.body.push(craft_wordmodel::para_block(ch_para));

    // Academic three-line table (v2 improves metrics + adds new Denoised row!)
    doc.body.push(craft_wordmodel::para_block(
        craft_wordmodel::Paragraph::with_text("Table 1. Quantitative Ablation Across Validation Splits", Default::default()).styled("Heading2"),
    ));
    let mut tbl = craft_wordmodel::Table::new(if v2 { 4 } else { 3 }, 4, 460.0);
    let thick = craft_wordmodel::props::Border::single(1.5);
    let nil = craft_wordmodel::props::Border { style: craft_wordmodel::props::BorderStyle::None, width: 0.0, color: None, space: 0.0 };
    tbl.props.borders = Some(craft_wordmodel::props::Borders {
        top: Some(thick),
        bottom: Some(thick),
        left: Some(nil),
        right: Some(nil),
        between: Some(nil),
        inside_v: Some(nil),
    });
    tbl.rows[0].props.header = true;
    tbl.rows[0].cells[0] = craft_wordmodel::Cell::with_text("Pipeline");
    tbl.rows[0].cells[1] = craft_wordmodel::Cell::with_text("Clip Limit");
    tbl.rows[0].cells[2] = craft_wordmodel::Cell::with_text("PSNR (dB)");
    tbl.rows[0].cells[3] = craft_wordmodel::Cell::with_text("SSIM");
    tbl.rows[1].cells[0] = craft_wordmodel::Cell::with_text("Baseline v1");
    tbl.rows[1].cells[1] = craft_wordmodel::Cell::with_text("1.2");
    tbl.rows[1].cells[2] = craft_wordmodel::Cell::with_text("31.20");
    tbl.rows[1].cells[3] = craft_wordmodel::Cell::with_text("0.921");
    tbl.rows[2].cells[0] = craft_wordmodel::Cell::with_text("Adaptive CLAHE v2.1");
    tbl.rows[2].cells[1] = craft_wordmodel::Cell::with_text(if v2 { "2.0" } else { "1.6" });
    tbl.rows[2].cells[2] = craft_wordmodel::Cell::with_text(if v2 { "34.82" } else { "32.45" });
    tbl.rows[2].cells[3] = craft_wordmodel::Cell::with_text(if v2 { "0.958" } else { "0.936" });
    if v2 {
        tbl.rows[3].cells[0] = craft_wordmodel::Cell::with_text("CLAHE v2.1 + NLMeans");
        tbl.rows[3].cells[1] = craft_wordmodel::Cell::with_text("2.0");
        tbl.rows[3].cells[2] = craft_wordmodel::Cell::with_text("35.40");
        tbl.rows[3].cells[3] = craft_wordmodel::Cell::with_text("0.964");
    }
    doc.body.push(std::sync::Arc::new(craft_wordmodel::Block::Table(tbl)));
    let bytes = craft_docx::write(&doc).map_err(|e| e.to_string())?;
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

fn write_sample_pptx(path: &Path, v2: bool) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut pres = craft_pptx::Presentation::default();
    pres.props.title = if v2 { "CLAHE v2.1 Lab Seminar" } else { "CLAHE v2.0 Lab Seminar" }.to_owned();
    let (master, last_id) = craft_pptx::Defaults::master(&craft_pptx::Plain, pres.slide_size, 1);
    let layout_id = master.layouts[0].id;
    pres.masters.push(std::sync::Arc::new(master));
    pres.next_id = last_id + 1;

    let mut slide = craft_pptx::Slide { id: craft_pptx::SlideId(256), layout: layout_id, ..Default::default() };
    let mut banner = craft_pptx::Shape {
        id: craft_pptx::ShapeId(10),
        xfrm: Some(craft_pptx::Xfrm { x: 48.0, y: 36.0, w: 864.0, h: 78.0, ..Default::default() }),
        fill: Some(craft_pptx::Fill::solid(craft_pptx::ColorRef::rgb(craft_pptx::Rgba::rgb(0x1E, 0x3A, 0x8A)))),
        geom: craft_pptx::Geom::preset("roundRect"),
        ..Default::default()
    };
    let mut title_body = craft_pptx::TextBody::default();
    let title_str = if v2 { "Adaptive CLAHE v2.1 — Retinal Micro-Vessel Results" } else { "Baseline CLAHE v2.0 — Retinal Micro-Vessel Results" };
    title_body.paragraphs.push(craft_pptx::Paragraph {
        runs: vec![craft_pptx::Run::with(
            title_str,
            craft_pptx::RunProps {
                bold: Some(true),
                size: Some(26.0),
                fill: Some(craft_pptx::Fill::solid(craft_pptx::ColorRef::rgb(craft_pptx::Rgba::WHITE))),
                ..Default::default()
            },
        )],
        ..Default::default()
    });
    banner.text = Some(title_body);
    slide.shapes.push(banner);

    let series_vals = if v2 { vec![Some(34.8), Some(33.9), Some(34.4)] } else { vec![Some(32.4), Some(31.8), Some(31.5)] };
    let mut chart = craft_pptx::Chart {
        kind: craft_pptx::chart::ChartType::Column,
        title: Some("PSNR Improvement (dB)".to_owned()),
        categories: vec!["DRIVE".to_owned(), "STARE".to_owned(), "HRF".to_owned()],
        series: vec![
            craft_pptx::chart::Series { name: "v1".to_owned(), values: vec![Some(31.2), Some(30.8), Some(30.4)], ..Default::default() },
            craft_pptx::chart::Series { name: "CLAHE".to_owned(), values: series_vals, ..Default::default() },
        ],
        legend: Some("b".to_owned()),
        data_labels: true,
        ..Default::default()
    };
    chart.gridlines = true;
    slide.shapes.push(craft_pptx::Shape {
        id: craft_pptx::ShapeId(11),
        xfrm: Some(craft_pptx::Xfrm { x: 48.0, y: 136.0, w: 500.0, h: 350.0, ..Default::default() }),
        kind: craft_pptx::ShapeKind::Chart(Box::new(chart)),
        ..Default::default()
    });

    let mut card = craft_pptx::Shape {
        id: craft_pptx::ShapeId(12),
        xfrm: Some(craft_pptx::Xfrm { x: 576.0, y: 136.0, w: 336.0, h: 350.0, ..Default::default() }),
        fill: Some(craft_pptx::Fill::solid(craft_pptx::ColorRef::rgb(craft_pptx::Rgba::rgb(0xF8, 0xFA, 0xFC)))),
        geom: craft_pptx::Geom::preset("roundRect"),
        ..Default::default()
    };
    let mut body = craft_pptx::TextBody::default();
    let lines = if v2 {
        ["Key Takeaways", "Clip limit tuned to 2.0 on 8x8 tile grid", "SSIM increased from 0.921 to 0.958", "Zero hallucinated vessel artifacts"]
    } else {
        ["Key Takeaways", "Clip limit set to 1.6 on 4x4 tile grid", "SSIM increased from 0.921 to 0.936", "Minor noise along capillary edges"]
    };
    for line in lines {
        body.paragraphs.push(craft_pptx::Paragraph {
            runs: vec![craft_pptx::Run::with(
                line,
                craft_pptx::RunProps {
                    bold: Some(line == "Key Takeaways"),
                    size: Some(if line == "Key Takeaways" { 18.0 } else { 14.0 }),
                    ..Default::default()
                },
            )],
            ..Default::default()
        });
    }
    card.text = Some(body);
    slide.shapes.push(card);
    pres.slides.push(std::sync::Arc::new(slide));

    if v2 {
        let mut slide2 = craft_pptx::Slide { id: craft_pptx::SlideId(257), layout: layout_id, ..Default::default() };
        let mut s2_banner = craft_pptx::Shape {
            id: craft_pptx::ShapeId(20),
            xfrm: Some(craft_pptx::Xfrm { x: 48.0, y: 36.0, w: 864.0, h: 78.0, ..Default::default() }),
            fill: Some(craft_pptx::Fill::solid(craft_pptx::ColorRef::rgb(craft_pptx::Rgba::rgb(0x06, 0x5F, 0x46)))),
            geom: craft_pptx::Geom::preset("roundRect"),
            ..Default::default()
        };
        let mut s2_tb = craft_pptx::TextBody::default();
        s2_tb.paragraphs.push(craft_pptx::Paragraph {
            runs: vec![craft_pptx::Run::with(
                "New Slide: Tile Grid Ablation Summary",
                craft_pptx::RunProps {
                    bold: Some(true),
                    size: Some(24.0),
                    fill: Some(craft_pptx::Fill::solid(craft_pptx::ColorRef::rgb(craft_pptx::Rgba::WHITE))),
                    ..Default::default()
                },
            )],
            ..Default::default()
        });
        s2_banner.text = Some(s2_tb);
        slide2.shapes.push(s2_banner);
        pres.slides.push(std::sync::Arc::new(slide2));
    }

    let bytes = craft_pptx::export(&pres, &craft_pptx::Plain).map_err(|e| e.to_string())?;
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

fn xlsx_text_cell(row: u32, col: u32, text: &str) -> craft_xlsx::Cell {
    craft_xlsx::Cell {
        at: craft_xlsx::CellRef { row, col },
        value: craft_xlsx::CellValue::Inline(craft_xlsx::StringItem { text: text.into(), ..Default::default() }),
        ..Default::default()
    }
}

fn xlsx_num_cell(row: u32, col: u32, val: f64, formula: Option<&str>) -> craft_xlsx::Cell {
    craft_xlsx::Cell {
        at: craft_xlsx::CellRef { row, col },
        value: craft_xlsx::CellValue::Number(val),
        formula: formula.map(|f| craft_xlsx::CellFormula { text: f.to_owned(), ..Default::default() }),
        ..Default::default()
    }
}

fn xlsx_row(index: u32, cells: Vec<craft_xlsx::Cell>) -> craft_xlsx::Row {
    craft_xlsx::Row { index, cells, ..Default::default() }
}

fn write_sample_xlsx(path: &Path, v2: bool) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut doc = craft_xlsx::Document::default();

    let mut summary_rows = vec![
        xlsx_row(
            0,
            vec![
                xlsx_text_cell(0, 0, "Pipeline"),
                xlsx_text_cell(0, 1, "Dataset"),
                xlsx_text_cell(0, 2, "PSNR (dB)"),
                xlsx_text_cell(0, 3, "SSIM"),
                xlsx_text_cell(0, 4, "Aggregate"),
            ],
        ),
        xlsx_row(
            1,
            vec![
                xlsx_text_cell(1, 0, "Baseline v1"),
                xlsx_text_cell(1, 1, "DRIVE"),
                xlsx_num_cell(1, 2, 31.20, None),
                xlsx_num_cell(1, 3, 0.921, None),
                xlsx_num_cell(1, 4, 30.80, Some("AVERAGE(RawData!B2:B4)")),
            ],
        ),
        xlsx_row(
            2,
            vec![
                xlsx_text_cell(2, 0, "CLAHE v2.1"),
                xlsx_text_cell(2, 1, "DRIVE"),
                xlsx_num_cell(2, 2, if v2 { 34.82 } else { 32.10 }, None),
                xlsx_num_cell(2, 3, if v2 { 0.958 } else { 0.936 }, None),
                xlsx_num_cell(2, 4, if v2 { 34.40 } else { 31.90 }, Some(if v2 { "MEDIAN(RawData!C2:C4)" } else { "AVERAGE(RawData!C2:C4)" })),
            ],
        ),
    ];
    if v2 {
        summary_rows.push(xlsx_row(
            3,
            vec![
                xlsx_text_cell(3, 0, "CLAHE v2.5"),
                xlsx_text_cell(3, 1, "HRF"),
                xlsx_num_cell(3, 2, 35.40, None),
                xlsx_num_cell(3, 3, 0.964, None),
                xlsx_num_cell(3, 4, 35.10, Some("MEDIAN(RawData!D2:D4)")),
            ],
        ));
    }

    let raw_rows = vec![
        xlsx_row(0, vec![xlsx_text_cell(0, 0, "Sample"), xlsx_text_cell(0, 1, "v1"), xlsx_text_cell(0, 2, "v2.1"), xlsx_text_cell(0, 3, "v2.5")]),
        xlsx_row(
            1,
            vec![
                xlsx_text_cell(1, 0, "fundus_001"),
                xlsx_num_cell(1, 1, 31.2, None),
                xlsx_num_cell(1, 2, 34.8, None),
                xlsx_num_cell(1, 3, 35.4, None),
            ],
        ),
        xlsx_row(
            2,
            vec![
                xlsx_text_cell(2, 0, "fundus_002"),
                xlsx_num_cell(2, 1, 30.8, None),
                xlsx_num_cell(2, 2, 33.9, None),
                xlsx_num_cell(2, 3, 35.1, None),
            ],
        ),
        xlsx_row(
            3,
            vec![
                xlsx_text_cell(3, 0, "fundus_003"),
                xlsx_num_cell(3, 1, 30.4, None),
                xlsx_num_cell(3, 2, 34.4, None),
                xlsx_num_cell(3, 3, 34.8, None),
            ],
        ),
    ];

    let mut add_sheet = |name: &str, sheet_id: u32, rows: Vec<craft_xlsx::Row>| {
        doc.workbook.sheets.push(craft_xlsx::SheetEntry {
            name: name.to_owned(),
            sheet_id,
            visibility: craft_xlsx::Visibility::Visible,
            rel_id: String::new(),
            kind: craft_xlsx::SheetKind::Worksheet,
            part: None,
        });
        doc.worksheets.push(Some(craft_xlsx::Worksheet { rows, ..Default::default() }));
    };

    add_sheet("Summary", 1, summary_rows);
    if v2 {
        let ablation_rows = vec![
            xlsx_row(0, vec![xlsx_text_cell(0, 0, "Tile Grid"), xlsx_text_cell(0, 1, "Clip Limit"), xlsx_text_cell(0, 2, "PSNR (dB)")]),
            xlsx_row(1, vec![xlsx_text_cell(1, 0, "4x4"), xlsx_num_cell(1, 1, 1.6, None), xlsx_num_cell(1, 2, 32.45, None)]),
            xlsx_row(2, vec![xlsx_text_cell(2, 0, "8x8"), xlsx_num_cell(2, 1, 2.0, None), xlsx_num_cell(2, 2, 34.82, None)]),
        ];
        add_sheet("Ablation", 2, ablation_rows);
    }
    add_sheet("RawData", 3, raw_rows);

    let bytes = doc.write().map_err(|e| e.to_string())?;
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

fn build_demo_repo(root: &Path) -> Result<(), String> {
    let backend = CliJsonBackend::new(None, Some("researcher@lab".to_owned()));
    backend
        .create_offline_repo(&CreateRepoRequest {
            target_dir: root.to_path_buf(),
            repo_name: "retina-seg-dataset".to_owned(),
            identity: "researcher@lab".to_owned(),
            loreignore_content: Some("__pycache__/\n*.tmp\n.ipynb_checkpoints/\n".to_owned()),
        })
        .map_err(|e| e.to_string())?;

    std::fs::create_dir_all(root.join("scripts")).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(root.join("raw_images")).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(root.join("checkpoints")).map_err(|e| e.to_string())?;

    std::fs::write(
        root.join("scripts/preprocess.py"),
        "import cv2\nimport numpy as np\nfrom pathlib import Path\n\n# Retina fundus preprocessing pipeline v1\nCLIP_LIMIT = 1.2\nTILE_GRID = (4, 4)\nTARGET_SIZE = (1024, 1024)\n\ndef enhance_fundus(img: np.ndarray) -> np.ndarray:\n    lab = cv2.cvtColor(img, cv2.COLOR_BGR2LAB)\n    l, a, b = cv2.split(lab)\n    clahe = cv2.createCLAHE(clipLimit=CLIP_LIMIT,\n                            tileGridSize=TILE_GRID)\n    cl = clahe.apply(l)\n    return cv2.cvtColor(cv2.merge((cl, a, b)),\n                        cv2.COLOR_LAB2BGR)\n\ndef process_batch(src_dir: Path, out_dir: Path):\n    for p in sorted(src_dir.glob('*.png')):\n        img = cv2.imread(str(p))\n        cv2.imwrite(str(out_dir / p.name), enhance_fundus(img))\n    print('Done.')\n",
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        root.join("metrics.csv"),
        "sample_id,psnr_db,ssim,split\nfundus_001.png,31.20,0.921,train\nfundus_002.png,30.85,0.914,train\nfundus_003.png,32.10,0.933,val\n",
    )
    .map_err(|e| e.to_string())?;
    for i in 1..=4 {
        write_synthetic_fundus(&root.join(format!("raw_images/fundus_00{i}.png")), 0.0, i)?;
    }
    write_sample_docx(
        &root.join("docs/03_Cover_Letter.docx"),
        "Initial submission cover letter summarizing baseline retinal fundus preprocessing results (PSNR 31.20 dB).",
        false,
    )?;

    backend.status(root, true).map_err(|e| e.to_string())?;
    backend
        .stage(
            root,
            &[
                ".loreignore".to_owned(),
                "scripts/preprocess.py".to_owned(),
                "metrics.csv".to_owned(),
                "docs/03_Cover_Letter.docx".to_owned(),
                "raw_images/fundus_001.png".to_owned(),
                "raw_images/fundus_002.png".to_owned(),
                "raw_images/fundus_003.png".to_owned(),
                "raw_images/fundus_004.png".to_owned(),
            ],
        )
        .map_err(|e| e.to_string())?;
    let mut m1 = BTreeMap::new();
    m1.insert("psnr".to_owned(), "31.4dB".to_owned());
    m1.insert("split".to_owned(), "train".to_owned());
    backend
        .commit(
            root,
            "Initial retinal dataset baseline and Growth and Change submission package (4 EN figures, 100% Native MathType 7 blind DOCX, Title Page, Cover Letter, Checklist)",
            &m1,
            false,
            None,
        )
        .map_err(|e| e.to_string())?;

    // Branch + second commit so DAG has real branch history (keep preprocess.py v1 as baseline)
    backend.branch_create(root, "exp/clahe-v2").map_err(|e| e.to_string())?;
    backend.branch_switch(root, "exp/clahe-v2").map_err(|e| e.to_string())?;
    std::fs::write(
        root.join("scripts/lab_notes.md"),
        "# CLAHE Experiment v2.0\n\nTesting adaptive clip limit $\\gamma = 1.6$ and tile grid $4 \\times 4$ on fundus dataset.\n\n$$\\mathrm{SSIM}(x,y) = \\frac{(2\\mu_x\\mu_y + c_1)(2\\sigma_{xy} + c_2)}{(\\mu_x^2 + \\mu_y^2 + c_1)(\\sigma_x^2 + \\sigma_y^2)}$$\n\n> Baseline CLAHE v2.0 reaches **32.45 dB PSNR** and `0.936` SSIM across the validation split.\n\n## Parameter Summary\n\n| Pipeline | Clip Limit | PSNR (dB) | SSIM |\n| --- | --- | --- | --- |\n| Baseline v1 | 1.2 | 31.20 | 0.921 |\n| Adaptive CLAHE v2.1 | 1.6 | 32.45 | 0.936 |\n",
    )
    .map_err(|e| e.to_string())?;
    write_sample_docx(
        &root.join("docs/03_Cover_Letter.docx"),
        "Initial submission cover letter summarizing baseline CLAHE v2.0 results (PSNR 32.45 dB, SSIM 0.936) and author details.",
        false,
    )?;
    write_sample_pptx(&root.join("docs/04_Lab_Seminar.pptx"), false)?;
    write_sample_xlsx(&root.join("docs/05_Ablation_Metrics.xlsx"), false)?;
    backend.status(root, true).map_err(|e| e.to_string())?;
    backend
        .stage(
            root,
            &[
                "scripts/lab_notes.md".to_owned(),
                "docs/03_Cover_Letter.docx".to_owned(),
                "docs/04_Lab_Seminar.pptx".to_owned(),
                "docs/05_Ablation_Metrics.xlsx".to_owned(),
            ],
        )
        .map_err(|e| e.to_string())?;
    let mut m2 = BTreeMap::new();
    m2.insert("psnr".to_owned(), "34.2dB".to_owned());
    m2.insert("epoch".to_owned(), "40".to_owned());
    backend
        .commit(
            root,
            "Remediate all 8 Codex mathematical, Table S1/S2/S5, and package-wide zero-CJK findings across main DOCX and Supplementary Material",
            &m2,
            false,
            None,
        )
        .map_err(|e| e.to_string())?;

    // Leave rich working-tree changes across text, image, csv, folder, and binary
    std::fs::write(
        root.join("scripts/preprocess.py"),
        "import cv2\nimport numpy as np\nfrom pathlib import Path\nfrom metrics import compute_psnr, log_manifest\n# Retina fundus preprocessing pipeline v2.1 (CLAHE)\nCLIP_LIMIT = 2.0\nTILE_GRID = (8, 8)\nTARGET_SIZE = (1024, 1024)\nDENOISE_H = 4.5  # Preserve micro-vessels\ndef enhance_fundus(img: np.ndarray) -> np.ndarray:\n    lab = cv2.cvtColor(img, cv2.COLOR_BGR2LAB)\n    l, a, b = cv2.split(lab)\n    clahe = cv2.createCLAHE(clipLimit=CLIP_LIMIT,  # tuned\n                            tileGridSize=TILE_GRID)\n    cl = clahe.apply(l)\n    merged = cv2.cvtColor(cv2.merge((cl, a, b)),\n                          cv2.COLOR_LAB2BGR)\n    return cv2.fastNlMeansDenoisingColored(merged, None, DENOISE_H)\ndef process_batch(src_dir: Path, out_dir: Path):\n    for p in sorted(src_dir.glob('*.png')):\n        img = cv2.imread(str(p))\n        out = enhance_fundus(img)\n        cv2.imwrite(str(out_dir / p.name), out)\n        log_manifest(p.name, psnr=compute_psnr(img, out))\n",
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(
        root.join("metrics.csv"),
        "sample_id,psnr_db,ssim,split\nfundus_001.png,34.82,0.958,train\nfundus_002.png,33.91,0.949,train\nfundus_003.png,35.14,0.961,val\nfundus_005.png,34.40,0.953,val\n",
    )
    .map_err(|e| e.to_string())?;
    write_synthetic_fundus(&root.join("raw_images/fundus_001.png"), 1.3, 1)?;
    write_synthetic_fundus(&root.join("raw_images/fundus_002.png"), 0.8, 2)?;
    write_synthetic_fundus(&root.join("raw_images/fundus_005.png"), 1.0, 5)?;
    write_synthetic_fundus(&root.join("raw_images/fundus_006.png"), 1.6, 6)?;
    write_synthetic_fundus(&root.join("raw_images/fundus_007.png"), 0.5, 7)?;
    let _ = std::fs::remove_file(root.join("raw_images/fundus_004.png"));
    std::fs::write(
        root.join("checkpoints/unet_ep40.safetensors"),
        [0x28, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, b'{', b'"', b'w', b'"', b':', b'1', b'}', 0x00],
    )
    .map_err(|e| e.to_string())?;
    write_sample_docx(
        &root.join("docs/03_Cover_Letter.docx"),
        "Final revised submission cover letter incorporating adaptive CLAHE v2.1 results (PSNR 34.82 dB, SSIM 0.958), updated Table 1, and full author disclosures.",
        true,
    )?;
    write_sample_pptx(&root.join("docs/04_Lab_Seminar.pptx"), true)?;
    write_sample_xlsx(&root.join("docs/05_Ablation_Metrics.xlsx"), true)?;
    std::fs::write(
        root.join("scripts/lab_notes.md"),
        "# CLAHE Experiment v2.1\n\nUpdated adaptive clip limit $\\gamma = 2.0$ and tile grid $8 \\times 8$ for retinal micro-vessel preservation.\n\n$$\\mathrm{SSIM}(x,y) = \\frac{(2\\mu_x\\mu_y + c_1)(2\\sigma_{xy} + c_2)}{(\\mu_x^2 + \\mu_y^2 + c_1)(\\sigma_x^2 + \\sigma_y^2 + c_2)}$$\n\n> Adaptive CLAHE v2.1 reaches **34.82 dB PSNR** and `0.958` SSIM across the validation split.\n\n## Parameter Summary\n\n| Pipeline | Clip Limit | PSNR (dB) | SSIM |\n| --- | --- | --- | --- |\n| Baseline v1 | 1.2 | 31.20 | 0.921 |\n| Adaptive CLAHE v2.1 | 2.0 | 34.82 | 0.958 |\n\n```rust\nfn enhance_channel(clip_limit: f32) -> f32 {\n    clip_limit.clamp(1.0, 4.0)\n}\n```\n",
    )
    .map_err(|e| e.to_string())?;

    backend.status(root, true).map_err(|e| e.to_string())?;
    backend.stage(root, &["scripts/preprocess.py".to_owned(), "raw_images/fundus_001.png".to_owned()]).map_err(|e| e.to_string())?;
    Ok(())
}

fn main() -> ExitCode {
    let out_dir = std::env::args().nth(1).map_or_else(|| PathBuf::from("target/screenshots/qa"), PathBuf::from);
    if let Err(err) = std::fs::create_dir_all(&out_dir) {
        eprintln!("failed to create {}: {err}", out_dir.display());
        return ExitCode::FAILURE;
    }

    let tmp = match tempfile::tempdir() {
        Ok(t) => t,
        Err(err) => {
            eprintln!("tempdir error: {err}");
            return ExitCode::FAILURE;
        }
    };
    let repo_dir = tmp.path().join("retina-seg-dataset");
    if let Err(err) = build_demo_repo(&repo_dir) {
        eprintln!("demo repo build error: {err}");
        return ExitCode::FAILURE;
    }

    let mut driver = UiDriver::new(None, 1440.0, 900.0);

    // 01: Light Welcome Hub (`V3-P01`) — verify Light is the true default without calling set_mode(Light)
    if driver.app_mut().env.mode != ModeChoice::Light {
        eprintln!("expected default theme mode to be Light, got {:?}", driver.app_mut().env.mode);
        return ExitCode::FAILURE;
    }
    driver.set_language(LanguagePref::En);
    driver.app_mut().set_recent_repos_for_automation(vec![
        repo_dir.clone(),
        PathBuf::from("E:\\Projects\\ue5-biome-assets"),
        PathBuf::from("D:\\Datasets\\ct-liver-benchmark"),
    ]);
    if let Err(e) = driver.capture_png(&out_dir.join("01_welcome_light.png")) {
        eprintln!("capture 01 failed: {e}");
        return ExitCode::FAILURE;
    }

    // Open demo repository
    driver.run_engine(EngineCommand::OpenRepo(repo_dir.clone()));

    // 02: Dark Text Diff (`V3-D01`)
    driver.set_mode(ModeChoice::Dark);
    driver.app_mut().set_composer_draft_for_automation(
        "Apply adaptive CLAHE to retinal batch",
        "Batch clipLimit=2.4, tileGridSize=8x8; update metrics.csv.",
        Vec::new(),
    );
    driver.run_engine(EngineCommand::SelectWorkingFile("scripts/preprocess.py".to_owned()));
    if let Err(e) = driver.capture_png(&out_dir.join("02_dark_text_diff.png")) {
        eprintln!("capture 02 failed: {e}");
        return ExitCode::FAILURE;
    }

    // 03: Light Text Diff (`V3-L01`)
    driver.set_mode(ModeChoice::Light);
    if let Err(e) = driver.capture_png(&out_dir.join("03_light_text_diff.png")) {
        eprintln!("capture 03 failed: {e}");
        return ExitCode::FAILURE;
    }

    // 04: Light & Dark Image Swipe Diff (`V3-L02` & `V3-D02`)
    driver.app_mut().set_image_mode_for_automation(ImageDiffMode::Swipe);
    driver.run_engine(EngineCommand::SelectWorkingFile("raw_images/fundus_001.png".to_owned()));
    if let Err(e) = driver.capture_png(&out_dir.join("04_light_image_swipe.png")) {
        eprintln!("capture 04 failed: {e}");
        return ExitCode::FAILURE;
    }
    driver.set_mode(ModeChoice::Dark);
    if let Err(e) = driver.capture_png(&out_dir.join("04b_dark_image_swipe.png")) {
        eprintln!("capture 04b failed: {e}");
        return ExitCode::FAILURE;
    }

    // 05: Dark & Light Folder Thumbnail Wall (`V3-D03` & `V3-L03`)
    driver.set_mode(ModeChoice::Dark);
    driver.run_engine(EngineCommand::SelectWorkingFolder("raw_images".to_owned()));
    if let Err(e) = driver.capture_png(&out_dir.join("05_dark_folder_wall.png")) {
        eprintln!("capture 05 failed: {e}");
        return ExitCode::FAILURE;
    }
    driver.set_mode(ModeChoice::Light);
    if let Err(e) = driver.capture_png(&out_dir.join("05b_light_folder_wall.png")) {
        eprintln!("capture 05b failed: {e}");
        return ExitCode::FAILURE;
    }
    driver.set_mode(ModeChoice::Dark);

    // 06: Dark CSV Table Diff & Binary Inspector (`V3-D04`)
    driver.run_engine(EngineCommand::SelectWorkingFile("metrics.csv".to_owned()));
    if let Err(e) = driver.capture_png(&out_dir.join("06_dark_csv_diff.png")) {
        eprintln!("capture 06 failed: {e}");
        return ExitCode::FAILURE;
    }
    driver.run_engine(EngineCommand::SelectWorkingFile("checkpoints/unet_ep40.safetensors".to_owned()));
    if let Err(e) = driver.capture_png(&out_dir.join("06b_dark_binary_inspector.png")) {
        eprintln!("capture 06b failed: {e}");
        return ExitCode::FAILURE;
    }

    // 07: Dark & Light History + Visual DAG (`V3-D05` & `V3-L04`)
    driver.app_mut().set_sidebar_tab_for_automation(SidebarTab::History);
    driver.run_engine(EngineCommand::InspectRevision("1".to_owned()));
    driver.run_engine(EngineCommand::SelectHistoryFile { revision: "1".to_owned(), file_path: "raw_images/fundus_001.png".to_owned() });
    if let Err(e) = driver.capture_png(&out_dir.join("07_dark_history_dag.png")) {
        eprintln!("capture 07 failed: {e}");
        return ExitCode::FAILURE;
    }
    driver.set_mode(ModeChoice::Light);
    if let Err(e) = driver.capture_png(&out_dir.join("07b_light_history_dag.png")) {
        eprintln!("capture 07b failed: {e}");
        return ExitCode::FAILURE;
    }
    driver.set_mode(ModeChoice::Dark);

    // 08: Dark Unified Repository Sheet — Ignore & Sparse (`V3-P02`)
    driver.set_repo_tab(RepoTab::IgnoreSparse);
    if let Err(e) = driver.capture_png(&out_dir.join("08_dark_repo_ignore_sparse.png")) {
        eprintln!("capture 08 failed: {e}");
        return ExitCode::FAILURE;
    }

    // 09: Dark Unified Repository Sheet — Storage & Health + Server & Locks (`V3-P03`)
    driver.set_repo_tab(RepoTab::StorageHealth);
    if let Err(e) = driver.capture_png(&out_dir.join("09_dark_repo_storage_server.png")) {
        eprintln!("capture 09 failed: {e}");
        return ExitCode::FAILURE;
    }
    driver.set_repo_tab(RepoTab::ServerLocks);
    if let Err(e) = driver.capture_png(&out_dir.join("09b_dark_repo_server_locks.png")) {
        eprintln!("capture 09b failed: {e}");
        return ExitCode::FAILURE;
    }

    // 10: Light Settings — AI & MCP (`V3-P04`) & Appearance
    driver.set_mode(ModeChoice::Light);
    driver.set_settings_section(SettingsSection::AiMcp);
    if let Err(e) = driver.capture_png(&out_dir.join("10_light_settings_mcp.png")) {
        eprintln!("capture 10 failed: {e}");
        return ExitCode::FAILURE;
    }
    driver.set_settings_section(SettingsSection::Appearance);
    if let Err(e) = driver.capture_png(&out_dir.join("10b_light_settings_appearance.png")) {
        eprintln!("capture 10b failed: {e}");
        return ExitCode::FAILURE;
    }

    // 11: Dark Overlays — Repo Switcher & Command Palette (`V3-P05`)
    driver.set_mode(ModeChoice::Dark);
    driver.app_mut().set_surface_for_automation(WorkspaceSurface::Workbench);
    driver.app_mut().set_sidebar_tab_for_automation(SidebarTab::Changes);
    driver.run_engine(EngineCommand::SelectWorkingFile("scripts/preprocess.py".to_owned()));
    driver.set_overlays(true, true);
    if let Err(e) = driver.capture_png(&out_dir.join("11_dark_overlays_cmdk.png")) {
        eprintln!("capture 11 failed: {e}");
        return ExitCode::FAILURE;
    }
    driver.set_overlays(false, false);

    // 12: Dark Binary / Image Merge Conflict Visual Resolver (`V3-D06`)
    let conflict_dir = tmp.path().join("conflict-demo");
    let backend = CliJsonBackend::new(None, Some("researcher@lab".to_owned()));
    if backend
        .create_offline_repo(&CreateRepoRequest {
            target_dir: conflict_dir.clone(),
            repo_name: "conflict-demo".to_owned(),
            identity: "researcher@lab".to_owned(),
            loreignore_content: None,
        })
        .is_ok()
    {
        let img_p = conflict_dir.join("raw_images/retinal_scan.png");
        let _ = write_synthetic_fundus(&img_p, 0.0, 1);
        let _ = backend.status(&conflict_dir, true);
        let _ = backend.stage(&conflict_dir, &["raw_images/retinal_scan.png".to_owned()]);
        let _ = backend.commit(&conflict_dir, "Base retinal scan", &BTreeMap::new(), false, None);

        let _ = backend.branch_create(&conflict_dir, "exp/hdr-tone");
        let _ = backend.branch_switch(&conflict_dir, "exp/hdr-tone");
        let _ = write_synthetic_fundus(&img_p, 2.2, 2);
        let _ = backend.status(&conflict_dir, true);
        let _ = backend.stage(&conflict_dir, &["raw_images/retinal_scan.png".to_owned()]);
        let _ = backend.commit(&conflict_dir, "HDR tone mapping", &BTreeMap::new(), false, None);

        let _ = backend.branch_switch(&conflict_dir, "main");
        let _ = write_synthetic_fundus(&img_p, -1.2, 3);
        let _ = backend.status(&conflict_dir, true);
        let _ = backend.stage(&conflict_dir, &["raw_images/retinal_scan.png".to_owned()]);
        let _ = backend.commit(&conflict_dir, "Low-glare normalization", &BTreeMap::new(), false, None);

        driver.run_engine(EngineCommand::OpenRepo(conflict_dir));
        driver.app_mut().set_surface_for_automation(WorkspaceSurface::Workbench);
        driver.app_mut().set_sidebar_tab_for_automation(SidebarTab::Changes);
        driver.app_mut().set_image_mode_for_automation(ImageDiffMode::SideBySide);
        driver.run_engine(EngineCommand::MergeBranch { source: "exp/hdr-tone".to_owned(), message: None });
        if let Err(e) = driver.capture_png(&out_dir.join("12_dark_conflict_d06.png")) {
            eprintln!("capture 12 failed: {e}");
            return ExitCode::FAILURE;
        }
    }

    // 13: Simplified Chinese Light Welcome Hub
    driver.set_language(LanguagePref::Zh);
    driver.set_mode(ModeChoice::Light);
    driver.run_engine(EngineCommand::CloseRepo);
    driver.app_mut().set_surface_for_automation(WorkspaceSurface::Workbench);
    driver.app_mut().set_recent_repos_for_automation(vec![
        repo_dir.clone(),
        PathBuf::from("E:\\Projects\\ue5-biome-assets"),
        PathBuf::from("D:\\Datasets\\ct-liver-benchmark"),
    ]);
    if let Err(e) = driver.capture_png(&out_dir.join("13_zh_light_welcome.png")) {
        eprintln!("capture 13 failed: {e}");
        return ExitCode::FAILURE;
    }

    // 14: Simplified Chinese Light Text Diff Workbench
    driver.run_engine(EngineCommand::OpenRepo(repo_dir));
    driver.app_mut().set_sidebar_tab_for_automation(SidebarTab::Changes);
    driver.app_mut().set_composer_draft_for_automation(
        "对视网膜批次应用自适应 CLAHE 增强",
        "参数 clipLimit=2.4, tileGridSize=8x8；同步更新 metrics.csv。",
        Vec::new(),
    );
    driver.run_engine(EngineCommand::SelectWorkingFile("scripts/preprocess.py".to_owned()));
    if let Err(e) = driver.capture_png(&out_dir.join("14_zh_light_workbench.png")) {
        eprintln!("capture 14 failed: {e}");
        return ExitCode::FAILURE;
    }

    // 15: Simplified Chinese Deep Obsidian Dark Image Diff
    driver.set_mode(ModeChoice::Dark);
    driver.app_mut().set_image_mode_for_automation(ImageDiffMode::Swipe);
    driver.run_engine(EngineCommand::SelectWorkingFile("raw_images/fundus_001.png".to_owned()));
    if let Err(e) = driver.capture_png(&out_dir.join("15_zh_dark_image_diff.png")) {
        eprintln!("capture 15 failed: {e}");
        return ExitCode::FAILURE;
    }

    // 16: Simplified Chinese Light Settings → Appearance (Theme & Language)
    driver.set_mode(ModeChoice::Light);
    driver.set_settings_section(SettingsSection::Appearance);
    if let Err(e) = driver.capture_png(&out_dir.join("16_zh_light_settings.png")) {
        eprintln!("capture 16 failed: {e}");
        return ExitCode::FAILURE;
    }

    // 17: Simplified Chinese Light Read-Only DOCX Preview (via official craft-docx)
    driver.app_mut().set_surface_for_automation(WorkspaceSurface::Workbench);
    driver.app_mut().set_sidebar_tab_for_automation(SidebarTab::Changes);
    driver.run_engine(EngineCommand::SelectWorkingFile("docs/03_Cover_Letter.docx".to_owned()));
    if let Err(e) = driver.capture_png(&out_dir.join("17_zh_light_docx_preview.png")) {
        eprintln!("capture 17 failed: {e}");
        return ExitCode::FAILURE;
    }

    // 18: Simplified Chinese Light Redesigned File History Modal (long commit messages, zero overflow)
    driver.run_engine(EngineCommand::LoadFileHistory("docs/03_Cover_Letter.docx".to_owned()));
    if let Err(e) = driver.capture_png(&out_dir.join("18_zh_light_file_history_modal.png")) {
        eprintln!("capture 18 failed: {e}");
        return ExitCode::FAILURE;
    }

    // 19: Simplified Chinese Light Read-Only Markdown Preview (with 2D LaTeX equations)
    driver.app_mut().engine.file_history_modal = None;
    driver.run_engine(EngineCommand::SelectWorkingFile("scripts/lab_notes.md".to_owned()));
    if let Err(e) = driver.capture_png(&out_dir.join("19_zh_light_markdown_preview.png")) {
        eprintln!("capture 19 failed: {e}");
        return ExitCode::FAILURE;
    }

    // 20: Simplified Chinese Light 16:9 Dual-Pane Visual PPTX Canvas Diff (FigCraft v4 V4-S04)
    driver.run_engine(EngineCommand::SelectWorkingFile("docs/04_Lab_Seminar.pptx".to_owned()));
    if let Err(e) = driver.capture_png(&out_dir.join("20_zh_light_pptx_vdiff.png")) {
        eprintln!("capture 20 failed: {e}");
        return ExitCode::FAILURE;
    }

    // 21: Dark Mode Visual Structural DOCX Diff (FigCraft v4 V4-S02)
    driver.set_mode(ModeChoice::Dark);
    driver.run_engine(EngineCommand::SelectWorkingFile("docs/03_Cover_Letter.docx".to_owned()));
    if let Err(e) = driver.capture_png(&out_dir.join("21_zh_dark_docx_vdiff.png")) {
        eprintln!("capture 21 failed: {e}");
        return ExitCode::FAILURE;
    }

    // 22: Simplified Chinese Light Multi-Sheet Excel Values & Formula Diff (FigCraft v4 V4-S05)
    driver.set_mode(ModeChoice::Light);
    driver.run_engine(EngineCommand::SelectWorkingFile("docs/05_Ablation_Metrics.xlsx".to_owned()));
    if let Err(e) = driver.capture_png(&out_dir.join("22_zh_light_xlsx_vdiff.png")) {
        eprintln!("capture 22 failed: {e}");
        return ExitCode::FAILURE;
    }

    // 23: Simplified Chinese Light Branch Dropdown Menu (anchored under Branch breadcrumb)
    driver.app_mut().set_branch_dropdown_for_automation(true);
    if let Err(e) = driver.capture_png(&out_dir.join("23_zh_light_branch_dropdown.png")) {
        eprintln!("capture 23 failed: {e}");
        return ExitCode::FAILURE;
    }
    driver.app_mut().set_branch_dropdown_for_automation(false);

    // 24: Simplified Chinese Light 3-Island History & DAG Workbench (V5-L04)
    driver.app_mut().set_sidebar_tab_for_automation(SidebarTab::History);
    driver.run_engine(EngineCommand::RefreshHistory { limit: Some(100) });
    if let Some(first_rev) = driver.app_mut().engine.history.first().map(|r| r.revision.clone()) {
        driver.run_engine(EngineCommand::InspectRevision(first_rev));
    }
    if let Err(e) = driver.capture_png(&out_dir.join("24_zh_light_history_3island.png")) {
        eprintln!("capture 24 failed: {e}");
        return ExitCode::FAILURE;
    }

    // 25: Simplified Chinese Light Compact Command Palette (V5-P01)
    driver.app_mut().set_sidebar_tab_for_automation(SidebarTab::Changes);
    driver.run_engine(EngineCommand::SelectWorkingFile("docs/03_Cover_Letter.docx".to_owned()));
    driver.app_mut().set_overlays_for_automation(false, true);
    if let Err(e) = driver.capture_png(&out_dir.join("25_zh_light_cmd_palette.png")) {
        eprintln!("capture 25 failed: {e}");
        return ExitCode::FAILURE;
    }
    driver.app_mut().set_overlays_for_automation(false, false);

    // 26: Simplified Chinese Light Settings → Updates (Shared craft-updater + craft-shell-ui)
    driver.set_mode(ModeChoice::Light);
    driver.set_settings_section(SettingsSection::Updates);
    if let Err(e) = driver.capture_png(&out_dir.join("26_zh_light_settings_updates.png")) {
        eprintln!("capture 26 failed: {e}");
        return ExitCode::FAILURE;
    }

    eprintln!("Captured LoreCraft v5 QA screenshots in {}", out_dir.display());
    ExitCode::SUCCESS
}
