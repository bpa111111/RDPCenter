use crate::model::{Asset, Protocol};
use crate::startup::to_wide;
use core::ffi::{c_char, c_void};
use std::mem::{size_of, transmute, zeroed};
use std::ptr::{null, null_mut};
use std::sync::{Once, OnceLock};
use std::sync::atomic::{AtomicIsize, Ordering};

pub type Hwnd = *mut c_void;
type Hdc = *mut c_void;
type Hbitmap = *mut c_void;
type Hbrush = *mut c_void;
type Hfont = *mut c_void;
type Hicon = *mut c_void;
type Hinstance = *mut c_void;
type Hmonitor = *mut c_void;
type Hgdiobj = *mut c_void;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MenuAction {
    OpenWindow,
    HideToTray,
    LaunchAsset(Asset),
    Exit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MenuEntry {
    Header(String),
    Item {
        label: String,
        sublabel: Option<String>,
        badge: Option<Protocol>,
        action: Option<MenuAction>,
        disabled: bool,
    },
    Separator,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RowLayout {
    top: i32,
    height: i32,
    interactive: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rgba {
    r: u8,
    g: u8,
    b: u8,
    a: u8,
}

const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Rgba {
    Rgba { r, g, b, a }
}

#[derive(Clone, Copy)]
struct Palette {
    acrylic_tint: Rgba,
    fallback_bg: Rgba,
    fallback_border: Rgba,
    hover_bg: Rgba,
    pressed_bg: Rgba,
    text: Rgba,
    subtext: Rgba,
    header_text: Rgba,
    disabled_text: Rgba,
    separator: Rgba,
    rdp_bg: Rgba,
    rdp_fg: Rgba,
    ssh_bg: Rgba,
    ssh_fg: Rgba,
    web_bg: Rgba,
    web_fg: Rgba,
}

impl Palette {
    const fn for_theme(dark: bool) -> Self {
        if dark {
            Self {
                acrylic_tint: rgba(44, 44, 44, 190),
                fallback_bg: rgba(44, 44, 44, 255),
                fallback_border: rgba(70, 70, 70, 255),
                hover_bg: rgba(255, 255, 255, 16),
                pressed_bg: rgba(255, 255, 255, 10),
                text: rgba(248, 248, 248, 255),
                subtext: rgba(186, 186, 186, 255),
                header_text: rgba(182, 182, 182, 255),
                disabled_text: rgba(130, 130, 130, 215),
                separator: rgba(255, 255, 255, 22),
                rdp_bg: rgba(30, 58, 95, 225),
                rdp_fg: rgba(145, 204, 255, 255),
                ssh_bg: rgba(26, 66, 44, 225),
                ssh_fg: rgba(120, 224, 160, 255),
                web_bg: rgba(60, 38, 86, 225),
                web_fg: rgba(210, 172, 255, 255),
            }
        } else {
            Self {
                acrylic_tint: rgba(252, 252, 252, 196),
                fallback_bg: rgba(249, 249, 249, 255),
                fallback_border: rgba(220, 220, 220, 255),
                hover_bg: rgba(0, 0, 0, 12),
                pressed_bg: rgba(0, 0, 0, 22),
                text: rgba(24, 24, 24, 255),
                subtext: rgba(96, 96, 96, 255),
                header_text: rgba(90, 90, 90, 255),
                disabled_text: rgba(140, 140, 140, 215),
                separator: rgba(0, 0, 0, 18),
                rdp_bg: rgba(214, 232, 255, 230),
                rdp_fg: rgba(0, 86, 154, 255),
                ssh_bg: rgba(216, 242, 224, 230),
                ssh_fg: rgba(14, 118, 60, 255),
                web_bg: rgba(238, 224, 255, 230),
                web_fg: rgba(102, 56, 155, 255),
            }
        }
    }

    const fn badge_colors(self, proto: Protocol) -> (Rgba, Rgba) {
        match proto {
            Protocol::Rdp => (self.rdp_bg, self.rdp_fg),
            Protocol::Ssh => (self.ssh_bg, self.ssh_fg),
            Protocol::Web => (self.web_bg, self.web_fg),
        }
    }
}

struct PopupState {
    owner_hwnd: Hwnd,
    entries: Vec<MenuEntry>,
    rows: Vec<RowLayout>,
    palette: Palette,
    scale: f32,
    width: i32,
    height: i32,
    hovered_idx: Option<usize>,
    pressed_idx: Option<usize>,
    tracking_mouse: bool,
    dwm_rounded: bool,
    acrylic_active: bool,
    closing: bool,
    on_action: fn(Hwnd, MenuAction),
}

const WS_POPUP: u32 = 0x8000_0000;
const WS_THICKFRAME: u32 = 0x0004_0000;
const WS_CLIPCHILDREN: u32 = 0x0200_0000;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;

const CS_HREDRAW: u32 = 0x0002;
const CS_VREDRAW: u32 = 0x0001;
const SW_SHOWNORMAL: i32 = 1;

const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_FRAMECHANGED: u32 = 0x0020;

const WM_DESTROY: u32 = 0x0002;
const WM_ACTIVATE: u32 = 0x0006;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_NCDESTROY: u32 = 0x0082;
const WM_NCCALCSIZE: u32 = 0x0083;
const WM_NCHITTEST: u32 = 0x0084;
const WM_KEYDOWN: u32 = 0x0100;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_CAPTURECHANGED: u32 = 0x0215;

const HTCLIENT: isize = 1;
const WA_INACTIVE: usize = 0;
const VK_RETURN: usize = 0x0D;
const VK_ESCAPE: usize = 0x1B;
const VK_SPACE: usize = 0x20;
const VK_UP: usize = 0x26;
const VK_DOWN: usize = 0x28;

const GWLP_USERDATA: i32 = -21;
const MONITOR_DEFAULTTONEAREST: u32 = 2;
const TME_LEAVE: u32 = 0x0002;

const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
const DWMWCP_ROUND: i32 = 2;
const DWMSBT_TRANSIENTWINDOW: i32 = 3;

const WCA_ACCENT_POLICY: u32 = 19;
const ACCENT_ENABLE_ACRYLICBLURBEHIND: u32 = 4;

const TRANSPARENT_BK: i32 = 1;
const BLACK_BRUSH: i32 = 4;
const CLEARTYPE_QUALITY: u32 = 5;
const DEFAULT_CHARSET: u32 = 1;
const FF_SWISS: u32 = 0x20;
const BI_RGB: u32 = 0;
const DIB_RGB_COLORS: u32 = 0;
const SRCCOPY: u32 = 0x00CC_0020;

const DT_LEFT: u32 = 0x0000;
const DT_CENTER: u32 = 0x0001;
const DT_RIGHT: u32 = 0x0002;
const DT_VCENTER: u32 = 0x0004;
const DT_SINGLELINE: u32 = 0x0020;
const DT_NOPREFIX: u32 = 0x0800;
const DT_END_ELLIPSIS: u32 = 0x8000;

const IDC_ARROW_ID: usize = 32512;

const PAD_X_LOGICAL: i32 = 6;
const PAD_Y_LOGICAL: i32 = 6;
const MIN_WIDTH_LOGICAL: i32 = 260;
const MAX_WIDTH_LOGICAL: i32 = 390;
const SCREEN_MARGIN_LOGICAL: i32 = 8;

static REGISTER_ONCE: Once = Once::new();
static ACTIVE_POPUP: AtomicIsize = AtomicIsize::new(0);

#[repr(C)]
#[derive(Clone, Copy)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct Size {
    cx: i32,
    cy: i32,
}

#[repr(C)]
struct MonitorInfo {
    cb_size: u32,
    rc_monitor: Rect,
    rc_work: Rect,
    dw_flags: u32,
}

#[repr(C)]
struct PaintStruct {
    hdc: Hdc,
    f_erase: i32,
    rc_paint: Rect,
    f_restore: i32,
    f_inc_update: i32,
    rgb_reserved: [u8; 32],
}

#[repr(C)]
struct TrackMouseEvent {
    cb_size: u32,
    dw_flags: u32,
    hwnd_track: Hwnd,
    dw_hover_time: u32,
}

#[repr(C)]
struct Margins {
    cx_left_width: i32,
    cx_right_width: i32,
    cy_top_height: i32,
    cy_bottom_height: i32,
}

#[repr(C)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[repr(C)]
struct WindowCompositionAttribData {
    attrib: u32,
    pv_data: *mut c_void,
    cb_data: usize,
}

#[repr(C)]
struct BitmapInfoHeader {
    bi_size: u32,
    bi_width: i32,
    bi_height: i32,
    bi_planes: u16,
    bi_bit_count: u16,
    bi_compression: u32,
    bi_size_image: u32,
    bi_x_pels_per_meter: i32,
    bi_y_pels_per_meter: i32,
    bi_clr_used: u32,
    bi_clr_important: u32,
}

#[repr(C)]
struct BitmapInfo {
    bmi_header: BitmapInfoHeader,
    bmi_colors: [u32; 1],
}

#[repr(C)]
struct WndClassExW {
    cb_size: u32,
    style: u32,
    lpfn_wnd_proc: unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize,
    cb_cls_extra: i32,
    cb_wnd_extra: i32,
    h_instance: Hinstance,
    h_icon: Hicon,
    h_cursor: Hicon,
    h_br_background: Hbrush,
    lpsz_menu_name: *const u16,
    lpsz_class_name: *const u16,
    h_icon_sm: Hicon,
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassExW(lpwcx: *const WndClassExW) -> u16;
    fn CreateWindowExW(
        dw_ex_style: u32,
        lp_class_name: *const u16,
        lp_window_name: *const u16,
        dw_style: u32,
        x: i32,
        y: i32,
        n_width: i32,
        n_height: i32,
        h_wnd_parent: Hwnd,
        h_menu: *mut c_void,
        h_instance: Hinstance,
        lp_param: *mut c_void,
    ) -> Hwnd;
    fn DestroyWindow(hwnd: Hwnd) -> i32;
    fn IsWindow(hwnd: Hwnd) -> i32;
    fn ShowWindow(hwnd: Hwnd, n_cmd_show: i32) -> i32;
    fn SetWindowPos(
        hwnd: Hwnd,
        hwnd_insert_after: Hwnd,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        u_flags: u32,
    ) -> i32;
    fn SetForegroundWindow(hwnd: Hwnd) -> i32;
    fn DefWindowProcW(hwnd: Hwnd, msg: u32, w_param: usize, l_param: isize) -> isize;
    fn GetWindowLongPtrW(hwnd: Hwnd, n_index: i32) -> isize;
    fn SetWindowLongPtrW(hwnd: Hwnd, n_index: i32, dw_new_long: isize) -> isize;
    fn InvalidateRect(hwnd: Hwnd, lp_rect: *const Rect, b_erase: i32) -> i32;
    fn BeginPaint(hwnd: Hwnd, lp_paint: *mut PaintStruct) -> Hdc;
    fn EndPaint(hwnd: Hwnd, lp_paint: *const PaintStruct) -> i32;
    fn TrackMouseEvent(lp_event_track: *mut TrackMouseEvent) -> i32;
    fn SetCapture(hwnd: Hwnd) -> Hwnd;
    fn ReleaseCapture() -> i32;
    fn GetCursorPos(lp_point: *mut Point) -> i32;
    fn MonitorFromPoint(pt: Point, dw_flags: u32) -> Hmonitor;
    fn GetMonitorInfoW(h_monitor: Hmonitor, lpmi: *mut MonitorInfo) -> i32;
    fn GetDpiForWindow(hwnd: Hwnd) -> u32;
    fn LoadCursorW(h_instance: Hinstance, lp_cursor_name: *const u16) -> Hicon;
    fn DrawTextW(
        hdc: Hdc,
        lpch_text: *const u16,
        cch_text: i32,
        lprc: *mut Rect,
        format: u32,
    ) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(hdc: Hdc) -> Hdc;
    fn DeleteDC(hdc: Hdc) -> i32;
    fn CreateDIBSection(
        hdc: Hdc,
        pbmi: *const BitmapInfo,
        usage: u32,
        ppv_bits: *mut *mut c_void,
        h_section: *mut c_void,
        offset: u32,
    ) -> Hbitmap;
    fn SelectObject(hdc: Hdc, h: Hgdiobj) -> Hgdiobj;
    fn DeleteObject(ho: Hgdiobj) -> i32;
    fn GetStockObject(i: i32) -> Hgdiobj;
    fn GdiFlush() -> i32;
    fn BitBlt(
        hdc: Hdc,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        hdc_src: Hdc,
        x1: i32,
        y1: i32,
        rop: u32,
    ) -> i32;
    fn SetBkMode(hdc: Hdc, mode: i32) -> i32;
    fn SetTextColor(hdc: Hdc, color: u32) -> u32;
    fn CreateFontW(
        c_height: i32,
        c_width: i32,
        c_escapement: i32,
        c_orientation: i32,
        c_weight: i32,
        b_italic: u32,
        b_underline: u32,
        b_strike_out: u32,
        i_char_set: u32,
        i_out_precision: u32,
        i_clip_precision: u32,
        i_quality: u32,
        i_pitch_and_family: u32,
        psz_face_name: *const u16,
    ) -> Hfont;
    fn GetTextExtentPoint32W(hdc: Hdc, lp_string: *const u16, c: i32, psizl: *mut Size) -> i32;
    fn GetTextFaceW(hdc: Hdc, c: i32, lp_name: *mut u16) -> i32;
}

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: Hwnd,
        dw_attribute: u32,
        pv_attribute: *const c_void,
        cb_attribute: u32,
    ) -> i32;
    fn DwmExtendFrameIntoClientArea(hwnd: Hwnd, p_mar_inset: *const Margins) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(lp_module_name: *const u16) -> Hinstance;
    fn GetProcAddress(h_module: Hinstance, lp_proc_name: *const c_char) -> *const c_void;
}

fn scale_px(logical: i32, scale: f32) -> i32 {
    ((logical as f32) * scale).round().max(1.0) as i32
}

fn blend_premul_bgra(dst: u32, src: Rgba) -> u32 {
    if src.a == 0 {
        return dst;
    }
    if src.a == 255 {
        return (255u32 << 24)
            | ((src.r as u32) << 16)
            | ((src.g as u32) << 8)
            | (src.b as u32);
    }

    let sa = src.a as u32;
    let inv = 255 - sa;
    let db = dst & 0xFF;
    let dg = (dst >> 8) & 0xFF;
    let dr = (dst >> 16) & 0xFF;
    let da = (dst >> 24) & 0xFF;

    let sr = (src.r as u32 * sa + 127) / 255;
    let sg = (src.g as u32 * sa + 127) / 255;
    let sb = (src.b as u32 * sa + 127) / 255;

    let out_r = (sr + (dr * inv + 127) / 255).min(255);
    let out_g = (sg + (dg * inv + 127) / 255).min(255);
    let out_b = (sb + (db * inv + 127) / 255).min(255);
    let out_a = (sa + (da * inv + 127) / 255).min(255);

    (out_a << 24) | (out_r << 16) | (out_g << 8) | out_b
}

fn blend_cleartype_bgra(dst: u32, color: Rgba, cov_r: u32, cov_g: u32, cov_b: u32) -> u32 {
    if color.a == 0 || (cov_r == 0 && cov_g == 0 && cov_b == 0) {
        return dst;
    }

    let db = dst & 0xFF;
    let dg = (dst >> 8) & 0xFF;
    let dr = (dst >> 16) & 0xFF;
    let da = (dst >> 24) & 0xFF;

    let ar = (color.a as u32 * cov_r.min(255) + 127) / 255;
    let ag = (color.a as u32 * cov_g.min(255) + 127) / 255;
    let ab = (color.a as u32 * cov_b.min(255) + 127) / 255;

    let sr = (color.r as u32 * ar + 127) / 255;
    let sg = (color.g as u32 * ag + 127) / 255;
    let sb = (color.b as u32 * ab + 127) / 255;

    let out_r = (sr + (dr * (255 - ar) + 127) / 255).min(255);
    let out_g = (sg + (dg * (255 - ag) + 127) / 255).min(255);
    let out_b = (sb + (db * (255 - ab) + 127) / 255).min(255);

    let a_blend = (ar + ag + ab + 1) / 3;
    let out_a = (a_blend + (da * (255 - a_blend) + 127) / 255)
        .max(out_r)
        .max(out_g)
        .max(out_b)
        .min(255);

    (out_a << 24) | (out_r << 16) | (out_g << 8) | out_b
}

fn fill_rect_blend(pixels: &mut [u32], width: i32, height: i32, rect: Rect, color: Rgba) {
    if width <= 0 || height <= 0 || color.a == 0 {
        return;
    }
    let x0 = rect.left.clamp(0, width);
    let y0 = rect.top.clamp(0, height);
    let x1 = rect.right.clamp(0, width);
    let y1 = rect.bottom.clamp(0, height);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let w = width as usize;
    for y in y0..y1 {
        let row = &mut pixels[(y as usize) * w + (x0 as usize)..(y as usize) * w + (x1 as usize)];
        for px in row {
            *px = blend_premul_bgra(*px, color);
        }
    }
}

fn fill_rounded_rect_aa(
    pixels: &mut [u32],
    width: i32,
    height: i32,
    rect: Rect,
    radius: i32,
    color: Rgba,
) {
    if width <= 0 || height <= 0 || color.a == 0 {
        return;
    }
    let rw = (rect.right - rect.left) as f32;
    let rh = (rect.bottom - rect.top) as f32;
    if rw <= 0.0 || rh <= 0.0 {
        return;
    }
    let x0 = rect.left.clamp(0, width);
    let y0 = rect.top.clamp(0, height);
    let x1 = rect.right.clamp(0, width);
    let y1 = rect.bottom.clamp(0, height);
    if x0 >= x1 || y0 >= y1 {
        return;
    }

    let r = (radius as f32).min(rw * 0.5).min(rh * 0.5).max(0.0);
    let mid_x = (rect.left + rect.right) as f32 * 0.5;
    let mid_y = (rect.top + rect.bottom) as f32 * 0.5;
    let hx = rw * 0.5 - r;
    let hy = rh * 0.5 - r;
    let w = width as usize;

    for y in y0..y1 {
        let cy = y as f32 + 0.5;
        let dy = (cy - mid_y).abs() - hy;
        let row_off = (y as usize) * w;
        for x in x0..x1 {
            let cx = x as f32 + 0.5;
            let dx = (cx - mid_x).abs() - hx;
            let dist = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r;
            let cov = (0.5 - dist).clamp(0.0, 1.0);
            if cov > 0.0 {
                let a = ((color.a as f32) * cov).round() as u8;
                if a > 0 {
                    pixels[row_off + (x as usize)] =
                        blend_premul_bgra(pixels[row_off + (x as usize)], Rgba { a, ..color });
                }
            }
        }
    }
}

fn create_dib_top_down(hdc: Hdc, width: i32, height: i32) -> Option<(Hbitmap, *mut u32)> {
    let bmi = BitmapInfo {
        bmi_header: BitmapInfoHeader {
            bi_size: size_of::<BitmapInfoHeader>() as u32,
            bi_width: width,
            bi_height: -height,
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: BI_RGB,
            bi_size_image: 0,
            bi_x_pels_per_meter: 0,
            bi_y_pels_per_meter: 0,
            bi_clr_used: 0,
            bi_clr_important: 0,
        },
        bmi_colors: [0],
    };
    let mut bits: *mut c_void = null_mut();
    let bmp = unsafe { CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0) };
    if bmp.is_null() || bits.is_null() {
        if !bmp.is_null() {
            unsafe { DeleteObject(bmp) };
        }
        return None;
    }
    Some((bmp, bits.cast::<u32>()))
}

fn preferred_font_face() -> &'static str {
    static FACE: OnceLock<&'static str> = OnceLock::new();
    FACE.get_or_init(|| {
        let candidate = "Segoe UI Variable Text";
        let dc = unsafe { CreateCompatibleDC(null_mut()) };
        if dc.is_null() {
            return "Segoe UI";
        }
        let wide = to_wide(candidate);
        let font = unsafe {
            CreateFontW(
                -14,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                0,
                0,
                CLEARTYPE_QUALITY,
                FF_SWISS,
                wide.as_ptr(),
            )
        };
        let mut matched = false;
        if !font.is_null() {
            unsafe {
                let old = SelectObject(dc, font);
                let mut buf = [0u16; 64];
                let len = GetTextFaceW(dc, buf.len() as i32, buf.as_mut_ptr());
                SelectObject(dc, old);
                DeleteObject(font);
                if len > 0 {
                    let actual = String::from_utf16_lossy(&buf[..len as usize]);
                    matched = actual.eq_ignore_ascii_case(candidate);
                }
            }
        }
        unsafe { DeleteDC(dc) };
        if matched { candidate } else { "Segoe UI" }
    })
}

fn create_segoe_font(height_px: i32, weight: i32) -> Hfont {
    let face = to_wide(preferred_font_face());
    unsafe {
        CreateFontW(
            -height_px,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            0,
            0,
            CLEARTYPE_QUALITY,
            FF_SWISS,
            face.as_ptr(),
        )
    }
}

fn measure_text_width(hdc: Hdc, font: Hfont, text: &str) -> i32 {
    if text.is_empty() {
        return 0;
    }
    let wide = to_wide(text);
    let len = wide.len().saturating_sub(1) as i32;
    let mut size = Size { cx: 0, cy: 0 };
    unsafe {
        let old = SelectObject(hdc, font);
        GetTextExtentPoint32W(hdc, wide.as_ptr(), len, &mut size);
        SelectObject(hdc, old);
    }
    size.cx
}

fn build_rows(entries: &[MenuEntry], scale: f32) -> (Vec<RowLayout>, i32) {
    let mut y = scale_px(PAD_Y_LOGICAL, scale);
    let mut rows = Vec::with_capacity(entries.len());
    for entry in entries {
        let (logical_h, interactive) = match entry {
            MenuEntry::Header(_) => (26, false),
            MenuEntry::Separator => (9, false),
            MenuEntry::Item { disabled, .. } => (36, !*disabled),
        };
        let height = scale_px(logical_h, scale);
        rows.push(RowLayout {
            top: y,
            height,
            interactive,
        });
        y += height;
    }
    y += scale_px(PAD_Y_LOGICAL, scale);
    (rows, y)
}

fn trim_entries_to_max_height(entries: &mut Vec<MenuEntry>, scale: f32, max_height: i32) {
    loop {
        let (_, total_h) = build_rows(entries, scale);
        if total_h <= max_height {
            break;
        }
        let remove_pos = entries.iter().rposition(|e| {
            matches!(
                e,
                MenuEntry::Item {
                    action: Some(MenuAction::LaunchAsset(_)),
                    ..
                }
            )
        });
        let Some(idx) = remove_pos else {
            break;
        };
        entries.remove(idx);
    }
}

fn compute_popup_width(entries: &[MenuEntry], scale: f32) -> i32 {
    let min_w = scale_px(MIN_WIDTH_LOGICAL, scale);
    let max_w = scale_px(MAX_WIDTH_LOGICAL, scale);

    let dc = unsafe { CreateCompatibleDC(null_mut()) };
    if dc.is_null() {
        return scale_px(300, scale);
    }
    let body_font = create_segoe_font(scale_px(14, scale), 400);
    let sub_font = create_segoe_font(scale_px(12, scale), 400);
    let mut widest = min_w;

    for entry in entries {
        match entry {
            MenuEntry::Header(text) => {
                let w = measure_text_width(dc, sub_font, text) + scale_px(36, scale);
                widest = widest.max(w);
            }
            MenuEntry::Item {
                label,
                sublabel,
                badge,
                ..
            } => {
                let badge_w = if badge.is_some() {
                    scale_px(42, scale)
                } else {
                    0
                };
                let label_w = measure_text_width(dc, body_font, label);
                let sub_w = sublabel
                    .as_deref()
                    .map(|s| measure_text_width(dc, sub_font, s) + scale_px(14, scale))
                    .unwrap_or(0);
                let row_w = scale_px(36, scale) + badge_w + label_w + sub_w;
                widest = widest.max(row_w);
            }
            MenuEntry::Separator => {}
        }
    }

    unsafe {
        if !body_font.is_null() {
            DeleteObject(body_font);
        }
        if !sub_font.is_null() {
            DeleteObject(sub_font);
        }
        DeleteDC(dc);
    }

    widest.clamp(min_w, max_w)
}

fn compute_popup_position(
    cursor_x: i32,
    cursor_y: i32,
    width: i32,
    height: i32,
    work_rect: Rect,
    margin: i32,
) -> (i32, i32) {
    let mut x = cursor_x - width / 2;
    let mut y = cursor_y - height - margin;

    if y < work_rect.top + margin {
        y = cursor_y + margin;
    }
    if y + height > work_rect.bottom - margin {
        y = (work_rect.bottom - margin - height).max(work_rect.top + margin);
    }

    let max_x = (work_rect.right - margin - width).max(work_rect.left + margin);
    x = x.clamp(work_rect.left + margin, max_x);
    (x, y)
}

fn hit_test_row(rows: &[RowLayout], y: i32) -> Option<usize> {
    rows.iter()
        .position(|r| r.interactive && y >= r.top && y < r.top + r.height)
}

fn step_interactive_row(rows: &[RowLayout], current: Option<usize>, forward: bool) -> Option<usize> {
    if rows.is_empty() {
        return None;
    }
    let indices: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter_map(|(i, r)| r.interactive.then_some(i))
        .collect();
    if indices.is_empty() {
        return None;
    }
    match current.and_then(|c| indices.iter().position(|&idx| idx == c)) {
        Some(pos) if forward => Some(indices[(pos + 1) % indices.len()]),
        Some(pos) => Some(indices[(pos + indices.len() - 1) % indices.len()]),
        None if forward => Some(indices[0]),
        None => Some(indices[indices.len() - 1]),
    }
}

fn ensure_class_registered() -> *const u16 {
    static CLASS_NAME: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();
    let class_name = CLASS_NAME.get_or_init(|| to_wide("RDPCenterTrayPopupClass"));
    REGISTER_ONCE.call_once(|| unsafe {
        let h_inst = GetModuleHandleW(null());
        let cursor = LoadCursorW(null_mut(), IDC_ARROW_ID as *const u16);
        let wc = WndClassExW {
            cb_size: size_of::<WndClassExW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfn_wnd_proc: popup_wnd_proc,
            cb_cls_extra: 0,
            cb_wnd_extra: 0,
            h_instance: h_inst,
            h_icon: null_mut(),
            h_cursor: cursor,
            h_br_background: GetStockObject(BLACK_BRUSH),
            lpsz_menu_name: null(),
            lpsz_class_name: class_name.as_ptr(),
            h_icon_sm: null_mut(),
        };
        RegisterClassExW(&wc);
    });
    class_name.as_ptr()
}

fn try_legacy_acrylic(hwnd: Hwnd, dark: bool) -> bool {
    let user32_name = to_wide("user32.dll");
    let h_user32 = unsafe { GetModuleHandleW(user32_name.as_ptr()) };
    if h_user32.is_null() {
        return false;
    }
    let proc_ptr = unsafe { GetProcAddress(h_user32, c"SetWindowCompositionAttribute".as_ptr()) };
    if proc_ptr.is_null() {
        return false;
    }
    type SetWcaFn = unsafe extern "system" fn(Hwnd, *mut WindowCompositionAttribData) -> i32;
    let set_wca: SetWcaFn = unsafe { transmute(proc_ptr) };

    let mut policy = AccentPolicy {
        accent_state: ACCENT_ENABLE_ACRYLICBLURBEHIND,
        accent_flags: 2,
        gradient_color: if dark { 0xD024_2424 } else { 0xD0F8_F8F8 },
        animation_id: 0,
    };
    let mut data = WindowCompositionAttribData {
        attrib: WCA_ACCENT_POLICY,
        pv_data: (&raw mut policy).cast(),
        cb_data: size_of::<AccentPolicy>(),
    };
    unsafe { set_wca(hwnd, &mut data) != 0 }
}

fn apply_dwm_styling(hwnd: Hwnd, dark: bool) -> (bool, bool) {
    unsafe {
        let dark_val: i32 = i32::from(dark);
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const dark_val).cast(),
            size_of::<i32>() as u32,
        );

        let corner_val = DWMWCP_ROUND;
        let rounded_hr = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corner_val).cast(),
            size_of::<i32>() as u32,
        );

        let margins = Margins {
            cx_left_width: -1,
            cx_right_width: -1,
            cy_top_height: -1,
            cy_bottom_height: -1,
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);

        let backdrop = DWMSBT_TRANSIENTWINDOW;
        let backdrop_hr = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            (&raw const backdrop).cast(),
            size_of::<i32>() as u32,
        );
        let acrylic_active = if backdrop_hr == 0 {
            true
        } else {
            try_legacy_acrylic(hwnd, dark)
        };

        SetWindowPos(
            hwnd,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );

        (rounded_hr == 0, acrylic_active)
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_text_cleartype(
    canvas: &mut [u32],
    mask_dc: Hdc,
    mask_pixels: &mut [u32],
    width: i32,
    height: i32,
    font: Hfont,
    color: Rgba,
    text: &str,
    rect: Rect,
    flags: u32,
) {
    if text.is_empty() || color.a == 0 || width <= 0 || height <= 0 {
        return;
    }
    let x0 = rect.left.clamp(0, width);
    let y0 = rect.top.clamp(0, height);
    let x1 = rect.right.clamp(0, width);
    let y1 = rect.bottom.clamp(0, height);
    if x0 >= x1 || y0 >= y1 {
        return;
    }

    // Polarity-matched ClearType mask: black text on white or white text on black.
    let dark_text = (color.r as u32 + color.g as u32 + color.b as u32) < 384;
    let bg_fill = if dark_text { 0x00FF_FFFF } else { 0x0000_0000 };
    let fg_colorref = if dark_text { 0x0000_0000 } else { 0x00FF_FFFF };

    let w = width as usize;
    for y in y0..y1 {
        let start = (y as usize) * w + (x0 as usize);
        let end = (y as usize) * w + (x1 as usize);
        mask_pixels[start..end].fill(bg_fill);
    }

    let wide = to_wide(text);
    let len = wide.len().saturating_sub(1) as i32;
    let mut draw_rect = rect;
    unsafe {
        let old_font = SelectObject(mask_dc, font);
        SetTextColor(mask_dc, fg_colorref);
        DrawTextW(mask_dc, wide.as_ptr(), len, &mut draw_rect, flags);
        SelectObject(mask_dc, old_font);
        GdiFlush();
    }

    for y in y0..y1 {
        let row_off = (y as usize) * w;
        for x in x0..x1 {
            let px = mask_pixels[row_off + (x as usize)];
            let b = px & 0xFF;
            let g = (px >> 8) & 0xFF;
            let r = (px >> 16) & 0xFF;
            let (cov_r, cov_g, cov_b) = if dark_text {
                (255 - r, 255 - g, 255 - b)
            } else {
                (r, g, b)
            };
            if cov_r > 0 || cov_g > 0 || cov_b > 0 {
                canvas[row_off + (x as usize)] =
                    blend_cleartype_bgra(canvas[row_off + (x as usize)], color, cov_r, cov_g, cov_b);
            }
        }
    }
}

fn paint_popup(hwnd: Hwnd, state: &PopupState) {
    let mut ps: PaintStruct = unsafe { zeroed() };
    let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
    if hdc.is_null() {
        return;
    }
    if state.width <= 0 || state.height <= 0 {
        unsafe { EndPaint(hwnd, &ps) };
        return;
    }

    let canvas_dc = unsafe { CreateCompatibleDC(hdc) };
    let mask_dc = unsafe { CreateCompatibleDC(hdc) };
    let canvas_dib = if !canvas_dc.is_null() {
        create_dib_top_down(canvas_dc, state.width, state.height)
    } else {
        None
    };
    let mask_dib = if !mask_dc.is_null() {
        create_dib_top_down(mask_dc, state.width, state.height)
    } else {
        None
    };

    let (Some((canvas_bmp, canvas_ptr)), Some((mask_bmp, mask_ptr))) = (canvas_dib, mask_dib)
    else {
        unsafe {
            if let Some((bmp, _)) = canvas_dib {
                DeleteObject(bmp);
            }
            if let Some((bmp, _)) = mask_dib {
                DeleteObject(bmp);
            }
            if !mask_dc.is_null() {
                DeleteDC(mask_dc);
            }
            if !canvas_dc.is_null() {
                DeleteDC(canvas_dc);
            }
            EndPaint(hwnd, &ps);
        }
        return;
    };

    let old_canvas_bmp = unsafe { SelectObject(canvas_dc, canvas_bmp) };
    let old_mask_bmp = unsafe { SelectObject(mask_dc, mask_bmp) };
    unsafe { SetBkMode(mask_dc, TRANSPARENT_BK) };

    let len = (state.width as usize) * (state.height as usize);
    let canvas = unsafe { std::slice::from_raw_parts_mut(canvas_ptr, len) };
    let mask_pixels = unsafe { std::slice::from_raw_parts_mut(mask_ptr, len) };
    mask_pixels.fill(0);

    let p = state.palette;
    let s = state.scale;
    if state.acrylic_active {
        // Milky tint matches Windows 11 Quick Settings Acrylic density over blurred desktop.
        canvas.fill(blend_premul_bgra(0, p.acrylic_tint));
    } else {
        canvas.fill(blend_premul_bgra(0, p.fallback_bg));
        if !state.dwm_rounded {
            let b = p.fallback_border;
            fill_rect_blend(canvas, state.width, state.height, Rect { left: 0, top: 0, right: state.width, bottom: 1 }, b);
            fill_rect_blend(canvas, state.width, state.height, Rect { left: 0, top: state.height - 1, right: state.width, bottom: state.height }, b);
            fill_rect_blend(canvas, state.width, state.height, Rect { left: 0, top: 0, right: 1, bottom: state.height }, b);
            fill_rect_blend(canvas, state.width, state.height, Rect { left: state.width - 1, top: 0, right: state.width, bottom: state.height }, b);
        }
    }

    let body_font = create_segoe_font(scale_px(14, s), 400);
    let sub_font = create_segoe_font(scale_px(12, s), 400);
    let header_font = create_segoe_font(scale_px(12, s), 600);
    let badge_font = create_segoe_font(scale_px(11, s), 600);

    let pad_x = scale_px(PAD_X_LOGICAL, s);
    let text_inset = scale_px(12, s);
    let pill_radius = scale_px(6, s);

    for (idx, (entry, row)) in state.entries.iter().zip(state.rows.iter()).enumerate() {
        let row_top = row.top;
        let row_bottom = row.top + row.height;

        match entry {
            MenuEntry::Header(title) => {
                let rect = Rect {
                    left: pad_x + text_inset,
                    top: row_top,
                    right: state.width - pad_x - text_inset,
                    bottom: row_bottom,
                };
                draw_text_cleartype(
                    canvas,
                    mask_dc,
                    mask_pixels,
                    state.width,
                    state.height,
                    header_font,
                    p.header_text,
                    title,
                    rect,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
                );
            }
            MenuEntry::Separator => {
                let mid_y = row_top + row.height / 2;
                let sep_rect = Rect {
                    left: pad_x + scale_px(6, s),
                    top: mid_y,
                    right: state.width - pad_x - scale_px(6, s),
                    bottom: mid_y + 1,
                };
                fill_rect_blend(canvas, state.width, state.height, sep_rect, p.separator);
            }
            MenuEntry::Item {
                label,
                sublabel,
                badge,
                disabled,
                ..
            } => {
                if !*disabled {
                    let pill_color = if state.pressed_idx == Some(idx) && state.hovered_idx == Some(idx) {
                        Some(p.pressed_bg)
                    } else if state.hovered_idx == Some(idx) {
                        Some(p.hover_bg)
                    } else {
                        None
                    };
                    if let Some(color) = pill_color {
                        fill_rounded_rect_aa(
                            canvas,
                            state.width,
                            state.height,
                            Rect {
                                left: pad_x,
                                top: row_top + 1,
                                right: state.width - pad_x,
                                bottom: row_bottom - 1,
                            },
                            pill_radius,
                            color,
                        );
                    }
                }

                let mut left_x = pad_x + text_inset;
                let right_limit = state.width - pad_x - text_inset;

                if let Some(proto) = badge {
                    let (badge_bg, badge_fg) = p.badge_colors(*proto);
                    let badge_w = scale_px(36, s);
                    let badge_h = scale_px(20, s);
                    let badge_top = row_top + (row.height - badge_h) / 2;
                    let badge_rect = Rect {
                        left: left_x,
                        top: badge_top,
                        right: left_x + badge_w,
                        bottom: badge_top + badge_h,
                    };
                    fill_rounded_rect_aa(
                        canvas,
                        state.width,
                        state.height,
                        badge_rect,
                        scale_px(4, s),
                        badge_bg,
                    );
                    draw_text_cleartype(
                        canvas,
                        mask_dc,
                        mask_pixels,
                        state.width,
                        state.height,
                        badge_font,
                        badge_fg,
                        proto.label(),
                        badge_rect,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                    );
                    left_x += badge_w + scale_px(8, s);
                }

                let mut label_right = right_limit;
                if let Some(sub) = sublabel.as_deref() {
                    let max_sub_w = ((right_limit - left_x) * 42 / 100).max(scale_px(70, s));
                    let measured = measure_text_width(mask_dc, sub_font, sub).min(max_sub_w);
                    let sub_left = (right_limit - measured).max(left_x + scale_px(40, s));
                    let sub_rect = Rect {
                        left: sub_left,
                        top: row_top,
                        right: right_limit,
                        bottom: row_bottom,
                    };
                    draw_text_cleartype(
                        canvas,
                        mask_dc,
                        mask_pixels,
                        state.width,
                        state.height,
                        sub_font,
                        if *disabled { p.disabled_text } else { p.subtext },
                        sub,
                        sub_rect,
                        DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
                    );
                    label_right = sub_left - scale_px(8, s);
                }

                let label_rect = Rect {
                    left: left_x,
                    top: row_top,
                    right: label_right,
                    bottom: row_bottom,
                };
                draw_text_cleartype(
                    canvas,
                    mask_dc,
                    mask_pixels,
                    state.width,
                    state.height,
                    body_font,
                    if *disabled { p.disabled_text } else { p.text },
                    label,
                    label_rect,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
                );
            }
        }
    }

    unsafe {
        GdiFlush();
        BitBlt(hdc, 0, 0, state.width, state.height, canvas_dc, 0, 0, SRCCOPY);
        SelectObject(mask_dc, old_mask_bmp);
        SelectObject(canvas_dc, old_canvas_bmp);
        for f in [body_font, sub_font, header_font, badge_font] {
            if !f.is_null() {
                DeleteObject(f);
            }
        }
        DeleteObject(mask_bmp);
        DeleteObject(canvas_bmp);
        DeleteDC(mask_dc);
        DeleteDC(canvas_dc);
        EndPaint(hwnd, &ps);
    }
}

fn activate_row(hwnd: Hwnd, state: &mut PopupState, idx: usize) {
    if state.closing {
        return;
    }
    let Some(MenuEntry::Item {
        action: Some(action),
        disabled: false,
        ..
    }) = state.entries.get(idx)
    else {
        return;
    };
    let owner_hwnd = state.owner_hwnd;
    let on_action = state.on_action;
    let action = action.clone();
    state.closing = true;
    unsafe {
        ReleaseCapture();
        DestroyWindow(hwnd);
    }
    on_action(owner_hwnd, action);
}

unsafe fn state_ptr(hwnd: Hwnd) -> *mut PopupState {
    unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupState }
}

unsafe extern "system" fn popup_wnd_proc(
    hwnd: Hwnd,
    msg: u32,
    w_param: usize,
    l_param: isize,
) -> isize {
    let ptr = unsafe { state_ptr(hwnd) };

    match msg {
        WM_NCCALCSIZE => {
            if w_param != 0 {
                return 0;
            }
            unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
        }
        WM_NCHITTEST => HTCLIENT,
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            if !ptr.is_null() {
                let state = unsafe { &*ptr };
                paint_popup(hwnd, state);
                return 0;
            }
            unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) }
        }
        WM_MOUSEMOVE => {
            if !ptr.is_null() {
                let state = unsafe { &mut *ptr };
                if !state.tracking_mouse {
                    let mut tme = TrackMouseEvent {
                        cb_size: size_of::<TrackMouseEvent>() as u32,
                        dw_flags: TME_LEAVE,
                        hwnd_track: hwnd,
                        dw_hover_time: 0,
                    };
                    if unsafe { TrackMouseEvent(&mut tme) != 0 } {
                        state.tracking_mouse = true;
                    }
                }
                let y = ((l_param >> 16) as i16) as i32;
                let next_hover = hit_test_row(&state.rows, y);
                if next_hover != state.hovered_idx {
                    state.hovered_idx = next_hover;
                    unsafe { InvalidateRect(hwnd, null(), 0) };
                }
                return 0;
            }
            0
        }
        WM_MOUSELEAVE => {
            if !ptr.is_null() {
                let state = unsafe { &mut *ptr };
                state.tracking_mouse = false;
                if state.hovered_idx.is_some() || state.pressed_idx.is_some() {
                    state.hovered_idx = None;
                    state.pressed_idx = None;
                    unsafe { InvalidateRect(hwnd, null(), 0) };
                }
            }
            0
        }
        WM_LBUTTONDOWN => {
            if !ptr.is_null() {
                let state = unsafe { &mut *ptr };
                let y = ((l_param >> 16) as i16) as i32;
                state.pressed_idx = hit_test_row(&state.rows, y);
                if state.pressed_idx.is_some() {
                    unsafe {
                        SetCapture(hwnd);
                        InvalidateRect(hwnd, null(), 0);
                    }
                }
            }
            0
        }
        WM_LBUTTONUP => {
            if !ptr.is_null() {
                let state = unsafe { &mut *ptr };
                let y = ((l_param >> 16) as i16) as i32;
                let released = hit_test_row(&state.rows, y);
                let matched = state.pressed_idx.filter(|&p| Some(p) == released);
                state.pressed_idx = None;
                unsafe {
                    ReleaseCapture();
                    InvalidateRect(hwnd, null(), 0);
                }
                if let Some(idx) = matched {
                    activate_row(hwnd, state, idx);
                }
            }
            0
        }
        WM_CAPTURECHANGED => {
            if !ptr.is_null() {
                let state = unsafe { &mut *ptr };
                if state.pressed_idx.take().is_some() {
                    unsafe { InvalidateRect(hwnd, null(), 0) };
                }
            }
            0
        }
        WM_KEYDOWN => {
            if !ptr.is_null() {
                let state = unsafe { &mut *ptr };
                match w_param {
                    VK_ESCAPE => {
                        state.closing = true;
                        unsafe { DestroyWindow(hwnd) };
                    }
                    VK_DOWN => {
                        let next = step_interactive_row(&state.rows, state.hovered_idx, true);
                        if next != state.hovered_idx {
                            state.hovered_idx = next;
                            unsafe { InvalidateRect(hwnd, null(), 0) };
                        }
                    }
                    VK_UP => {
                        let next = step_interactive_row(&state.rows, state.hovered_idx, false);
                        if next != state.hovered_idx {
                            state.hovered_idx = next;
                            unsafe { InvalidateRect(hwnd, null(), 0) };
                        }
                    }
                    VK_RETURN | VK_SPACE => {
                        if let Some(idx) = state.hovered_idx {
                            activate_row(hwnd, state, idx);
                        }
                    }
                    _ => {}
                }
            }
            0
        }
        WM_ACTIVATE => {
            if (w_param & 0xFFFF) == WA_INACTIVE && !ptr.is_null() {
                let state = unsafe { &mut *ptr };
                if !state.closing {
                    state.closing = true;
                    unsafe { DestroyWindow(hwnd) };
                }
            }
            0
        }
        WM_CLOSE | WM_DESTROY => {
            if !ptr.is_null() {
                unsafe { &mut *ptr }.closing = true;
            }
            if msg == WM_CLOSE {
                unsafe { DestroyWindow(hwnd) };
            }
            0
        }
        WM_NCDESTROY => {
            let _ = ACTIVE_POPUP.compare_exchange(
                hwnd as isize,
                0,
                Ordering::AcqRel,
                Ordering::Acquire,
            );
            if !ptr.is_null() {
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Box::from_raw(ptr));
                }
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, w_param, l_param) },
    }
}

pub(crate) fn close_if_open() {
    let raw = ACTIVE_POPUP.swap(0, Ordering::AcqRel);
    if raw != 0 {
        let hwnd = raw as Hwnd;
        unsafe {
            if IsWindow(hwnd) != 0 {
                DestroyWindow(hwnd);
            }
        }
    }
}

pub(crate) fn show_popup(
    owner_hwnd: Hwnd,
    mut entries: Vec<MenuEntry>,
    dark: bool,
    on_action: fn(Hwnd, MenuAction),
) {
    close_if_open();

    let mut pt = Point { x: 0, y: 0 };
    unsafe { GetCursorPos(&mut pt) };

    let monitor = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
    let mut mi = MonitorInfo {
        cb_size: size_of::<MonitorInfo>() as u32,
        rc_monitor: Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        },
        rc_work: Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1040,
        },
        dw_flags: 0,
    };
    if !monitor.is_null() {
        unsafe { GetMonitorInfoW(monitor, &mut mi) };
    }

    let dpi = unsafe { GetDpiForWindow(owner_hwnd) };
    let scale = if dpi >= 96 { dpi as f32 / 96.0 } else { 1.0 };
    let margin = scale_px(SCREEN_MARGIN_LOGICAL, scale);
    let max_work_h = (mi.rc_work.bottom - mi.rc_work.top - margin * 2).max(200);
    trim_entries_to_max_height(&mut entries, scale, max_work_h);

    let (rows, height) = build_rows(&entries, scale);
    let width = compute_popup_width(&entries, scale);
    let (x, y) = compute_popup_position(pt.x, pt.y, width, height, mi.rc_work, margin);
    let palette = Palette::for_theme(dark);

    let class_name = ensure_class_registered();
    let title = to_wide("RDPCenter Tray Menu");
    let h_inst = unsafe { GetModuleHandleW(null()) };

    // WS_THICKFRAME + WM_NCCALCSIZE gives DWM a managed composition frame for Desktop Acrylic.
    let popup_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class_name,
            title.as_ptr(),
            WS_POPUP | WS_THICKFRAME | WS_CLIPCHILDREN,
            x,
            y,
            width,
            height,
            null_mut(),
            null_mut(),
            h_inst,
            null_mut(),
        )
    };
    if popup_hwnd.is_null() {
        return;
    }

    let (dwm_rounded, acrylic_active) = apply_dwm_styling(popup_hwnd, dark);

    let state = Box::new(PopupState {
        owner_hwnd,
        entries,
        rows,
        palette,
        scale,
        width,
        height,
        hovered_idx: None,
        pressed_idx: None,
        tracking_mouse: false,
        dwm_rounded,
        acrylic_active,
        closing: false,
        on_action,
    });
    let state_raw = Box::into_raw(state);
    unsafe {
        SetWindowLongPtrW(popup_hwnd, GWLP_USERDATA, state_raw as isize);
    }
    ACTIVE_POPUP.store(popup_hwnd as isize, Ordering::Release);

    unsafe {
        ShowWindow(popup_hwnd, SW_SHOWNORMAL);
        SetForegroundWindow(popup_hwnd);
        InvalidateRect(popup_hwnd, null(), 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_rows() -> Vec<RowLayout> {
        let entries = vec![
            MenuEntry::Header("Quick Remote".to_string()),
            MenuEntry::Item {
                label: "DC01".to_string(),
                sublabel: Some("10.0.0.10".to_string()),
                badge: Some(Protocol::Rdp),
                action: None,
                disabled: false,
            },
            MenuEntry::Item {
                label: "No saved assets".to_string(),
                sublabel: None,
                badge: None,
                action: None,
                disabled: true,
            },
            MenuEntry::Separator,
            MenuEntry::Item {
                label: "Open RDPCenter".to_string(),
                sublabel: None,
                badge: None,
                action: Some(MenuAction::OpenWindow),
                disabled: false,
            },
            MenuEntry::Item {
                label: "Exit".to_string(),
                sublabel: None,
                badge: None,
                action: Some(MenuAction::Exit),
                disabled: false,
            },
        ];
        build_rows(&entries, 1.0).0
    }

    #[test]
    fn blend_premul_bgra_handles_transparent_opaque_and_composite() {
        assert_eq!(blend_premul_bgra(0, rgba(0, 0, 0, 14)), 0x0E00_0000);
        assert_eq!(blend_premul_bgra(0, rgba(20, 20, 20, 255)), 0xFF14_1414);
        assert_eq!(blend_premul_bgra(0, rgba(255, 255, 255, 18)), 0x1212_1212);

        let base = blend_premul_bgra(0, rgba(0, 0, 0, 128));
        let over = blend_premul_bgra(base, rgba(255, 255, 255, 128));
        let out_a = over >> 24;
        assert!(out_a > 128 && out_a < 255);
    }

    #[test]
    fn blend_cleartype_bgra_maintains_premultiplied_alpha_invariant() {
        let tint = blend_premul_bgra(0, rgba(252, 252, 252, 196));
        assert_eq!(blend_cleartype_bgra(tint, rgba(24, 24, 24, 255), 0, 0, 0), tint);
        assert_eq!(
            blend_cleartype_bgra(tint, rgba(24, 24, 24, 255), 255, 255, 255),
            0xFF18_1818
        );

        for (dst, fg, covs) in [
            (tint, rgba(24, 24, 24, 255), (220, 140, 60)),
            (0u32, rgba(248, 248, 248, 255), (210, 110, 30)),
            (
                blend_premul_bgra(0, rgba(44, 44, 44, 190)),
                rgba(248, 248, 248, 255),
                (180, 90, 20),
            ),
        ] {
            let out = blend_cleartype_bgra(dst, fg, covs.0, covs.1, covs.2);
            let b = out & 0xFF;
            let g = (out >> 8) & 0xFF;
            let r = (out >> 16) & 0xFF;
            let a = (out >> 24) & 0xFF;
            assert!(a >= r && a >= g && a >= b);
        }
    }

    #[test]
    fn fill_rounded_rect_aa_paints_interior_and_leaves_corner_transparent() {
        let w = 24;
        let h = 24;
        let mut pixels = vec![0u32; (w * h) as usize];
        fill_rounded_rect_aa(
            &mut pixels,
            w,
            h,
            Rect {
                left: 2,
                top: 2,
                right: 22,
                bottom: 22,
            },
            6,
            rgba(255, 255, 255, 200),
        );
        // Far outer corner inside bbox (2, 2) is outside radius 6 -> stays alpha=0.
        assert_eq!(pixels[2 * (w as usize) + 2], 0);
        // Center pixel (12, 12) is deep inside -> gets full src alpha 200.
        assert_eq!(pixels[12 * (w as usize) + 12] >> 24, 200);
    }

    #[test]
    fn compute_popup_position_clamps_to_work_area() {
        let work = Rect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1032,
        };
        let (x, y) = compute_popup_position(1910, 1028, 300, 220, work, 8);
        assert_eq!(x, 1920 - 8 - 300);
        assert_eq!(y, 1028 - 220 - 8);

        let (x_top, y_top) = compute_popup_position(10, 12, 300, 220, work, 8);
        assert_eq!(x_top, 8);
        assert_eq!(y_top, 20);
    }

    #[test]
    fn hit_test_ignores_headers_disabled_and_separators() {
        let rows = sample_rows();
        assert_eq!(hit_test_row(&rows, rows[0].top + 5), None);
        assert_eq!(hit_test_row(&rows, rows[1].top + 5), Some(1));
        assert_eq!(hit_test_row(&rows, rows[2].top + 5), None);
        assert_eq!(hit_test_row(&rows, rows[3].top + 2), None);
        assert_eq!(hit_test_row(&rows, rows[4].top + 10), Some(4));
    }

    #[test]
    fn keyboard_navigation_skips_non_interactive_rows_and_wraps() {
        let rows = sample_rows();
        assert_eq!(step_interactive_row(&rows, None, true), Some(1));
        assert_eq!(step_interactive_row(&rows, Some(1), true), Some(4));
        assert_eq!(step_interactive_row(&rows, Some(4), true), Some(5));
        assert_eq!(step_interactive_row(&rows, Some(5), true), Some(1));
        assert_eq!(step_interactive_row(&rows, Some(1), false), Some(5));
    }

    #[test]
    fn trim_entries_keeps_core_actions_within_height() {
        let mut entries = vec![MenuEntry::Header("Quick Remote".to_string())];
        for i in 0..15 {
            entries.push(MenuEntry::Item {
                label: format!("Server {i}"),
                sublabel: Some(format!("10.0.0.{i}")),
                badge: Some(Protocol::Rdp),
                action: Some(MenuAction::LaunchAsset(Asset {
                    name: format!("Server {i}"),
                    host: format!("10.0.0.{i}"),
                    protocol: Protocol::Rdp,
                    port: None,
                    username: None,
                    category: "Server".into(),
                    notes: String::new(),
                    rdp_file: None,
                })),
                disabled: false,
            });
        }
        entries.push(MenuEntry::Separator);
        entries.push(MenuEntry::Item {
            label: "Open RDPCenter".to_string(),
            sublabel: None,
            badge: None,
            action: Some(MenuAction::OpenWindow),
            disabled: false,
        });

        trim_entries_to_max_height(&mut entries, 1.0, 260);
        let (_, total_h) = build_rows(&entries, 1.0);
        assert!(total_h <= 260);
        assert!(entries.iter().any(|e| matches!(
            e,
            MenuEntry::Item {
                action: Some(MenuAction::OpenWindow),
                ..
            }
        )));
    }
}
