use crate::model::{Asset, Protocol};
use crate::startup::to_wide;
use core::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::Once;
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

#[derive(Clone, Copy)]
struct Palette {
    bg: u32,
    border: u32,
    hover_bg: u32,
    pressed_bg: u32,
    text: u32,
    subtext: u32,
    header_text: u32,
    disabled_text: u32,
    separator: u32,
    rdp_bg: u32,
    rdp_fg: u32,
    ssh_bg: u32,
    ssh_fg: u32,
    web_bg: u32,
    web_fg: u32,
}

const fn colorref(r: u8, g: u8, b: u8) -> u32 {
    ((b as u32) << 16) | ((g as u32) << 8) | (r as u32)
}

impl Palette {
    const fn for_theme(dark: bool) -> Self {
        if dark {
            Self {
                bg: colorref(44, 44, 44),
                border: colorref(70, 70, 70),
                hover_bg: colorref(62, 62, 62),
                pressed_bg: colorref(54, 54, 54),
                text: colorref(245, 245, 245),
                subtext: colorref(176, 176, 176),
                header_text: colorref(160, 160, 160),
                disabled_text: colorref(120, 120, 120),
                separator: colorref(66, 66, 66),
                rdp_bg: colorref(30, 58, 95),
                rdp_fg: colorref(138, 198, 255),
                ssh_bg: colorref(26, 66, 44),
                ssh_fg: colorref(115, 220, 155),
                web_bg: colorref(60, 38, 86),
                web_fg: colorref(206, 165, 255),
            }
        } else {
            Self {
                bg: colorref(249, 249, 249),
                border: colorref(224, 224, 224),
                hover_bg: colorref(238, 238, 238),
                pressed_bg: colorref(229, 229, 229),
                text: colorref(26, 26, 26),
                subtext: colorref(102, 102, 102),
                header_text: colorref(110, 110, 110),
                disabled_text: colorref(155, 155, 155),
                separator: colorref(229, 229, 229),
                rdp_bg: colorref(224, 238, 255),
                rdp_fg: colorref(0, 90, 158),
                ssh_bg: colorref(225, 245, 232),
                ssh_fg: colorref(16, 124, 65),
                web_bg: colorref(243, 232, 255),
                web_fg: colorref(107, 63, 160),
            }
        }
    }

    const fn badge_colors(self, proto: Protocol) -> (u32, u32) {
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
    closing: bool,
    on_action: fn(Hwnd, MenuAction),
}

const WS_POPUP: u32 = 0x8000_0000;
const WS_CLIPCHILDREN: u32 = 0x0200_0000;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const WS_EX_LAYERED: u32 = 0x0008_0000;
const LWA_ALPHA: u32 = 0x0000_0002;

const CS_HREDRAW: u32 = 0x0002;
const CS_VREDRAW: u32 = 0x0001;
const SW_SHOWNORMAL: i32 = 1;

const WM_DESTROY: u32 = 0x0002;
const WM_ACTIVATE: u32 = 0x0006;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_NCDESTROY: u32 = 0x0082;
const WM_KEYDOWN: u32 = 0x0100;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_CAPTURECHANGED: u32 = 0x0215;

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
const DWMWA_BORDER_COLOR: u32 = 34;
const DWMWCP_ROUND: i32 = 2;

const TRANSPARENT_BK: i32 = 1;
const NULL_PEN: i32 = 5;
const CLEARTYPE_QUALITY: u32 = 5;
const DEFAULT_CHARSET: u32 = 1;
const FF_SWISS: u32 = 0x20;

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
    fn SetForegroundWindow(hwnd: Hwnd) -> i32;
    fn DefWindowProcW(hwnd: Hwnd, msg: u32, w_param: usize, l_param: isize) -> isize;
    fn GetWindowLongPtrW(hwnd: Hwnd, n_index: i32) -> isize;
    fn SetWindowLongPtrW(hwnd: Hwnd, n_index: i32, dw_new_long: isize) -> isize;
    fn InvalidateRect(hwnd: Hwnd, lp_rect: *const Rect, b_erase: i32) -> i32;
    fn BeginPaint(hwnd: Hwnd, lp_paint: *mut PaintStruct) -> Hdc;
    fn EndPaint(hwnd: Hwnd, lp_paint: *const PaintStruct) -> i32;
    fn SetLayeredWindowAttributes(hwnd: Hwnd, cr_key: u32, b_alpha: u8, dw_flags: u32) -> i32;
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
    fn FillRect(hdc: Hdc, lprc: *const Rect, hbr: Hbrush) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(hdc: Hdc) -> Hdc;
    fn DeleteDC(hdc: Hdc) -> i32;
    fn CreateCompatibleBitmap(hdc: Hdc, cx: i32, cy: i32) -> Hbitmap;
    fn SelectObject(hdc: Hdc, h: Hgdiobj) -> Hgdiobj;
    fn DeleteObject(ho: Hgdiobj) -> i32;
    fn CreateSolidBrush(color: u32) -> Hbrush;
    fn GetStockObject(i: i32) -> Hgdiobj;
    fn RoundRect(
        hdc: Hdc,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        width: i32,
        height: i32,
    ) -> i32;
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
}

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: Hwnd,
        dw_attribute: u32,
        pv_attribute: *const c_void,
        cb_attribute: u32,
    ) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(lp_module_name: *const u16) -> Hinstance;
}

const SRCCOPY: u32 = 0x00CC_0020;

fn scale_px(logical: i32, scale: f32) -> i32 {
    ((logical as f32) * scale).round().max(1.0) as i32
}

fn create_segoe_font(height_px: i32, weight: i32) -> Hfont {
    let face = to_wide("Segoe UI");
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
        // Drop the last Quick Remote item first so Open / Hide / Exit always fit.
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
            h_br_background: null_mut(),
            lpsz_menu_name: null(),
            lpsz_class_name: class_name.as_ptr(),
            h_icon_sm: null_mut(),
        };
        RegisterClassExW(&wc);
    });
    class_name.as_ptr()
}

fn apply_dwm_styling(hwnd: Hwnd, palette: Palette, dark: bool) -> bool {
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
        let border_color = palette.border;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&raw const border_color).cast(),
            size_of::<u32>() as u32,
        );
        rounded_hr == 0
    }
}

fn draw_rounded_rect_fill(hdc: Hdc, left: i32, top: i32, right: i32, bottom: i32, radius: i32, color: u32) {
    unsafe {
        let brush = CreateSolidBrush(color);
        let null_pen = GetStockObject(NULL_PEN);
        let old_brush = SelectObject(hdc, brush);
        let old_pen = SelectObject(hdc, null_pen);
        RoundRect(hdc, left, top, right, bottom, radius * 2, radius * 2);
        SelectObject(hdc, old_pen);
        SelectObject(hdc, old_brush);
        DeleteObject(brush);
    }
}

fn draw_text_in_rect(hdc: Hdc, font: Hfont, color: u32, text: &str, mut rect: Rect, flags: u32) {
    if text.is_empty() || rect.right <= rect.left {
        return;
    }
    let wide = to_wide(text);
    let len = wide.len().saturating_sub(1) as i32;
    unsafe {
        let old_font = SelectObject(hdc, font);
        SetTextColor(hdc, color);
        DrawTextW(hdc, wide.as_ptr(), len, &mut rect, flags);
        SelectObject(hdc, old_font);
    }
}

fn paint_popup(hwnd: Hwnd, state: &PopupState) {
    let mut ps: PaintStruct = unsafe { zeroed() };
    let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
    if hdc.is_null() {
        return;
    }

    let mem_dc = unsafe { CreateCompatibleDC(hdc) };
    let mem_bmp = unsafe { CreateCompatibleBitmap(hdc, state.width, state.height) };
    if mem_dc.is_null() || mem_bmp.is_null() {
        unsafe {
            if !mem_bmp.is_null() {
                DeleteObject(mem_bmp);
            }
            if !mem_dc.is_null() {
                DeleteDC(mem_dc);
            }
            EndPaint(hwnd, &ps);
        }
        return;
    }

    let old_bmp = unsafe { SelectObject(mem_dc, mem_bmp) };
    unsafe { SetBkMode(mem_dc, TRANSPARENT_BK) };

    let p = state.palette;
    let s = state.scale;
    let full_rect = Rect {
        left: 0,
        top: 0,
        right: state.width,
        bottom: state.height,
    };
    unsafe {
        let bg_brush = CreateSolidBrush(p.bg);
        FillRect(mem_dc, &full_rect, bg_brush);
        DeleteObject(bg_brush);
    }

    // Win10 fallback border when DWMWA_WINDOW_CORNER_PREFERENCE is unavailable.
    if !state.dwm_rounded {
        unsafe {
            let border_brush = CreateSolidBrush(p.border);
            let top = Rect { left: 0, top: 0, right: state.width, bottom: 1 };
            let bottom = Rect { left: 0, top: state.height - 1, right: state.width, bottom: state.height };
            let left = Rect { left: 0, top: 0, right: 1, bottom: state.height };
            let right = Rect { left: state.width - 1, top: 0, right: state.width, bottom: state.height };
            FillRect(mem_dc, &top, border_brush);
            FillRect(mem_dc, &bottom, border_brush);
            FillRect(mem_dc, &left, border_brush);
            FillRect(mem_dc, &right, border_brush);
            DeleteObject(border_brush);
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
                draw_text_in_rect(
                    mem_dc,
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
                unsafe {
                    let sep_brush = CreateSolidBrush(p.separator);
                    FillRect(mem_dc, &sep_rect, sep_brush);
                    DeleteObject(sep_brush);
                }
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
                        draw_rounded_rect_fill(
                            mem_dc,
                            pad_x,
                            row_top + 1,
                            state.width - pad_x,
                            row_bottom - 1,
                            pill_radius,
                            color,
                        );
                    }
                }

                let mut left_x = pad_x + text_inset;
                let right_limit = state.width - pad_x - text_inset;

                if let Some(proto) = badge {
                    let (badge_bg, badge_fg) = p.badge_colors(*proto);
                    let badge_w = scale_px(34, s);
                    let badge_h = scale_px(20, s);
                    let badge_top = row_top + (row.height - badge_h) / 2;
                    let badge_rect = Rect {
                        left: left_x,
                        top: badge_top,
                        right: left_x + badge_w,
                        bottom: badge_top + badge_h,
                    };
                    draw_rounded_rect_fill(
                        mem_dc,
                        badge_rect.left,
                        badge_rect.top,
                        badge_rect.right,
                        badge_rect.bottom,
                        scale_px(4, s),
                        badge_bg,
                    );
                    draw_text_in_rect(
                        mem_dc,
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
                    let measured = measure_text_width(mem_dc, sub_font, sub).min(max_sub_w);
                    let sub_left = (right_limit - measured).max(left_x + scale_px(40, s));
                    let sub_rect = Rect {
                        left: sub_left,
                        top: row_top,
                        right: right_limit,
                        bottom: row_bottom,
                    };
                    draw_text_in_rect(
                        mem_dc,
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
                draw_text_in_rect(
                    mem_dc,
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
        BitBlt(hdc, 0, 0, state.width, state.height, mem_dc, 0, 0, SRCCOPY);
        SelectObject(mem_dc, old_bmp);
        for f in [body_font, sub_font, header_font, badge_font] {
            if !f.is_null() {
                DeleteObject(f);
            }
        }
        DeleteObject(mem_bmp);
        DeleteDC(mem_dc);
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

    // Use a parentless popup window so it stays interactive when owner_hwnd is hidden to tray.
    let popup_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            class_name,
            title.as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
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

    unsafe {
        SetLayeredWindowAttributes(popup_hwnd, 0, 248, LWA_ALPHA);
    }
    let dwm_rounded = apply_dwm_styling(popup_hwnd, palette, dark);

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
