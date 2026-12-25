use super::*;
use serde_json::json;

fn riff(tag: &[u8; 4], bytes: &[u8]) -> Vec<u8> {
    let mut data = b"RIFF".to_vec();
    data.extend((12 + bytes.len() as u32).to_le_bytes());
    data.extend(b"WEBP");
    data.extend(tag);
    data.extend((bytes.len() as u32).to_le_bytes());
    data.extend(bytes);
    data
}

#[test]
fn headers_use_pixel_dimensions_and_truncated_data_is_rejected() {
    let jpeg = [
        0xff, 0xd8, 0xff, 0xe1, 0, 4, 1, 2, 0xff, 0xff, 0xc2, 0, 11, 8, 0, 5, 0, 7, 1, 1, 0x11, 0,
    ];
    let gif = b"GIF89a\x07\0\x05\0\0\0\0";
    let mut png = PNG.to_vec();
    png.extend(b"\0\0\0\rIHDR\0\0\0\x07\0\0\0\x05\x08\x06\0\0\0\0\0\0\0");
    for (ext, bytes) in [
        ("jpg", jpeg.to_vec()),
        ("GIF", gif.to_vec()),
        ("png", png),
        (
            "webp",
            riff(b"VP8 ", &[0, 0, 0, 0x9d, 1, 0x2a, 7, 0xc0, 5, 0x40]),
        ),
        ("webp", riff(b"VP8L", &[0x2f, 6, 0, 1, 0])),
        ("webp", riff(b"VP8X", &[0, 0, 0, 0, 6, 0, 0, 4, 0, 0])),
    ] {
        let name = format!("assets/fixture.{ext}");
        let mut images = Images::default();
        images.check(&name, &bytes).unwrap();
        assert_eq!(images.pixels, 35);
        for n in 0..bytes.len() {
            let error = images.check(&name, &bytes[..n]).unwrap_err();
            assert!(error.message.contains(&name) && error.message.contains("幅と高さ"));
        }
    }
}

#[test]
fn png_overflow_and_zero_dimensions_are_checked_without_decoding() {
    let mut bytes = PNG.to_vec();
    bytes.extend(b"\0\0\0\rIHDR");
    bytes.extend([255; 8]);
    bytes.extend([0; 9]);
    let mut images = Images::default();
    let err = images.check("assets/x.png", &bytes).unwrap_err();
    assert!(err.message.contains("18446744065119617025"));
    bytes[16..20].fill(0);
    assert!(images.check("assets/x.png", &bytes).is_err());
    assert_eq!(images.count, 0);
}

#[test]
fn mixed_tables_and_layout_count_only_stored_layout_cells() {
    let mut file = json!({"sheets":[
        {"kind":"table","rows":vec![0;10000],"columns":vec![0;39]},
        {"kind":"table","rows":vec![0;9999],"columns":[0]},
        {"kind":"layout","grid":{"rows":1000000,"columns":100},"cells":[0]}
    ]});
    structure("{}", Format::Jsheet, &file).unwrap();
    file["sheets"][2]["cells"] = json!([0, 1]);
    assert!(
        structure("{}", Format::Jsheet, &file)
            .unwrap_err()
            .message
            .contains("400001")
    );
}

#[test]
fn orphaned_images_in_all_three_containers_must_have_dimensions() {
    for bytes in [
        include_bytes!("../../../../tests/fixtures/invoice.jsheet").as_slice(),
        include_bytes!("../../../../tests/fixtures/proposal.jslide").as_slice(),
        include_bytes!("../../../../tests/fixtures/canonical/weekly-report.jmd").as_slice(),
    ] {
        let mut doc = crate::load(bytes).unwrap();
        let path = "assets/01J9Z3K7Q8M2N4P6R8T0V2X4Z0.png";
        doc.package_mut()
            .files
            .insert(path.into(), [42u8].as_slice().into());
        let raw = crate::save(&doc, crate::SaveMode::Package).unwrap();
        let err = crate::load(&raw).unwrap_err();
        assert_eq!(err.location, path);
        assert!(err.message.contains(path));
    }
}
