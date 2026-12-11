//! Renders tray icons: a short text (the battery percentage) in a status colour,
//! optionally below a symbol for the device type.

use std::ptr;

use windows_sys::Win32::Foundation::{RECT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLIP_DEFAULT_PRECIS, CreateBitmap,
    CreateCompatibleDC, CreateDIBSection, CreateFontW, DEFAULT_CHARSET, DIB_RGB_COLORS, DT_CENTER,
    DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, FW_BOLD, FW_NORMAL,
    GdiFlush, GetDC, GetTextExtentPoint32W, HDC, HFONT, OUT_DEFAULT_PRECIS, ReleaseDC,
    SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};

use crate::devices::DeviceKind;
use crate::util::wide;

/// Text colour as 0xRRGGBB.
pub type Rgb = u32;

pub const GREEN: Rgb = 0x004C_D964;
pub const AMBER: Rgb = 0x00FF_B020;
pub const RED: Rgb = 0x00FF_453A;
pub const BLUE: Rgb = 0x0040_A8FF;
pub const GRAY: Rgb = 0x009A_9A9A;

const TEXT_FACE: &str = "Segoe UI";
/// Icon font that ships with Windows 10 and 11.
const SYMBOL_FACE: &str = "Segoe MDL2 Assets";
const MIN_EM: i32 = 6;

/// The Segoe MDL2 Assets symbol for a device type, if there is a fitting one.
pub fn kind_symbol(kind: DeviceKind) -> Option<char> {
    match kind {
        DeviceKind::Mouse => Some('\u{E962}'),
        DeviceKind::Keyboard => Some('\u{E765}'),
        DeviceKind::Gamepad => Some('\u{E7FC}'),
        DeviceKind::Headset => Some('\u{E7F6}'),
        DeviceKind::Other => None,
    }
}

/// Draws `text` centred on a transparent square icon of `size` pixels, below `symbol`
/// when one is given. Returns `None` if GDI runs out of resources.
pub fn render(text: &str, symbol: Option<char>, color: Rgb, size: i32) -> Option<HICON> {
    let size = size.max(16);
    // SAFETY: a null window means the screen DC; it is released at the end of `render_on`.
    let screen = unsafe { GetDC(ptr::null_mut()) };
    if screen.is_null() {
        return None;
    }
    let icon = render_on(screen, text, symbol, color, size);
    // SAFETY: `screen` came from GetDC above.
    unsafe { ReleaseDC(ptr::null_mut(), screen) };
    icon
}

fn render_on(
    screen: HDC,
    text: &str,
    symbol: Option<char>,
    color: Rgb,
    size: i32,
) -> Option<HICON> {
    let header = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: size,
        // Negative height: top-down rows, so pixel (x, y) is at index y * size + x.
        biHeight: -size,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB,
        ..Default::default()
    };
    let info = BITMAPINFO {
        bmiHeader: header,
        ..Default::default()
    };
    let mut bits: *mut core::ffi::c_void = ptr::null_mut();
    // SAFETY: `info` describes a 32-bit top-down DIB; `bits` receives its pixel pointer.
    let color_bmp =
        unsafe { CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits, ptr::null_mut(), 0) };
    if color_bmp.is_null() || bits.is_null() {
        return None;
    }
    // SAFETY: creates a 1-bpp all-zero mask; the alpha channel drives transparency instead.
    let mask_bmp = unsafe { CreateBitmap(size, size, 1, 1, ptr::null()) };
    // SAFETY: plain GDI object creation from a valid DC.
    let dc = unsafe { CreateCompatibleDC(screen) };

    let mut icon = None;
    if !mask_bmp.is_null() && !dc.is_null() {
        // SAFETY: `dc` is a memory DC and `color_bmp` a DIB not selected anywhere else.
        let old_bmp = unsafe { SelectObject(dc, color_bmp) };
        let mut canvas = Canvas {
            dc,
            bits: bits.cast(),
            size,
        };
        match symbol {
            Some(symbol) => draw_stacked(&mut canvas, symbol, text),
            None => draw_text(dc, text, size),
        }
        // SAFETY: restores the DC's original bitmap.
        unsafe { SelectObject(dc, old_bmp) };
        colorize(canvas.pixels(), color);

        let icon_info = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };
        // SAFETY: both bitmaps are valid; CreateIconIndirect copies them.
        let h = unsafe { CreateIconIndirect(&icon_info) };
        icon = (!h.is_null()).then_some(h);
    }
    // SAFETY: each object was created above, is no longer selected and is deleted once.
    unsafe {
        if !dc.is_null() {
            DeleteDC(dc);
        }
        if !mask_bmp.is_null() {
            DeleteObject(mask_bmp);
        }
        DeleteObject(color_bmp);
    }
    icon
}

/// Draws white text on the black DIB, shrinking the font until the text fits.
fn draw_text(dc: HDC, text: &str, size: i32) {
    let text_w = wide(text);
    let len = (text_w.len() - 1) as i32;
    let face = wide(TEXT_FACE);
    let mut em = size;
    let font = loop {
        let font = create_font(em, FW_BOLD as i32, &face);
        if font.is_null() {
            return;
        }
        let mut extent = SIZE::default();
        // SAFETY: `dc` is a valid DC, `font` a valid font, `text_w` holds `len` units.
        let fits = unsafe {
            let old = SelectObject(dc, font);
            GetTextExtentPoint32W(dc, text_w.as_ptr(), len, &mut extent);
            SelectObject(dc, old);
            extent.cx <= size
        };
        if fits || em <= MIN_EM {
            break font;
        }
        // SAFETY: `font` is not selected into any DC.
        unsafe { DeleteObject(font) };
        em -= 1;
    };
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: size,
        bottom: size,
    };
    // SAFETY: `dc` and `font` are valid; the font is deselected and deleted afterwards.
    unsafe {
        let old = SelectObject(dc, font);
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, 0x00FF_FFFF);
        DrawTextW(
            dc,
            text_w.as_ptr(),
            len,
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(dc, old);
        DeleteObject(font);
    }
}

fn create_font(em: i32, weight: i32, face: &[u16]) -> HFONT {
    // SAFETY: `face` is a null-terminated font name; the rest are plain values.
    unsafe {
        CreateFontW(
            -em,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            u32::from(DEFAULT_CHARSET),
            u32::from(OUT_DEFAULT_PRECIS),
            u32::from(CLIP_DEFAULT_PRECIS),
            u32::from(ANTIALIASED_QUALITY),
            0,
            face.as_ptr(),
        )
    }
}

/// A memory DC drawing into a `size` x `size` 32-bit top-down DIB whose pixels are at `bits`.
struct Canvas {
    dc: HDC,
    bits: *mut u32,
    size: i32,
}

impl Canvas {
    /// The pixels, once GDI has finished drawing into them.
    fn pixels(&mut self) -> &mut [u32] {
        // SAFETY: makes GDI finish any pending drawing into the DIB.
        unsafe { GdiFlush() };
        let count = (self.size * self.size) as usize;
        // SAFETY: the DIB owns `size * size` pixels at `bits`, GDI is done with them, and
        // borrowing `self` keeps the DC from drawing while the slice lives.
        unsafe { std::slice::from_raw_parts_mut(self.bits, count) }
    }
}

/// Drawn text cropped to its visible pixels, as brightness row by row.
struct Ink {
    width: usize,
    height: usize,
    alpha: Vec<u8>,
}

impl Ink {
    /// Writes the ink as white on black into a `size` x `size` image, top-left at (`x`, `y`).
    fn paste(&self, pixels: &mut [u32], size: usize, x: usize, y: usize) {
        for (row, line) in self.alpha.chunks(self.width).enumerate() {
            for (col, &a) in line.iter().enumerate() {
                let (px, py) = (x + col, y + row);
                if px < size && py < size {
                    pixels[py * size + px] = u32::from_le_bytes([a, a, a, 0]);
                }
            }
        }
    }
}

/// Draws `symbol` above `text`, each as large as its share of the height allows, and
/// centres the pair on the canvas.
fn draw_stacked(canvas: &mut Canvas, symbol: char, text: &str) {
    let size = canvas.size;
    let gap = (size / 16).max(1);
    let symbol = fit_ink(
        canvas,
        &symbol.to_string(),
        SYMBOL_FACE,
        FW_NORMAL as i32,
        (size * 7 + 8) / 16,
    );
    let text_h = size - symbol.as_ref().map_or(0, |s| s.height as i32 + gap);
    let text = fit_ink(canvas, text, TEXT_FACE, FW_BOLD as i32, text_h);

    let parts: Vec<&Ink> = symbol.iter().chain(text.iter()).collect();
    let gap = gap as usize;
    let size = size as usize;
    let total = parts
        .iter()
        .map(|p| p.height + gap)
        .sum::<usize>()
        .saturating_sub(gap);
    let pixels = canvas.pixels();
    pixels.fill(0);
    let mut y = size.saturating_sub(total) / 2;
    for part in parts {
        part.paste(pixels, size, size.saturating_sub(part.width) / 2, y);
        y += part.height + gap;
    }
}

/// Draws `text` with the largest font whose visible pixels are at most `max_h` high
/// and returns them cropped. Leaves the canvas dirty.
fn fit_ink(canvas: &mut Canvas, text: &str, face: &str, weight: i32, max_h: i32) -> Option<Ink> {
    let text_w = wide(text);
    let len = (text_w.len() - 1) as i32;
    let face = wide(face);
    let size = canvas.size;
    for em in (MIN_EM..=size).rev() {
        let font = create_font(em, weight, &face);
        if font.is_null() {
            return None;
        }
        canvas.pixels().fill(0);
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: size,
            bottom: size,
        };
        let mut extent = SIZE::default();
        // SAFETY: `dc` and `font` are valid and `text_w` holds `len` units; the font is
        // deselected and deleted afterwards.
        let drawn = unsafe {
            let old = SelectObject(canvas.dc, font);
            GetTextExtentPoint32W(canvas.dc, text_w.as_ptr(), len, &mut extent);
            // Only text that fits whole is drawn, so cropping never sees it clipped.
            let fits = extent.cx <= size && extent.cy <= size;
            if fits {
                SetBkMode(canvas.dc, TRANSPARENT as i32);
                SetTextColor(canvas.dc, 0x00FF_FFFF);
                DrawTextW(
                    canvas.dc,
                    text_w.as_ptr(),
                    len,
                    &mut rect,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
            }
            SelectObject(canvas.dc, old);
            DeleteObject(font);
            fits
        };
        if !drawn {
            continue;
        }
        let ink = crop(canvas.pixels(), size as usize);
        if em == MIN_EM || ink.as_ref().is_none_or(|i| i.height as i32 <= max_h) {
            return ink;
        }
    }
    None
}

/// The smallest rectangle holding every lit pixel of a `size` x `size` image.
fn crop(pixels: &[u32], size: usize) -> Option<Ink> {
    let lit = |x: usize, y: usize| brightness(pixels[y * size + x]) > 0;
    let rows: Vec<usize> = (0..size)
        .filter(|&y| (0..size).any(|x| lit(x, y)))
        .collect();
    let cols: Vec<usize> = (0..size)
        .filter(|&x| (0..size).any(|y| lit(x, y)))
        .collect();
    let (&top, &bottom) = (rows.first()?, rows.last()?);
    let (&left, &right) = (cols.first()?, cols.last()?);
    let alpha = (top..=bottom)
        .flat_map(|y| (left..=right).map(move |x| brightness(pixels[y * size + x])))
        .collect();
    Some(Ink {
        width: right - left + 1,
        height: bottom - top + 1,
        alpha,
    })
}

/// How bright a white-on-black pixel is.
fn brightness(px: u32) -> u8 {
    let [b, g, r, _] = px.to_le_bytes();
    r.max(g).max(b)
}

/// Turns the white-on-black text mask into `color` with the brightness as alpha.
fn colorize(pixels: &mut [u32], color: Rgb) {
    for px in pixels {
        let alpha = brightness(*px);
        *px = (u32::from(alpha) << 24) | (color & 0x00FF_FFFF);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colorize_maps_brightness_to_alpha() {
        let mut px = [0x0000_0000, 0x00FF_FFFF, 0x0080_8080];
        colorize(&mut px, RED);
        assert_eq!(px, [0x00FF_453A, 0xFFFF_453A, 0x80FF_453A]);
    }

    #[test]
    fn crop_keeps_only_lit_pixels_and_paste_puts_them_back() {
        #[rustfmt::skip]
        let px = [
            0, 0,           0,           0,
            0, 0x0000_0080, 0,           0,
            0, 0,           0x00FF_FFFF, 0,
            0, 0,           0,           0,
        ];
        let ink = crop(&px, 4).expect("two pixels are lit");
        assert_eq!((ink.width, ink.height), (2, 2));
        assert_eq!(ink.alpha, [0x80, 0, 0, 0xFF]);

        let mut out = [0u32; 16];
        ink.paste(&mut out, 4, 2, 2);
        assert_eq!(out[10], 0x0080_8080);
        assert_eq!(out[15], 0x00FF_FFFF);
        // Pixels past the right edge are dropped instead of wrapping to the next row.
        ink.paste(&mut out, 4, 3, 1);
        assert_eq!(out[7], 0x0080_8080);
        assert_eq!(out[12], 0);
    }

    #[test]
    fn crop_of_blank_image_is_none() {
        assert!(crop(&[0; 9], 3).is_none());
    }
}
