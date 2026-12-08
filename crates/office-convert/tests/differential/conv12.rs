//! Fixed OOXML expectations and location-sensitive regression checks for CONV-12.
use super::{
    Result, Workbook, differences, layout, locations, notices, oracle, synthetic_workbooks,
};
use office_convert::ir::{Style, Value};
use std::{collections::BTreeMap, fs, rc::Rc};

fn matched_fixture(temp: &tempfile::TempDir, name: &str) -> Result<(Workbook, Workbook)> {
    let bytes = fs::read(temp.path().join(name))?;
    let expected = oracle::read(&bytes)?;
    let actual = layout(&bytes)?;
    let clean = differences(&actual, &expected);
    assert!(
        clean.groups().into_iter().all(<[_]>::is_empty),
        "{name}: {clean:?}"
    );
    Ok((actual, expected))
}

#[test]
fn inherited_appearance_and_conditional_fill() -> Result<()> {
    let temp = synthetic_workbooks()?;
    let (mut actual, expected) = matched_fixture(&temp, "appearance.xlsx")?;
    let cells = &expected.sheets[0].cells;
    let (a, b, c) = (&cells["A1"].style, &cells["B1"].style, &cells["C1"].style);
    assert_eq!(
        (
            a.font.name.as_deref(),
            a.font.size,
            a.font.bold,
            a.font.italic
        ),
        (Some("明朝 & Co"), Some(13.25), true, false)
    );
    assert_eq!(
        (
            b.font.name.as_deref(),
            b.font.size,
            b.font.bold,
            b.font.italic
        ),
        (Some("Sans"), Some(9.), false, true)
    );
    assert_eq!(a.fill.pattern.as_deref(), Some("darkGrid"));
    assert_eq!(
        a.fill.foreground,
        BTreeMap::from([
            ("theme".into(), "4".into()),
            ("tint".into(), "-0.25".into())
        ])
    );
    assert_eq!(
        a.fill.background,
        BTreeMap::from([("rgb".into(), "FF123456".into())])
    );
    assert_eq!(b.fill.pattern.as_deref(), Some("solid"));
    assert_eq!(
        b.fill.foreground,
        BTreeMap::from([("indexed".into(), "13".into())])
    );
    assert_eq!(
        b.fill.background,
        BTreeMap::from([("auto".into(), "1".into())])
    );
    assert_eq!(c.fill.pattern.as_deref(), Some("linear"));
    assert_eq!(cells["D1"].style.fill.pattern.as_deref(), Some("path"));
    let position = |s: &Style, horizontal, vertical, wrap, indent| {
        assert_eq!(
            (
                s.alignment.horizontal.as_deref(),
                s.alignment.vertical.as_deref(),
                s.alignment.wrap_text,
                s.alignment.indent
            ),
            (horizontal, vertical, wrap, indent)
        );
    };
    position(a, Some("left"), Some("distributed"), true, Some(2));
    position(b, Some("right"), Some("top"), false, Some(0));
    position(c, None, Some("center"), false, None);
    position(
        &cells["D1"].style,
        Some("centerContinuous"),
        None,
        true,
        None,
    );
    assert_eq!(cells["E1"].style, cells["A2"].style);
    assert_eq!(cells["B1"].style, cells["B2"].style);
    assert_eq!(
        notices(&expected.warnings),
        BTreeMap::from([(
            ("data/grid.xml#B1", "conditional_formatting"),
            vec![("warning", "conditional formatting")]
        )])
    );

    let cells = &mut actual.sheets[0].cells;
    Rc::make_mut(&mut cells.get_mut("A1").unwrap().style)
        .font
        .bold = false;
    Rc::make_mut(&mut cells.get_mut("B1").unwrap().style)
        .fill
        .foreground
        .clear();
    Rc::make_mut(&mut cells.get_mut("B2").unwrap().style)
        .alignment
        .indent = None;
    Rc::make_mut(&mut cells.get_mut("C1").unwrap().style)
        .alignment
        .vertical = None;
    let diffs = differences(&actual, &expected);
    assert_eq!(locations(&diffs.fonts), ["表!A1 font"]);
    assert_eq!(locations(&diffs.fills), ["表!B1 fill"]);
    assert_eq!(
        locations(&diffs.alignments),
        ["表!B2 alignment", "表!C1 alignment"]
    );
    Ok(())
}

#[test]
fn image_identity_and_native_anchor_coordinates() -> Result<()> {
    use office_convert::ir::Marker;
    let temp = synthetic_workbooks()?;
    let (mut actual, expected) = matched_fixture(&temp, "stamps.xlsx")?;
    let images = &expected.sheets[0].images;
    let point = |m: &Marker| (m.cell.clone(), m.column_offset, m.row_offset);
    let start = Some(("B4".to_owned(), 2, 4));
    let end = Some(("E10".to_owned(), 12, 11));
    let anchors = [
        (
            "assets/seal.png",
            "twoCellAnchor",
            start.clone(),
            end,
            None,
            None,
        ),
        (
            "assets/seal.png",
            "oneCellAnchor",
            start,
            None,
            None,
            Some([24000, 48000]),
        ),
        (
            "assets/seal.png",
            "absoluteAnchor",
            None,
            None,
            Some([1, 2]),
            Some([3, 4]),
        ),
        (
            "assets/mark.png",
            "twoCellAnchor",
            Some(("AA1".to_owned(), 0, 0)),
            Some(("XFD1048576".to_owned(), 42, 17)),
            None,
            None,
        ),
    ];
    assert_eq!(images.len(), anchors.len());
    for (image, wanted) in images.iter().zip(anchors) {
        let a = &image.anchor;
        assert_eq!(
            (
                image.part.as_str(),
                a.kind.as_str(),
                a.from.as_ref().map(point),
                a.to.as_ref().map(point),
                a.position,
                a.extent
            ),
            wanted
        );
    }
    assert_eq!(images[0].sha256, images[2].sha256);
    assert_ne!(images[0].sha256, images[3].sha256);
    let images = &mut actual.sheets[0].images;
    images[0].anchor.to.as_mut().unwrap().column_offset += 1;
    images[1].anchor.extent = None;
    images[2].anchor.position = Some([2, 1]);
    images[3].part = "assets/seal.png".into();
    let diffs = differences(&actual, &expected);
    assert_eq!(
        locations(&diffs.anchors),
        ["表 image[1]", "表 image[2]", "表 image[3]", "表 image[4]"]
    );
    Ok(())
}

#[test]
fn recoverable_warnings_include_source_payload_and_multiplicity() -> Result<()> {
    let temp = synthetic_workbooks()?;
    let (mut actual, expected) = matched_fixture(&temp, "warnings.xlsx")?;
    let cells = &expected.sheets[0].cells;
    assert_eq!(cells["A1"].value, Value::String("A&B".into()));
    assert_eq!(&*cells["A1"].number_format, "General");
    let wanted = BTreeMap::from([
        (
            ("data/chart.xml", "unsupported_sheet"),
            vec![(
                "warning",
                "http://purl.oclc.org/ooxml/officeDocument/relationships/chartsheet",
            )],
        ),
        (
            ("data/chart.xml", "unknown_part"),
            vec![(
                "warning",
                "unrendered package part (application/vnd.openxmlformats-officedocument.spreadsheetml.chartsheet+xml)",
            )],
        ),
        (
            ("data/grid.xml#A1", "data_validation"),
            vec![("warning", "data validation"); 2],
        ),
        (
            ("data/grid.xml#A1", "unknown_cell_type"),
            vec![("warning", "vendorText")],
        ),
        (
            ("data/grid.xml#B1", "unknown_function"),
            vec![("warning", "_xlfn.FOO")],
        ),
        (
            ("data/grid.xml#B2", "unknown_function"),
            vec![("warning", "_xlfn.FOO")],
        ),
        (
            ("formats/detail.xml#cellXfs/1", "unknown_number_format"),
            vec![("warning", "unknown numFmtId 777")],
        ),
        (
            ("forms/book.xml#_xlnm.Print_Area", "unresolved_print_area"),
            vec![("warning", "Missing!$B$2")],
        ),
        (
            ("unused.xml", "drawing"),
            vec![(
                "warning",
                "unrendered package part (application/vnd.openxmlformats-officedocument.drawing+xml)",
            )],
        ),
    ]);
    assert_eq!(notices(&expected.warnings), wanted);
    actual.warnings.reverse();
    assert!(differences(&actual, &expected).warnings.is_empty());
    let duplicate = actual
        .warnings
        .iter()
        .position(|w| w.code == "data_validation")
        .unwrap();
    actual.warnings.remove(duplicate);
    for w in &mut actual.warnings {
        match w.code {
            "unknown_cell_type" => w.severity = "error",
            "unknown_number_format" => w.message.clear(),
            "unknown_function" if w.location.ends_with("#B2") => {
                w.location = "data/grid.xml#C2".into()
            }
            _ => (),
        }
    }
    let diffs = differences(&actual, &expected);
    assert_eq!(
        locations(&diffs.warnings),
        [
            "data/grid.xml#A1 warning[data_validation]",
            "data/grid.xml#A1 warning[unknown_cell_type]",
            "data/grid.xml#B2 warning[unknown_function]",
            "data/grid.xml#C2 warning[unknown_function]",
            "formats/detail.xml#cellXfs/1 warning[unknown_number_format]"
        ]
    );
    Ok(())
}
