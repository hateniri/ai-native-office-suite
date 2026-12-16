use office_core::fonts::FontFile;

#[test]
fn body_file_accepts_only_the_four_exact_bundled_font_names() {
    for (name, font) in [
        ("NotoSansCJKjp-Regular.otf", FontFile::Sans),
        ("NotoSansCJKjp-Bold.otf", FontFile::SansBold),
        ("NotoSerifCJKjp-Regular.otf", FontFile::Serif),
        ("NotoSerifCJKjp-Bold.otf", FontFile::SerifBold),
    ] {
        assert_eq!(FontFile::body_file(name), Some(font));
    }
    for name in [
        "",
        "unknown.otf",
        "NotoSansJP-Regular.otf",
        "notosanscjkjp-regular.otf",
        "../NotoSansCJKjp-Regular.otf",
        "nested/../NotoSerifCJKjp-Bold.otf",
        "/fonts/NotoSansCJKjp-Regular.otf",
        "NotoSansCJKjp-Regular.otf?variant=unknown",
    ] {
        assert_eq!(FontFile::body_file(name), None, "{name}");
    }
}
