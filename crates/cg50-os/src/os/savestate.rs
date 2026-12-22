use crc32fast::Hasher;
use miniz_oxide::{deflate::compress_to_vec_zlib, inflate::decompress_to_vec_zlib};

use crate::display::{AngleUnit, AppId};
use crate::math::DisplayFormat;
use super::state::ScreenMode;
use super::Cg50Os;

const MAGIC: &[u8; 8] = b"CG50OS\x00\x01";

fn put_str(out: &mut Vec<u8>, s: &str) {
    let b = s.as_bytes();
    out.extend_from_slice(&(b.len() as u32).to_le_bytes());
    out.extend_from_slice(b);
}
fn get_str(data: &[u8], pos: &mut usize) -> Option<String> {
    if *pos + 4 > data.len() { return None; }
    let len = u32::from_le_bytes(data[*pos..*pos + 4].try_into().ok()?) as usize;
    *pos += 4;
    if *pos + len > data.len() { return None; }
    let s = String::from_utf8(data[*pos..*pos + len].to_vec()).ok()?;
    *pos += len;
    Some(s)
}
fn put_f64(out: &mut Vec<u8>, v: f64) { out.extend_from_slice(&v.to_le_bytes()); }
fn get_f64(data: &[u8], pos: &mut usize) -> Option<f64> {
    if *pos + 8 > data.len() { return None; }
    let v = f64::from_le_bytes(data[*pos..*pos + 8].try_into().ok()?);
    *pos += 8;
    Some(v)
}

pub fn save_os(os: &Cg50Os) -> Vec<u8> {
    let mut raw = Vec::with_capacity(2048);
    let (m_tag, m_app) = match os.mode {
        ScreenMode::MainMenu => (0u8, os.menu_sel as u8),
        ScreenMode::Setup => (1, os.setup_row as u8),
        ScreenMode::App(a) => (2, a as u8),
        ScreenMode::PowerOff => (3, 0),
    };
    raw.extend_from_slice(&[m_tag, m_app, os.menu_sel as u8, os.setup.math_io as u8, os.setup.mixed_frac as u8,
        match os.setup.angle { AngleUnit::Deg => 0, AngleUnit::Rad => 1, AngleUnit::Gra => 2 },
        match os.setup.display_fmt { DisplayFormat::Norm1 => 0, DisplayFormat::Norm2 => 1, DisplayFormat::Fix(_) => 2, DisplayFormat::Sci(_) => 3 },
        match os.setup.display_fmt { DisplayFormat::Fix(n) | DisplayFormat::Sci(n) => n, _ => 0 },
        os.setup.complex as u8, os.setup.grid as u8, os.setup.axes as u8, os.setup.labels as u8, os.setup.coord as u8]);
    for &v in &os.ctx.vars { put_f64(&mut raw, v); }
    for y in &os.ctx.y_funcs { put_str(&mut raw, y); }
    for &a in &os.graph.active { raw.push(a as u8); }
    for v in [os.graph.vwin.xmin, os.graph.vwin.xmax, os.graph.vwin.xscale, os.graph.vwin.ymin, os.graph.vwin.ymax, os.graph.vwin.yscale] { put_f64(&mut raw, v); }
    raw.extend_from_slice(&os.frame_counter.to_le_bytes());
    raw.push(os.graph.view as u8);
    put_str(&mut raw, &os.graph.gsolve_label);
    raw.extend_from_slice(&(os.graph.gsolve_idx as u32).to_le_bytes());
    raw.extend_from_slice(&(os.graph.gsolve_pts.len() as u32).to_le_bytes());
    for &(gx, gy) in &os.graph.gsolve_pts { put_f64(&mut raw, gx); put_f64(&mut raw, gy); }
    put_str(&mut raw, &os.run.input.buf);
    raw.extend_from_slice(&(os.run.history.len().min(32) as u32).to_le_bytes());
    for h in os.run.history.iter().rev().take(32).rev() {
        put_str(&mut raw, &h.expr);
        let flags = (h.force_decimal as u8) | match h.mixed_override { None => 0, Some(false) => 2, Some(true) => 4 };
        raw.push(flags);
    }
    let comp = compress_to_vec_zlib(&raw, 6);
    let mut h = Hasher::new(); h.update(&comp);
    let mut out = Vec::with_capacity(12 + comp.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&h.finalize().to_le_bytes());
    out.extend_from_slice(&comp);
    out
}

pub fn load_os(os: &mut Cg50Os, data: &[u8]) -> Result<(), &'static str> {
    if data.len() < 12 || &data[0..8] != MAGIC { return Err("Invalid OS state"); }
    let expected = u32::from_le_bytes(data[8..12].try_into().map_err(|_| "Bad CRC")?);
    let mut h = Hasher::new(); h.update(&data[12..]);
    if h.finalize() != expected { return Err("Corrupt OS state"); }
    let raw = decompress_to_vec_zlib(&data[12..]).map_err(|_| "Decompress failed")?;
    if raw.len() < 13 { return Err("Truncated state"); }
    let mut p = 13usize;
    os.menu_sel = (raw[2] as usize).min(11);
    os.mode = match raw[0] { 0 => ScreenMode::MainMenu, 1 => ScreenMode::Setup, 2 => ScreenMode::App(AppId::from_u8(raw[1])), _ => ScreenMode::PowerOff };
    os.setup.math_io = raw[3] != 0; os.setup.mixed_frac = raw[4] != 0;
    os.setup.angle = match raw[5] { 1 => AngleUnit::Rad, 2 => AngleUnit::Gra, _ => AngleUnit::Deg };
    os.setup.display_fmt = match raw[6] { 1 => DisplayFormat::Norm2, 2 => DisplayFormat::Fix(raw[7]), 3 => DisplayFormat::Sci(raw[7]), _ => DisplayFormat::Norm1 };
    os.setup.complex = raw[8] != 0; os.setup.grid = raw[9] != 0; os.setup.axes = raw[10] != 0; os.setup.labels = raw[11] != 0; os.setup.coord = raw[12] != 0;
    os.sync_ctx_from_setup();
    for i in 0..28 { os.ctx.vars[i] = get_f64(&raw, &mut p).ok_or("Truncated")?; }
    for i in 0..6 { os.ctx.y_funcs[i] = get_str(&raw, &mut p).ok_or("Truncated")?; }
    for i in 0..6 { os.graph.active[i] = *raw.get(p).ok_or("Truncated")? != 0; p += 1; }
    os.graph.vwin.xmin = get_f64(&raw, &mut p).ok_or("Truncated")?; os.graph.vwin.xmax = get_f64(&raw, &mut p).ok_or("Truncated")?;
    os.graph.vwin.xscale = get_f64(&raw, &mut p).ok_or("Truncated")?; os.graph.vwin.ymin = get_f64(&raw, &mut p).ok_or("Truncated")?;
    os.graph.vwin.ymax = get_f64(&raw, &mut p).ok_or("Truncated")?; os.graph.vwin.yscale = get_f64(&raw, &mut p).ok_or("Truncated")?;
    if p + 8 <= raw.len() { os.frame_counter = u64::from_le_bytes(raw[p..p + 8].try_into().unwrap()); p += 8; }
    if p < raw.len() {
        os.graph.view = match raw[p] {
            1 => super::app_states::GraphView::Plot, 2 => super::app_states::GraphView::VWin,
            3 => super::app_states::GraphView::Trace, 4 => super::app_states::GraphView::Zoom,
            5 => super::app_states::GraphView::Sketch, 6 => super::app_states::GraphView::GSolve,
            7 => super::app_states::GraphView::GSolveRes, _ => super::app_states::GraphView::FuncList,
        };
        p += 1;
    }
    if let Some(lbl) = get_str(&raw, &mut p) { os.graph.gsolve_label = lbl; }
    if p + 8 <= raw.len() {
        os.graph.gsolve_idx = u32::from_le_bytes(raw[p..p + 4].try_into().unwrap()) as usize; p += 4;
        let pts_len = u32::from_le_bytes(raw[p..p + 4].try_into().unwrap()) as usize; p += 4;
        os.graph.gsolve_pts.clear();
        for _ in 0..pts_len {
            if let (Some(gx), Some(gy)) = (get_f64(&raw, &mut p), get_f64(&raw, &mut p)) { os.graph.gsolve_pts.push((gx, gy)); }
        }
    }
    os.run.input.set(&get_str(&raw, &mut p).ok_or("Truncated")?);
    if p + 4 <= raw.len() {
        let count = u32::from_le_bytes(raw[p..p + 4].try_into().unwrap()) as usize; p += 4;
        os.run.history.clear();
        for _ in 0..count {
            let expr = get_str(&raw, &mut p).ok_or("Truncated")?;
            let flags = *raw.get(p).ok_or("Truncated")?; p += 1;
            let fd = (flags & 1) != 0;
            let mixed_override = match (flags >> 1) & 3 { 1 => Some(false), 2 => Some(true), _ => None };
            let res = crate::math::eval_expr(&expr, &mut os.ctx).map_err(|e| e.to_string());
            os.run.history.push(super::state::HistoryEntry { expr, result: res, force_decimal: fd, mixed_override });
        }
    }
    os.dirty = true;
    Ok(())
}
