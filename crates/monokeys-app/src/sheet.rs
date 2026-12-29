use monokeys_core::domain::layout::{Control, Definition, Placement};
use objc2_core_foundation::{
    CFAttributedString, CFDictionary, CFRetained, CFString, CFURL, CGFloat, CGPoint, CGRect, CGSize,
};
use objc2_core_graphics::{
    CGColorSpace, CGContext, CGImageAlphaInfo, CGPDFContextBeginPage, CGPDFContextClose,
    CGPDFContextCreateWithURL, CGPDFContextEndPage, CGPath,
};
use objc2_core_text::{
    CTFont, CTFontUIFontType, CTLine, kCTFontAttributeName,
    kCTForegroundColorFromContextAttributeName,
};
use std::{
    ffi::c_void,
    io,
    path::Path,
    ptr::{NonNull, null, null_mut},
};

const PAGE: (CGFloat, CGFloat) = (842., 595.);
const LAYERS_PER_PAGE: usize = 2;
const MARGIN: CGFloat = 28.;
const TITLE_UNITS: CGFloat = 0.9;
const GAP_UNITS: CGFloat = 0.4;
const PICTURE_UNIT: CGFloat = 92.;
const PICTURE_MARGIN: CGFloat = 60.;

type Color = (CGFloat, CGFloat, CGFloat);

const INK: Color = (0.1, 0.1, 0.13);
const FAINT: Color = (0.45, 0.45, 0.5);
const OUTLINE: Color = (0.72, 0.72, 0.76);
const PAPER: Color = (1., 1., 1.);

pub struct SheetLayer {
    pub title: String,
    pub tint: Option<(f32, f32, f32)>,
    pub keys: Vec<SheetKey>,
}

pub struct SheetKey {
    pub placement: Placement,
    pub tap: String,
    pub hold: Option<String>,
}

pub struct Sheet {
    pub keyboard: String,
    pub size: (f32, f32),
    pub layers: Vec<SheetLayer>,
}

unsafe extern "C-unwind" {
    fn CGBitmapContextCreate(
        data: *mut c_void,
        width: usize,
        height: usize,
        bits_per_component: usize,
        bytes_per_row: usize,
        space: Option<&CGColorSpace>,
        info: u32,
    ) -> Option<NonNull<CGContext>>;
}

fn refused() -> io::Error {
    io::Error::other("macOS could not create the drawing")
}

struct Pen<'a>(&'a CGContext);

impl Pen<'_> {
    fn fill(&self, (red, green, blue): Color) {
        CGContext::set_rgb_fill_color(Some(self.0), red, green, blue, 1.);
    }

    fn turned(&self, (x, y): (CGFloat, CGFloat), degrees: CGFloat, draw: impl FnOnce(&Self)) {
        CGContext::save_g_state(Some(self.0));
        CGContext::translate_ctm(Some(self.0), x, y);
        CGContext::rotate_ctm(Some(self.0), degrees.to_radians());
        draw(self);
        CGContext::restore_g_state(Some(self.0));
    }

    fn cap(&self, width: CGFloat, height: CGFloat, radius: CGFloat, line: CGFloat) {
        let area = CGRect::new(
            CGPoint::new(-width / 2., -height / 2.),
            CGSize::new(width, height),
        );
        let radius = radius.min(width / 2.).min(height / 2.);
        let path = unsafe { CGPath::with_rounded_rect(area, radius, radius, null()) };
        let (red, green, blue) = OUTLINE;
        CGContext::set_rgb_stroke_color(Some(self.0), red, green, blue, 1.);
        CGContext::set_line_width(Some(self.0), line);
        CGContext::add_path(Some(self.0), Some(&path));
        CGContext::stroke_path(Some(self.0));
    }

    fn write(
        &self,
        text: &str,
        (x, y): (CGFloat, CGFloat),
        size: CGFloat,
        room: Option<CGFloat>,
        color: Color,
    ) {
        let Some((line, width)) = typeset(text, size) else {
            return;
        };
        let shrink = room.map_or(1., |room| (room / width.max(1.)).min(1.));
        let left = if room.is_some() {
            x - width * shrink / 2.
        } else {
            x
        };
        self.fill(color);
        CGContext::save_g_state(Some(self.0));
        CGContext::translate_ctm(Some(self.0), left, y + size * shrink * 0.36);
        CGContext::scale_ctm(Some(self.0), shrink, -shrink);
        CGContext::set_text_position(Some(self.0), 0., 0.);
        unsafe { line.draw(self.0) };
        CGContext::restore_g_state(Some(self.0));
    }

    fn layer(&self, layer: &SheetLayer, (left, top): (CGFloat, CGFloat), unit: CGFloat) {
        let middle = top + unit * TITLE_UNITS / 2.;
        let mut text_left = left;
        if let Some((red, green, blue)) = layer.tint {
            let side = unit * 0.3;
            self.fill((red.into(), green.into(), blue.into()));
            let area = CGRect::new(
                CGPoint::new(left, middle - side / 2.),
                CGSize::new(side, side),
            );
            CGContext::fill_rect(Some(self.0), area);
            text_left += side * 1.6;
        }
        self.write(&layer.title, (text_left, middle), unit * 0.42, None, INK);
        let top = top + unit * TITLE_UNITS;
        for key in &layer.keys {
            let placement = key.placement;
            let (width, height) = (
                CGFloat::from(placement.width) * unit - unit * 0.08,
                CGFloat::from(placement.height) * unit - unit * 0.08,
            );
            let center = (
                left + CGFloat::from(placement.center_x) * unit,
                top + CGFloat::from(placement.center_y) * unit,
            );
            let radius = match placement.control {
                Control::Key { .. } => unit * 0.16,
                Control::Encoder { .. } => unit,
            };
            self.turned(center, placement.rotation.into(), |pen| {
                pen.cap(width, height, radius, unit * 0.02)
            });
            let room = Some(unit * 0.8);
            let lift = if key.hold.is_some() { unit * 0.12 } else { 0. };
            self.write(
                &key.tap,
                (center.0, center.1 - lift),
                unit * 0.27,
                room,
                INK,
            );
            if let Some(hold) = &key.hold {
                let below = (center.0, center.1 + unit * 0.24);
                self.write(hold, below, unit * 0.17, room, FAINT);
            }
        }
    }
}

fn typeset(text: &str, size: CGFloat) -> Option<(CFRetained<CTLine>, CGFloat)> {
    unsafe {
        let font = CTFont::new_ui_font_for_language(CTFontUIFontType::System, size, None)?;
        let from_context = objc2_core_foundation::CFBoolean::new(true);
        let attributes = CFDictionary::<CFString, objc2_core_foundation::CFType>::from_slices(
            &[
                kCTFontAttributeName,
                kCTForegroundColorFromContextAttributeName,
            ],
            &[font.as_ref(), from_context.as_ref()],
        );
        let text = CFString::from_str(text);
        let styled = CFAttributedString::new(None, Some(&text), Some(attributes.as_opaque()))?;
        let line = CTLine::with_attributed_string(&styled);
        let width = line.typographic_bounds(null_mut(), null_mut(), null_mut());
        Some((line, width))
    }
}

impl Sheet {
    pub fn keys(
        definition: &Definition,
        legend: impl Fn(Control) -> (String, Option<String>),
    ) -> Vec<SheetKey> {
        let keys = definition.placements.iter().map(|placement| {
            let (tap, hold) = legend(placement.control);
            SheetKey {
                placement: *placement,
                tap,
                hold,
            }
        });
        keys.collect()
    }

    fn block_units(&self) -> CGFloat {
        CGFloat::from(self.size.1) + TITLE_UNITS + GAP_UNITS
    }

    pub fn write(&self, path: &Path) -> io::Result<()> {
        let is_picture = path
            .extension()
            .is_some_and(|kind| kind.eq_ignore_ascii_case("png"));
        if is_picture {
            self.write_picture(path)
        } else {
            self.write_document(path)
        }
    }

    fn write_document(&self, path: &Path) -> io::Result<()> {
        let (width, height) = PAGE;
        let area = CGRect::new(CGPoint::new(0., 0.), CGSize::new(width, height));
        let url = CFURL::from_file_path(path).ok_or_else(refused)?;
        let context =
            unsafe { CGPDFContextCreateWithURL(Some(&url), &area, None) }.ok_or_else(refused)?;
        let tallest = (height - 2. * MARGIN) / (LAYERS_PER_PAGE as CGFloat * self.block_units());
        let unit = ((width - 2. * MARGIN) / CGFloat::from(self.size.0)).min(tallest);
        let left = (width - CGFloat::from(self.size.0) * unit) / 2.;
        for page in self.layers.chunks(LAYERS_PER_PAGE) {
            unsafe { CGPDFContextBeginPage(Some(&context), None) };
            CGContext::translate_ctm(Some(&context), 0., height);
            CGContext::scale_ctm(Some(&context), 1., -1.);
            let mut top = MARGIN;
            for layer in page {
                Pen(&context).layer(layer, (left, top), unit);
                top += self.block_units() * unit;
            }
            let footer = (left, height - MARGIN / 2.);
            Pen(&context).write(&self.keyboard, footer, 8., None, FAINT);
            CGPDFContextEndPage(Some(&context));
        }
        CGPDFContextClose(Some(&context));
        drop(context);
        std::fs::metadata(path).map(|_| ())
    }

    fn write_picture(&self, path: &Path) -> io::Result<()> {
        let unit = PICTURE_UNIT;
        let width = CGFloat::from(self.size.0) * unit + 2. * PICTURE_MARGIN;
        let blocks = self.block_units() * unit * self.layers.len() as CGFloat;
        let height = blocks + 2. * PICTURE_MARGIN;
        let (columns, rows) = (width.ceil() as usize, height.ceil() as usize);
        let mut pixels = vec![0_u8; columns * rows * 4];
        let space = CGColorSpace::new_device_rgb().ok_or_else(refused)?;
        let context = unsafe {
            CGBitmapContextCreate(
                pixels.as_mut_ptr().cast(),
                columns,
                rows,
                8,
                columns * 4,
                Some(&space),
                CGImageAlphaInfo::PremultipliedLast.0,
            )
            .map(|context| CFRetained::from_raw(context))
        }
        .ok_or_else(refused)?;
        CGContext::translate_ctm(Some(&context), 0., rows as CGFloat);
        CGContext::scale_ctm(Some(&context), 1., -1.);
        let pen = Pen(&context);
        pen.fill(PAPER);
        let page = CGSize::new(columns as CGFloat, rows as CGFloat);
        CGContext::fill_rect(Some(&context), CGRect::new(CGPoint::new(0., 0.), page));
        let mut top = PICTURE_MARGIN;
        for layer in &self.layers {
            pen.layer(layer, (PICTURE_MARGIN, top), unit);
            top += self.block_units() * unit;
        }
        drop(context);
        image::RgbaImage::from_raw(columns as u32, rows as u32, pixels)
            .ok_or_else(refused)?
            .save_with_format(path, image::ImageFormat::Png)
            .map_err(io::Error::other)
    }
}
