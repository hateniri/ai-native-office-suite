//! Small ownership boundary for the Cairo PDF surface and Pango layouts.
//! A layout owns its lines. The stream closure lives until the surface is destroyed.
use crate::Result;
use std::{
    ffi::{CStr, CString, c_char, c_double, c_int, c_uint, c_void},
    ptr, slice,
};

type Handle = *mut c_void;
type WriteFn = unsafe extern "C" fn(Handle, *const u8, c_uint) -> c_int;
const UNIT: f64 = 1024.0;

#[repr(C)]
#[derive(Default)]
struct Rectangle {
    x: c_int,
    y: c_int,
    width: c_int,
    height: c_int,
}

// Linux runtime packages expose the ABI sonames even without development symlinks.
#[cfg_attr(
    target_os = "linux",
    link(name = "libcairo.so.2", kind = "dylib", modifiers = "+verbatim")
)]
#[cfg_attr(not(target_os = "linux"), link(name = "cairo"))]
unsafe extern "C" {
    fn cairo_pdf_surface_create_for_stream(
        write: WriteFn,
        closure: Handle,
        width: c_double,
        height: c_double,
    ) -> Handle;
    fn cairo_pdf_surface_set_size(surface: Handle, width: c_double, height: c_double);
    fn cairo_pdf_surface_set_metadata(surface: Handle, key: c_int, value: *const c_char);
    fn cairo_pdf_surface_restrict_to_version(surface: Handle, version: c_int);
    fn cairo_surface_status(surface: Handle) -> c_int;
    fn cairo_surface_finish(surface: Handle);
    fn cairo_surface_destroy(surface: Handle);
    fn cairo_create(surface: Handle) -> Handle;
    fn cairo_destroy(cr: Handle);
    fn cairo_status(cr: Handle) -> c_int;
    fn cairo_status_to_string(status: c_int) -> *const c_char;
    fn cairo_save(cr: Handle);
    fn cairo_restore(cr: Handle);
    fn cairo_translate(cr: Handle, x: c_double, y: c_double);
    fn cairo_scale(cr: Handle, x: c_double, y: c_double);
    fn cairo_set_source_rgb(cr: Handle, r: c_double, g: c_double, b: c_double);
    fn cairo_rectangle(cr: Handle, x: c_double, y: c_double, w: c_double, h: c_double);
    fn cairo_fill(cr: Handle);
    fn cairo_move_to(cr: Handle, x: c_double, y: c_double);
    fn cairo_show_page(cr: Handle);
}

#[cfg_attr(
    target_os = "linux",
    link(
        name = "libpangocairo-1.0.so.0",
        kind = "dylib",
        modifiers = "+verbatim"
    )
)]
#[cfg_attr(not(target_os = "linux"), link(name = "pangocairo-1.0"))]
unsafe extern "C" {
    fn pango_cairo_create_layout(cr: Handle) -> Handle;
    fn pango_cairo_context_set_resolution(context: Handle, dpi: c_double);
    fn pango_cairo_show_layout_line(cr: Handle, line: Handle);
}

#[cfg_attr(
    target_os = "linux",
    link(name = "libpango-1.0.so.0", kind = "dylib", modifiers = "+verbatim")
)]
#[cfg_attr(not(target_os = "linux"), link(name = "pango-1.0"))]
unsafe extern "C" {
    fn pango_layout_get_context(layout: Handle) -> Handle;
    fn pango_context_list_families(context: Handle, families: *mut *mut Handle, n: *mut c_int);
    fn pango_font_family_get_name(family: Handle) -> *const c_char;
    fn pango_language_from_string(language: *const c_char) -> Handle;
    fn pango_context_set_language(context: Handle, language: Handle);
    fn pango_layout_set_width(layout: Handle, width: c_int);
    fn pango_layout_set_wrap(layout: Handle, wrap: c_int);
    fn pango_layout_set_markup(layout: Handle, markup: *const c_char, length: c_int);
    fn pango_layout_get_unknown_glyphs_count(layout: Handle) -> c_int;
    fn pango_layout_get_line_count(layout: Handle) -> c_int;
    fn pango_layout_get_line_readonly(layout: Handle, index: c_int) -> Handle;
    fn pango_layout_line_get_extents(line: Handle, ink: *mut Rectangle, logical: *mut Rectangle);
    fn pango_layout_line_get_start_index(line: Handle) -> c_int;
    fn pango_layout_line_get_length(line: Handle) -> c_int;
    fn pango_layout_line_index_to_x(line: Handle, index: c_int, trailing: c_int, x: *mut c_int);
}

#[cfg_attr(
    target_os = "linux",
    link(name = "libgobject-2.0.so.0", kind = "dylib", modifiers = "+verbatim")
)]
#[cfg_attr(not(target_os = "linux"), link(name = "gobject-2.0"))]
unsafe extern "C" {
    fn g_object_unref(object: Handle);
}
#[cfg_attr(
    target_os = "linux",
    link(name = "libglib-2.0.so.0", kind = "dylib", modifiers = "+verbatim")
)]
#[cfg_attr(not(target_os = "linux"), link(name = "glib-2.0"))]
unsafe extern "C" {
    fn g_free(memory: Handle);
}

unsafe extern "C" fn write(closure: Handle, data: *const u8, len: c_uint) -> c_int {
    if len == 0 {
        return 0;
    }
    // Cairo calls synchronously with exactly len readable bytes. The boxed
    // vector never moves and no Rust code accesses it during a Cairo call.
    let bytes = unsafe { &mut *closure.cast::<Vec<u8>>() };
    if bytes.try_reserve(len as usize).is_err() {
        return 11;
    } // CAIRO_STATUS_WRITE_ERROR
    bytes.extend_from_slice(unsafe { slice::from_raw_parts(data, len as usize) });
    0
}

fn check(status: c_int) -> Result<()> {
    if status == 0 {
        return Ok(());
    }
    let reason = unsafe { CStr::from_ptr(cairo_status_to_string(status)) };
    Err(format!("PDF 描画エラー: {}", reason.to_string_lossy()).into())
}

pub(crate) struct Pdf {
    surface: Handle,
    cr: Handle,
    // Cairo holds a pointer to this Vec header, not to its reallocatable buffer.
    #[allow(clippy::box_collection)]
    bytes: Box<Vec<u8>>,
}

impl Pdf {
    pub fn new(title: &str, subject: &str) -> Result<Self> {
        let title = CString::new(title)?;
        let subject = CString::new(subject)?;
        let mut bytes = Box::new(Vec::<u8>::new());
        unsafe {
            let surface = cairo_pdf_surface_create_for_stream(
                write,
                ptr::from_mut(&mut *bytes).cast(),
                1.0,
                1.0,
            );
            let cr = cairo_create(surface);
            let pdf = Self { surface, cr, bytes };
            check(cairo_surface_status(surface))?;
            check(cairo_status(cr))?;
            cairo_pdf_surface_restrict_to_version(surface, 0); // PDF 1.4
            cairo_pdf_surface_set_metadata(surface, 0, title.as_ptr()); // Title
            cairo_pdf_surface_set_metadata(surface, 2, subject.as_ptr()); // Subject
            cairo_pdf_surface_set_metadata(surface, 4, c"office-pdf".as_ptr()); // Creator
            cairo_pdf_surface_set_metadata(surface, 5, c"".as_ptr()); // suppress generated CreationDate
            Ok(pdf)
        }
    }
    pub fn set_archive_metadata(&self, author: Option<&str>, at: &str) -> Result<()> {
        let date = CString::new(at)?;
        let author = author.map(CString::new).transpose()?;
        unsafe {
            if let Some(author) = &author {
                cairo_pdf_surface_set_metadata(self.surface, 1, author.as_ptr()); // Author
            }
            cairo_pdf_surface_set_metadata(self.surface, 5, date.as_ptr()); // CreationDate
            check(cairo_surface_status(self.surface))
        }
    }
    fn empty_layout(&self) -> Result<Layout> {
        let raw = unsafe { pango_cairo_create_layout(self.cr) };
        if raw.is_null() {
            return Err("テキストの組版を開始できません。".into());
        }
        Ok(Layout(raw))
    }
    pub fn font_families(&self) -> Result<Vec<String>> {
        let layout = self.empty_layout()?;
        let (mut families, mut count) = (ptr::null_mut(), 0);
        unsafe {
            pango_context_list_families(
                pango_layout_get_context(layout.0),
                &mut families,
                &mut count,
            );
            if count == 0 {
                return Ok(Vec::new());
            }
            let names = slice::from_raw_parts(families, count as usize)
                .iter()
                .map(|family| {
                    CStr::from_ptr(pango_font_family_get_name(*family))
                        .to_string_lossy()
                        .into_owned()
                })
                .collect();
            g_free(families.cast());
            Ok(names)
        }
    }
    pub fn layout(&self, markup: &str, width: Option<f64>) -> Result<Layout> {
        let n = c_int::try_from(markup.len())?;
        let layout = self.empty_layout()?;
        unsafe {
            let ctx = pango_layout_get_context(layout.0);
            pango_cairo_context_set_resolution(ctx, 72.0);
            pango_context_set_language(ctx, pango_language_from_string(c"ja".as_ptr()));
            pango_layout_set_width(layout.0, width.map_or(-1, |w| (w * UNIT).round() as c_int));
            pango_layout_set_wrap(layout.0, 2); // PANGO_WRAP_WORD_CHAR
            pango_layout_set_markup(layout.0, markup.as_ptr().cast(), n);
            if pango_layout_get_unknown_glyphs_count(layout.0) != 0 {
                return Err("指定の Noto 日本語フォントで表示できない文字があります。".into());
            }
        }
        Ok(layout)
    }
    pub fn page(&self, w: f64, h: f64, x: f64, y: f64, scale: f64) {
        unsafe {
            cairo_pdf_surface_set_size(self.surface, w, h);
            cairo_save(self.cr);
            cairo_translate(self.cr, x, y);
            cairo_scale(self.cr, scale, scale);
        }
    }
    pub fn color(&self, rgb: [f64; 3]) {
        unsafe {
            cairo_set_source_rgb(self.cr, rgb[0], rgb[1], rgb[2]);
        }
    }
    pub fn rect(&self, x: f64, y: f64, w: f64, h: f64) {
        unsafe {
            cairo_rectangle(self.cr, x, y, w, h);
            cairo_fill(self.cr);
        }
    }
    pub fn line(&self, layout: &Layout, index: usize, x: f64, baseline: f64) {
        unsafe {
            cairo_move_to(self.cr, x, baseline);
            pango_cairo_show_layout_line(self.cr, layout.line(index));
        }
    }
    pub fn end_page(&self) -> Result<()> {
        unsafe {
            cairo_restore(self.cr);
            cairo_show_page(self.cr);
            check(cairo_status(self.cr))
        }
    }
    pub fn finish(mut self) -> Result<Vec<u8>> {
        unsafe {
            cairo_surface_finish(self.surface);
            check(cairo_surface_status(self.surface))?;
        }
        Ok(std::mem::take(&mut *self.bytes))
    }
}
impl Drop for Pdf {
    fn drop(&mut self) {
        unsafe {
            cairo_destroy(self.cr);
            cairo_surface_destroy(self.surface);
        }
    }
}

pub(crate) struct Layout(Handle);
pub(crate) struct Metrics {
    pub width: f64,
    pub ascent: f64,
    pub height: f64,
    pub start: i32,
    pub end: i32,
}
impl Layout {
    fn line(&self, index: usize) -> Handle {
        let line = unsafe { pango_layout_get_line_readonly(self.0, index as c_int) };
        assert!(!line.is_null(), "Pango line index out of bounds");
        line
    }
    pub fn count(&self) -> usize {
        unsafe { pango_layout_get_line_count(self.0) as usize }
    }
    pub fn metrics(&self, index: usize) -> Metrics {
        let line = self.line(index);
        let mut r = Rectangle::default();
        unsafe {
            pango_layout_line_get_extents(line, ptr::null_mut(), &mut r);
            let start = pango_layout_line_get_start_index(line);
            Metrics {
                width: f64::from(r.width) / UNIT,
                ascent: -f64::from(r.y) / UNIT,
                height: f64::from(r.height) / UNIT,
                start,
                end: start + pango_layout_line_get_length(line),
            }
        }
    }
    pub fn x(&self, index: usize, byte: i32) -> f64 {
        let mut x = 0;
        unsafe {
            pango_layout_line_index_to_x(self.line(index), byte, 0, &mut x);
        }
        f64::from(x) / UNIT
    }
}
impl Drop for Layout {
    fn drop(&mut self) {
        unsafe {
            g_object_unref(self.0);
        }
    }
}
