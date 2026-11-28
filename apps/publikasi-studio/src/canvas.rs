//! Kanvas: spread dirender oleh mesin, penanda (panduan, bingkai, seleksi, kursor) digambar di
//! atasnya sebagai vektor, dan masukan mouse/papan ketik diteruskan ke alat aktif.

use egui::{Color32, ColorImage, Pos2, Rect, Sense, Stroke, TextureHandle, TextureOptions, Vec2, pos2, vec2};
use serde_json::json;
use tataletak_engine::ViewInfo;
use tataletak_geom::{Affine, Point, kurbo};
use tataletak_tools::{CanvasLayout, Mods, Overlay, PointerEvent, PointerKind, ToolKey};

use crate::app::Studio;
use crate::theme;

pub struct Canvas {
    /// Piksel layar (logis) per poin dokumen.
    pub zoom: f64,
    /// Posisi titik asal kanvas relatif terhadap sudut kiri-atas area kanvas.
    pub pan: Vec2,
    pub fit_pending: bool,
    /// Alat teks sedang menerima ketikan (pintasan satu huruf dimatikan).
    pub text_mode: bool,
    /// Id widget kanvas (untuk membedakan fokus kanvas dari kolom isian).
    pub widget_id: Option<egui::Id>,
    /// Alat Kotak teks: seret untuk membuat bingkai teks baru di mana saja.
    pub textbox: bool,
    tb_origin: Option<Pos2>,
    /// Pipet layar: klik berikutnya di kanvas mengambil warna piksel untuk panel Warna.
    pub pick_color: bool,
    /// Snap ke panduan/tepi halaman/margin, grid dokumen, panduan cerdas (Tampilan › …).
    pub snap: tataletak_tools::SnapView,
    pub show_grid: bool,
    /// Piksel render terakhir (untuk pipet) dan tampilan saat dirender (untuk geser/zoom mulus).
    pixels: Vec<u8>,
    px_size: (u32, u32),
    rendered_view: (f64, Vec2),
    last_view_change: f64,
    renderer: tataletak_render::Renderer,
    texture: Option<TextureHandle>,
    key: Option<(u64, u64, i64, i64, i64, u32, u32)>,
    last_pos: Option<Pos2>,
    panning: bool,
    rect: Rect,
}

impl Default for Canvas {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            pan: vec2(40.0, 40.0),
            fit_pending: true,
            text_mode: false,
            widget_id: None,
            textbox: false,
            tb_origin: None,
            pick_color: false,
            snap: tataletak_tools::SnapView::FACTORY,
            show_grid: false,
            pixels: Vec::new(),
            px_size: (0, 0),
            rendered_view: (1.0, Vec2::ZERO),
            last_view_change: 0.0,
            renderer: tataletak_render::Renderer::new(),
            texture: None,
            key: None,
            last_pos: None,
            panning: false,
            rect: Rect::NOTHING,
        }
    }
}

impl Canvas {
    fn to_screen(&self, p: Point) -> Pos2 {
        pos2(self.rect.left() + self.pan.x + (p.x * self.zoom) as f32, self.rect.top() + self.pan.y + (p.y * self.zoom) as f32)
    }
    fn to_canvas(&self, p: Pos2) -> Point {
        Point::new(((p.x - self.rect.left() - self.pan.x) / self.zoom as f32) as f64, ((p.y - self.rect.top() - self.pan.y) / self.zoom as f32) as f64)
    }
    /// Titik kanvas di tengah area tampilan.
    pub fn center_point(&self) -> Point {
        self.to_canvas(self.rect.center())
    }
    /// Gulir dan perbesar agar persegi kanvas `r` tampil utuh.
    pub fn show_rect(&mut self, r: tataletak_geom::Rect) {
        let avail = self.rect.size() - vec2(80.0, 80.0);
        self.zoom = ((avail.x as f64 / r.width().max(1.0)).min(avail.y as f64 / r.height().max(1.0))).clamp(0.05, 8.0);
        let c = pos2(((r.x0 + r.x1) / 2.0 * self.zoom) as f32, ((r.y0 + r.y1) / 2.0 * self.zoom) as f32);
        self.pan = self.rect.size() / 2.0 - c.to_vec2();
    }
    pub fn set_zoom_centered(&mut self, z: f64) {
        let c = self.rect.center();
        self.zoom_at(z, c);
    }
    fn zoom_at(&mut self, z: f64, at: Pos2) {
        let z = z.clamp(0.05, 40.0);
        let before = self.to_canvas(at);
        self.zoom = z;
        let after = self.to_screen(before);
        self.pan += at - after;
    }
    fn fit(&mut self, layout: &CanvasLayout) {
        let Some(first) = layout.slots.first() else { return };
        // Lebar: spread terlebar (dua halaman berhadapan); tinggi: satu spread.
        let (mut x0, mut x1) = (first.bounds.x0, first.bounds.x1);
        for s in &layout.slots {
            x0 = x0.min(s.bounds.x0);
            x1 = x1.max(s.bounds.x1);
        }
        let h = first.bounds.height().max(1.0);
        let avail = self.rect.size() - vec2(80.0, 80.0);
        self.zoom = ((avail.x as f64 / (x1 - x0).max(1.0)).min(avail.y as f64 / h)).clamp(0.05, 8.0);
        let cx = ((x0 + x1) / 2.0 * self.zoom) as f32;
        let top = (first.bounds.y0 * self.zoom) as f32;
        self.pan = vec2(self.rect.width() / 2.0 - cx, 40.0 - top);
        self.fit_pending = false;
    }
    fn view(&self) -> ViewInfo {
        ViewInfo { snap: self.snap, ..ViewInfo::at_zoom(self.zoom) }
    }
}

fn mods_of(m: egui::Modifiers, space: bool) -> Mods {
    Mods { shift: m.shift, alt: m.alt, cmd: m.command, ctrl: m.ctrl && cfg!(target_os = "macos"), space }
}

fn tool_key(k: egui::Key) -> Option<ToolKey> {
    use egui::Key as K;
    Some(match k {
        K::Enter => ToolKey::Enter,
        K::Escape => ToolKey::Escape,
        K::Backspace => ToolKey::Backspace,
        K::Delete => ToolKey::Delete,
        K::ArrowUp => ToolKey::Up,
        K::ArrowDown => ToolKey::Down,
        K::ArrowLeft => ToolKey::Left,
        K::ArrowRight => ToolKey::Right,
        K::Home => ToolKey::Home,
        K::End => ToolKey::End,
        K::Tab => ToolKey::Tab,
        K::PageUp => ToolKey::PageUp,
        K::PageDown => ToolKey::PageDown,
        _ => return None,
    })
}

fn cursor_icon(c: tataletak_tools::Cursor) -> egui::CursorIcon {
    use egui::CursorIcon as E;
    use tataletak_tools::Cursor as C;
    match c {
        C::Move => E::Move,
        C::Crosshair => E::Crosshair,
        C::ResizeH => E::ResizeHorizontal,
        C::ResizeV => E::ResizeVertical,
        C::ResizeNwSe => E::ResizeNwSe,
        C::ResizeNeSw => E::ResizeNeSw,
        C::Rotate => E::Alias,
        _ => {
            let name = format!("{c:?}");
            if name.contains("Text") || name.contains("Type") || name.contains("IBeam") {
                E::Text
            } else if name.contains("Hand") || name.contains("Grab") {
                E::Grab
            } else if name.contains("Zoom") {
                E::ZoomIn
            } else {
                E::Default
            }
        }
    }
}

pub fn show(app: &mut Studio, ui: &mut egui::Ui) {
    let (rect, resp) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
    app.canvas.widget_id = Some(resp.id);
    app.canvas.rect = rect;
    let ctx = ui.ctx().clone();
    let layout = app.session.layout();
    // Sesuaikan tampilan hanya setelah area kanvas punya ukuran nyata.
    if app.canvas.fit_pending && rect.width() > 50.0 && rect.height() > 50.0 && !layout.slots.is_empty() {
        app.canvas.fit(&layout);
    }
    let Some(st) = app.session.active() else { return };
    let doc = st.doc.clone();
    let uid = st.uid;
    let revision = st.revision;
    let selection = st.selection.clone();

    // --- render isi dokumen (hanya bila tampilan atau dokumen berubah)
    let ppp = ctx.pixels_per_point();
    let (w, h) = ((rect.width() * ppp).max(1.0) as u32, (rect.height() * ppp).max(1.0) as u32);
    let key = (uid, revision, (app.canvas.zoom * 1000.0) as i64, app.canvas.pan.x as i64, app.canvas.pan.y as i64, w, h);
    let now = ctx.input(|i| i.time);
    let c = &mut app.canvas;
    // Geser/zoom mulus: selama tampilan bergerak (dokumen tak berubah), gambar lama digeser/
    // diskalakan; render tajam sesudah gerakan berhenti ±0,12 dtk.
    let doc_same = c.key.is_some_and(|k| k.0 == uid && k.1 == revision && k.5 == w && k.6 == h);
    let view_moved = c.key.is_some_and(|k| k.2 != key.2 || k.3 != key.3 || k.4 != key.4);
    if view_moved && doc_same {
        if c.last_view_change == 0.0 {
            c.last_view_change = now;
        }
        if now - c.last_view_change < 0.12 {
            ctx.request_repaint_after(std::time::Duration::from_millis(40));
        }
    }
    let settle = !(view_moved && doc_same) || now - c.last_view_change >= 0.12;
    if (c.key != Some(key) && settle) || c.texture.is_none() {
        c.last_view_change = 0.0;
        let placed: Vec<tataletak_render::Placed> = layout.slots.iter().map(|s| tataletak_render::Placed { spread: s.spread, xf: s.xf }).collect();
        let view = Affine::translate((c.pan.x as f64 * ppp as f64, c.pan.y as f64 * ppp as f64)) * Affine::scale(c.zoom * ppp as f64);
        let opts = tataletak_render::RenderOptions { paper: true, page_shadow: true, ..Default::default() };
        let img = c.renderer.render(&doc, &app.session.cache, &placed, (w, h), view, &opts);
        let color = ColorImage::from_rgba_premultiplied([img.width as usize, img.height as usize], &img.pixels);
        match &mut c.texture {
            Some(t) => t.set(color, TextureOptions::LINEAR),
            None => c.texture = Some(ctx.load_texture("ps-canvas", color, TextureOptions::LINEAR)),
        }
        c.key = Some(key);
        c.pixels = img.pixels.clone();
        c.px_size = (img.width, img.height);
        c.rendered_view = (c.zoom, c.pan);
        // Gambar yang dimuat di latar: render lagi sampai semuanya siap.
        if c.renderer.images_pending() {
            c.key = None;
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
    }
    let painter = ui.painter_at(rect);
    if let Some(t) = &app.canvas.texture {
        // Gambar terakhir dipetakan ke tampilan sekarang (sama persis bila tampilan tak berubah).
        let (z0, p0) = app.canvas.rendered_view;
        let k = (app.canvas.zoom / z0) as f32;
        let map = |s: Pos2| rect.min + app.canvas.pan + (s - rect.min - p0) * k;
        painter.image(t.id(), Rect::from_min_max(map(rect.min), map(rect.max)), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    }

    // --- penanda: margin & kolom, tepi bingkai, seleksi
    let cv = &app.canvas;
    if cv.show_grid {
        let g = &doc.settings.grid;
        for slot in &layout.slots {
            let Some(spread) = doc.spread(slot.spread) else { continue };
            for page in &spread.pages {
                let a = slot.xf * Affine::translate((page.x, 0.0));
                let major = g.horizontal.max(1.0);
                let sub = (g.subdivisions.max(1)) as f64;
                let step = if major / sub * cv.zoom >= 6.0 { major / sub } else { major };
                let mut x = 0.0;
                let mut i = 0u32;
                while x <= page.width + 0.01 {
                    let strong = (x / major).fract().abs() < 1e-6 || step == major;
                    let col = if strong { Color32::from_rgba_unmultiplied(120, 140, 170, 90) } else { Color32::from_rgba_unmultiplied(120, 140, 170, 38) };
                    painter.line_segment([cv.to_screen(a * Point::new(x, 0.0)), cv.to_screen(a * Point::new(x, page.height))], Stroke::new(0.6, col));
                    x += step;
                    i += 1;
                    if i > 2000 {
                        break;
                    }
                }
                let major = g.vertical.max(1.0);
                let step = if major / sub * cv.zoom >= 6.0 { major / sub } else { major };
                let mut y = 0.0;
                let mut i = 0u32;
                while y <= page.height + 0.01 {
                    let strong = (y / major).fract().abs() < 1e-6 || step == major;
                    let col = if strong { Color32::from_rgba_unmultiplied(120, 140, 170, 90) } else { Color32::from_rgba_unmultiplied(120, 140, 170, 38) };
                    painter.line_segment([cv.to_screen(a * Point::new(0.0, y)), cv.to_screen(a * Point::new(page.width, y))], Stroke::new(0.6, col));
                    y += step;
                    i += 1;
                    if i > 2000 {
                        break;
                    }
                }
            }
        }
    }
    for slot in &layout.slots {
        let Some(spread) = doc.spread(slot.spread) else { continue };
        let n = spread.pages.len();
        for (i, page) in spread.pages.iter().enumerate() {
            let left_page = n > 1 && i == 0;
            let m = &page.margins;
            let (ml, mr) = if left_page { (m.outside, m.inside) } else { (m.inside, m.outside) };
            let a = slot.xf * Affine::translate((page.x, 0.0));
            let r = [
                Point::new(ml, m.top),
                Point::new(page.width - mr, m.top),
                Point::new(page.width - mr, page.height - m.bottom),
                Point::new(ml, page.height - m.bottom),
            ]
            .map(|p| cv.to_screen(a * p));
            painter.add(egui::Shape::closed_line(r.to_vec(), Stroke::new(1.0, theme::MARGIN_GUIDE.gamma_multiply(0.8))));
        }
        for it in &spread.items {
            let a = slot.xf * it.xf;
            draw_bbox(&painter, cv, a, &it.path.to_bezpath(), Stroke::new(0.8, theme::FRAME_EDGE));
        }
    }
    for id in &selection.items {
        if let (Some(loc), Some(it)) = (doc.find(*id), doc.item(*id))
            && let Some(slot) = layout.slot(loc.spread)
        {
            let a = slot.xf * doc.parent_xf(&loc) * it.xf;
            if let Some(r) = draw_bbox(&painter, cv, a, &it.path.to_bezpath(), Stroke::new(1.4, theme::SELECT)) {
                for p in handles(r) {
                    painter.rect(Rect::from_center_size(p, vec2(7.0, 7.0)), 1.0, Color32::WHITE, Stroke::new(1.2, theme::SELECT), egui::StrokeKind::Middle);
                }
            }
        }
    }
    // Port masuk/keluar bingkai teks terpilih (seperti InDesign): kotak di kiri atas & kanan bawah.
    // Tanda + merah = teks berlebih; klik port lalu klik bingkai lain/area kosong untuk menyambung.
    for id in &selection.items {
        let Some(it) = doc.item(*id) else { continue };
        let Some(tf) = it.text_frame() else { continue };
        let Some(story) = doc.stories.get(&tf.story) else { continue };
        let idx = story.frames.iter().position(|f| f == id).unwrap_or(0);
        let last = idx + 1 >= story.frames.len();
        let overset = last && app.session.cache.get(&doc, tf.story, None).is_overset();
        for out in [false, true] {
            let Some(c) = tataletak_tools::thread::port_center(&doc, &layout, *id, out, cv.zoom) else { continue };
            let p = cv.to_screen(c);
            let r = Rect::from_center_size(p, vec2(10.0, 10.0));
            let linked = if out { !last } else { idx > 0 };
            painter.rect(r, 1.5, Color32::WHITE, Stroke::new(1.2, if overset && out { theme::ERR } else { theme::SELECT }), egui::StrokeKind::Middle);
            if out && overset {
                let col = theme::ERR;
                painter.line_segment([r.center() - vec2(3.0, 0.0), r.center() + vec2(3.0, 0.0)], Stroke::new(1.6, col));
                painter.line_segment([r.center() - vec2(0.0, 3.0), r.center() + vec2(0.0, 3.0)], Stroke::new(1.6, col));
            } else if linked {
                let c0 = r.center();
                painter.add(egui::Shape::convex_polygon(vec![c0 + vec2(-2.5, -3.0), c0 + vec2(3.0, 0.0), c0 + vec2(-2.5, 3.0)], theme::SELECT, Stroke::NONE));
            }
        }
        // Garis sambungan ke bingkai berikutnya.
        if let Some(next) = story.frames.get(idx + 1)
            && let (Some(a), Some(b)) = (tataletak_tools::thread::port_center(&doc, &layout, *id, true, cv.zoom), tataletak_tools::thread::port_center(&doc, &layout, *next, false, cv.zoom))
        {
            painter.add(egui::Shape::dashed_line(&[cv.to_screen(a), cv.to_screen(b)], Stroke::new(1.0, theme::SELECT), 5.0, 4.0));
        }
    }
    // Sel tabel terpilih (seret melintasi sel): warnai tiap sel.
    if let Some(sel) = selection.cells {
        let cs = app.session.cache.get(&doc, sel.story, None);
        let selected = doc.story(sel.story).and_then(|s| s.tables.get(&sel.table)).map(|t| t.selected_owners(sel.range)).unwrap_or_default();
        for ft in &cs.frames {
            let (Some(loc), Some(it)) = (doc.find(ft.frame), doc.item(ft.frame)) else { continue };
            let Some(slot) = layout.slot(loc.spread) else { continue };
            let a = slot.xf * doc.parent_xf(&loc) * doc.text_xf(it);
            for t in ft.tables.iter().filter(|t| t.table == sel.table) {
                for c in t.cells.iter().filter(|c| selected.binary_search(&(c.row, c.col)).is_ok()) {
                    let q = [Point::new(c.rect.x0, c.rect.y0), Point::new(c.rect.x1, c.rect.y0), Point::new(c.rect.x1, c.rect.y1), Point::new(c.rect.x0, c.rect.y1)];
                    painter.add(egui::Shape::convex_polygon(q.iter().map(|p| cv.to_screen(a * *p)).collect(), theme::ACCENT.gamma_multiply(0.3), Stroke::NONE));
                }
            }
        }
    }
    // Kursor dan sorotan teks di dalam sel tabel (atau catatan kaki).
    if let Some(ts) = selection.text
        && selection.cells.is_none()
        && let Some(cell) = ts.cell
    {
        let cs = app.session.cache.get(&doc, ts.story, None);
        let found = match cell.footnote_id() {
            Some(id) => tataletak_compose::find_note(&cs, id).map(|(fi, n)| (fi, n.origin, n.text.clone())),
            None => tataletak_compose::find_cell(&cs, cell.table, cell.row, cell.col).map(|(fi, _, pc)| (fi, pc.origin, pc.text.clone())),
        };
        if let Some((fi, origin, text)) = found
            && let Some(ft) = cs.frames.get(fi)
            && let (Some(loc), Some(it)) = (doc.find(ft.frame), doc.item(ft.frame))
            && let Some(slot) = layout.slot(loc.spread)
        {
            let a = slot.xf * doc.parent_xf(&loc) * doc.text_xf(it);
            let m = a * tataletak_geom::Affine::translate(origin.to_vec2());
            let range = ts.range();
            if !range.is_empty()
                && let Some(cft) = text.frames.first()
            {
                for l in &cft.lines {
                    let (s, e) = (range.start.max(l.range.start), range.end.min(l.range.end));
                    if s > e || (s == e && !(l.range.end < range.end && e == l.range.end)) {
                        continue;
                    }
                    let past = e == l.range.end && range.end > l.range.end;
                    for q in tataletak_compose::highlight_quads(l, s, e, past) {
                        let pts: Vec<Pos2> = q.iter().map(|p| cv.to_screen(m * *p)).collect();
                        painter.add(egui::Shape::convex_polygon(pts, theme::ACCENT.gamma_multiply(0.35), Stroke::NONE));
                    }
                }
            }
            let caret = match cell.footnote_id() {
                Some(id) => tataletak_compose::note_caret(&cs, id, ts.focus),
                None => tataletak_compose::cell_caret(&cs, cell.table, cell.row, cell.col, ts.focus),
            };
            if ts.is_caret()
                && let Some((_, x, bl, asc, desc)) = caret
            {
                let p0 = cv.to_screen(a * Point::new(x, bl - asc));
                let p1 = cv.to_screen(a * Point::new(x, bl + desc));
                if (ctx.input(|i| i.time) * 1.6).fract() < 0.6 {
                    painter.line_segment([p0, p1], Stroke::new(1.5, Color32::BLACK));
                }
                ctx.request_repaint_after(std::time::Duration::from_millis(300));
            }
        }
    }
    // Kursor dan sorotan teks.
    if let Some(ts) = selection.text
        && ts.cell.is_none()
    {
        let cs = app.session.cache.get(&doc, ts.story, None);
        let range = ts.range();
        for ft in &cs.frames {
            let (Some(loc), Some(it)) = (doc.find(ft.frame), doc.item(ft.frame)) else { continue };
            let Some(slot) = layout.slot(loc.spread) else { continue };
            let a = slot.xf * doc.parent_xf(&loc) * doc.text_xf(it);
            if !range.is_empty() {
                for l in &ft.lines {
                    let s = range.start.max(l.range.start);
                    let e = range.end.min(l.range.end);
                    if s >= e {
                        continue;
                    }
                    for q in tataletak_compose::highlight_quads(l, s, e, false) {
                        let pts: Vec<Pos2> = q.iter().map(|p| cv.to_screen(a * *p)).collect();
                        painter.add(egui::Shape::convex_polygon(pts, theme::ACCENT.gamma_multiply(0.35), Stroke::NONE));
                    }
                }
            }
        }
        if ts.is_caret()
            && let Some((fi, x, bl, asc, desc)) = tataletak_compose::caret(&cs, ts.focus)
            && let Some(ft) = cs.frames.get(fi)
            && let (Some(loc), Some(it)) = (doc.find(ft.frame), doc.item(ft.frame))
            && let Some(slot) = layout.slot(loc.spread)
        {
            let a = slot.xf * doc.parent_xf(&loc) * doc.text_xf(it);
            let p0 = cv.to_screen(a * Point::new(x, bl - asc));
            let p1 = cv.to_screen(a * Point::new(x, bl + desc));
            let on = (ctx.input(|i| i.time) * 1.6).fract() < 0.6;
            if on {
                painter.line_segment([p0, p1], Stroke::new(1.5, Color32::BLACK));
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(300));
        }
    }
    // Penanda alat (marquee, pratinjau bingkai, garis bantu).
    for o in app.session.overlays(cv.view()) {
        match o {
            Overlay::Marquee(r) => {
                let rr = Rect::from_two_pos(cv.to_screen(Point::new(r.x0, r.y0)), cv.to_screen(Point::new(r.x1, r.y1)));
                painter.rect(rr, 0.0, theme::ACCENT.gamma_multiply(0.12), Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Middle);
            }
            Overlay::Path { path, color, .. } => {
                let col = Color32::from_rgb(color[0], color[1], color[2]);
                for poly in flatten(&path) {
                    let pts: Vec<Pos2> = poly.iter().map(|p| cv.to_screen(*p)).collect();
                    painter.add(egui::Shape::line(pts, Stroke::new(1.2, col)));
                }
            }
            Overlay::Line { a, b, color, .. } => {
                painter.line_segment([cv.to_screen(a), cv.to_screen(b)], Stroke::new(1.0, Color32::from_rgb(color[0], color[1], color[2])));
            }
            // Panduan cerdas (perataan tepi/tengah dengan objek lain atau halaman).
            Overlay::Guide { a, b } => {
                painter.line_segment([cv.to_screen(a), cv.to_screen(b)], Stroke::new(1.0, theme::SMART_GUIDE));
            }
            // Jarak sama antar objek.
            Overlay::Gap { a, b, label } => {
                let (pa, pb) = (cv.to_screen(a), cv.to_screen(b));
                painter.line_segment([pa, pb], Stroke::new(1.0, theme::SMART_GUIDE));
                pill(&painter, pos2((pa.x + pb.x) / 2.0, (pa.y + pb.y) / 2.0), &label, theme::SMART_GUIDE);
            }
            // Ukuran/posisi saat menggambar, menyeret, atau memutar.
            Overlay::Measure { p, text } => {
                pill(&painter, cv.to_screen(p) + vec2(18.0, 22.0), &text, Color32::from_rgb(40, 44, 52));
            }
            Overlay::Tip { p, text } | Overlay::Tag { p, text } => {
                pill(&painter, cv.to_screen(p) + vec2(14.0, -14.0), &text, Color32::from_rgb(40, 44, 52));
            }
            _ => {}
        }
    }

    // --- masukan
    let mods = ui.input(|i| i.modifiers);
    let space = ui.input(|i| i.key_down(egui::Key::Space)) && !app.canvas.text_mode;
    let hand = app.session.tool_id() == "hand" || space || ui.input(|i| i.pointer.middle_down());
    if resp.clicked() || resp.drag_started() {
        resp.request_focus();
    }
    // Gulir = geser, ⌘/Ctrl + gulir atau cubit = zoom.
    if resp.hovered() {
        let (scroll, zoom_delta, hover) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.pointer.hover_pos()));
        if zoom_delta != 1.0
            && let Some(at) = hover
        {
            let z = app.canvas.zoom * zoom_delta as f64;
            app.canvas.zoom_at(z, at);
        } else if scroll != Vec2::ZERO {
            app.canvas.pan += scroll;
        }
    }
    let pos = resp.interact_pointer_pos().or_else(|| resp.hover_pos());
    if hand {
        if resp.dragged() {
            app.canvas.pan += resp.drag_delta();
            app.canvas.panning = true;
        } else {
            app.canvas.panning = false;
        }
        ctx.set_cursor_icon(if resp.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
    } else if app.session.tool_id() == "zoom" {
        if resp.clicked()
            && let Some(p) = pos
        {
            let f = if mods.alt { 0.5 } else { 2.0 };
            let z = app.canvas.zoom * f;
            app.canvas.zoom_at(z, p);
        }
        ctx.set_cursor_icon(if mods.alt { egui::CursorIcon::ZoomOut } else { egui::CursorIcon::ZoomIn });
    } else if app.canvas.pick_color {
        ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
        if let Some(p) = pos {
            // Pratinjau warna di bawah kursor.
            if let Some(c) = sample(&app.canvas, p) {
                let r = Rect::from_min_size(p + vec2(14.0, 14.0), vec2(26.0, 26.0));
                ui.painter().rect_filled(r, 6.0, Color32::from_rgb(c[0], c[1], c[2]));
                ui.painter().rect_stroke(r, 6.0, Stroke::new(2.0, Color32::WHITE), egui::StrokeKind::Outside);
                if resp.clicked() {
                    crate::panels::color::set_picked(c);
                    app.canvas.pick_color = false;
                    app.panel = crate::panels::Panel::Color;
                    app.status = Some((true, format!("Warna diambil: #{:02X}{:02X}{:02X}. Klik \"Terapkan warna ini\" di panel Warna.", c[0], c[1], c[2])));
                }
            }
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            app.canvas.pick_color = false;
        }
    } else if app.canvas.textbox && !app.canvas.text_mode {
        ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
        if let Some(o) = ui.input(|i| if i.pointer.primary_pressed() { i.pointer.press_origin() } else { None }).filter(|o| rect.contains(*o)) {
            app.canvas.tb_origin = Some(o);
        }
        if let (Some(o), Some(p)) = (app.canvas.tb_origin, pos) {
            let r = Rect::from_two_pos(o, p);
            ui.painter().rect_stroke(r, 0.0, Stroke::new(1.2, theme::ACCENT), egui::StrokeKind::Middle);
            if resp.drag_stopped() || resp.clicked() {
                app.canvas.tb_origin = None;
                create_text_box(app, o, p);
            }
        }
    } else if let Some(p) = pos {
        let cp = app.canvas.to_canvas(p);
        let m = mods_of(mods, space);
        let view = app.canvas.view();
        let send_at = |app: &mut Studio, kind: PointerKind, clicks: u8, at: Point| {
            let ev = PointerEvent { kind, pos: at, mods: m, clicks };
            if let Err(e) = app.session.pointer(&ev, view) {
                app.status = Some((false, e.to_string()));
            }
        };
        let send = |app: &mut Studio, kind: PointerKind, clicks: u8| send_at(app, kind, clicks, cp);
        // Tekan dikirim sekali, tepat di titik tekan (bukan setelah mouse bergeser melewati ambang
        // seret), agar pegangan ubah-ukuran/putar yang kecil tetap kena.
        let press = ui.input(|i| if i.pointer.primary_pressed() { i.pointer.press_origin() } else { None }).filter(|o| rect.contains(*o) && resp.hovered());
        let primary_drag = resp.dragged_by(egui::PointerButton::Primary);
        if resp.double_clicked() {
            send(app, PointerKind::DoubleClick, 2);
        } else if let Some(origin) = press {
            let at = app.canvas.to_canvas(origin);
            send_at(app, PointerKind::Down, 1, at);
        } else if primary_drag {
            send(app, PointerKind::Drag, 0);
        }
        if resp.drag_stopped_by(egui::PointerButton::Primary) || resp.clicked() {
            send(app, PointerKind::Up, 0);
        }
        // Klik kanan memilih objek di bawah kursor dulu (kecuali di dalam pilihan saat ini).
        if resp.secondary_clicked() && !app.canvas.text_mode && matches!(app.session.tool_id(), "selection" | "directSelection") {
            let inside = crate::controlbar::bounds_of(&app.session).is_some_and(|b| b.contains(cp));
            if !inside {
                send(app, PointerKind::Down, 1);
                send(app, PointerKind::Up, 0);
            }
        }
        if resp.hovered() && !resp.dragged() && app.canvas.last_pos != Some(p) {
            send(app, PointerKind::Move, 0);
        }
        app.canvas.last_pos = Some(p);
        if resp.hovered() {
            let c = app.session.cursor(cp, m, view);
            ctx.set_cursor_icon(cursor_icon(c));
            if matches!(c, tataletak_tools::Cursor::LoadedText) {
                let at = p + vec2(16.0, 16.0);
                ui.painter().rect_filled(Rect::from_center_size(at, vec2(22.0, 22.0)), 5.0, theme::ACCENT);
                crate::icons::paint(ui.painter(), Rect::from_center_size(at, vec2(14.0, 14.0)), crate::icons::Icon::Text, egui::Color32::WHITE);
                app.status = Some((true, "Teks termuat: klik bingkai teks untuk menyambung, atau klik/seret di area kosong untuk membuat bingkai lanjutan. Esc membatalkan.".into()));
            }
            // Penanda putar di samping kursor: zona di luar sudut pegangan memutar objek.
            if matches!(c, tataletak_tools::Cursor::Rotate) {
                let at = p + vec2(14.0, 14.0);
                ui.painter().circle_filled(at, 10.0, theme::ACCENT);
                crate::icons::paint(ui.painter(), Rect::from_center_size(at, vec2(13.0, 13.0)), crate::icons::Icon::Rotate, egui::Color32::WHITE);
            }
        }
    }

    resp.context_menu(|ui| context_menu(app, ui));
    if app.session.active().is_some_and(|st| st.editing_parents) {
        let r = egui::Rect::from_center_size(egui::pos2(rect.center().x, rect.top() + 22.0), vec2(420.0, 30.0));
        ui.painter().rect_filled(r, 15.0, theme::ACCENT);
        ui.painter().text(r.left_center() + vec2(16.0, 0.0), egui::Align2::LEFT_CENTER, "Mengedit halaman induk — berlaku di semua halaman", egui::FontId::proportional(12.5), egui::Color32::WHITE);
        let br = egui::Rect::from_min_size(egui::pos2(r.right() - 74.0, r.top() + 4.0), vec2(66.0, 22.0));
        if ui.put(br, egui::Button::new(egui::RichText::new("Selesai").strong()).fill(egui::Color32::from_white_alpha(40)).corner_radius(11)).clicked() {
            crate::design::edit_parent(app, None);
        }
    }

    // Ketikan ke alat teks.
    app.canvas.text_mode = app.session.wants_text();
    if resp.has_focus() || app.canvas.text_mode {
        let events = ui.input(|i| i.events.clone());
        let view = app.canvas.view();
        for e in events {
            match e {
                egui::Event::Text(t) if app.canvas.text_mode && !mods.command => {
                    app.run("text.insert", json!({ "text": t }));
                }
                egui::Event::Key { key, pressed: true, modifiers, .. } => {
                    if let Some(k) = tool_key(key)
                        && (app.canvas.text_mode || matches!(k, ToolKey::Escape | ToolKey::Up | ToolKey::Down | ToolKey::Left | ToolKey::Right))
                    {
                        let _ = app.session.tool_key(k, mods_of(modifiers, false), view);
                    }
                }
                _ => {}
            }
        }
        if app.canvas.text_mode {
            // Teks ke kanvas, bukan ke pintasan atau widget lain.
            ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: true }));
            resp.request_focus();
        }
    }
}

/// Gambar kotak batas sebuah jalur (koordinat item → kanvas) dan kembalikan sudut-sudutnya di layar.
fn draw_bbox(painter: &egui::Painter, cv: &Canvas, a: Affine, path: &kurbo::BezPath, stroke: Stroke) -> Option<[Pos2; 4]> {
    let b = kurbo::Shape::bounding_box(path);
    if !b.is_finite() || (b.width() == 0.0 && b.height() == 0.0) {
        return None;
    }
    let pts = [Point::new(b.x0, b.y0), Point::new(b.x1, b.y0), Point::new(b.x1, b.y1), Point::new(b.x0, b.y1)].map(|p| cv.to_screen(a * p));
    painter.add(egui::Shape::closed_line(pts.to_vec(), stroke));
    Some(pts)
}

fn handles(r: [Pos2; 4]) -> Vec<Pos2> {
    let mid = |a: Pos2, b: Pos2| pos2((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    vec![r[0], r[1], r[2], r[3], mid(r[0], r[1]), mid(r[1], r[2]), mid(r[2], r[3]), mid(r[3], r[0])]
}

fn flatten(path: &kurbo::BezPath) -> Vec<Vec<Point>> {
    let mut out = Vec::new();
    let mut cur: Vec<Point> = Vec::new();
    kurbo::flatten(path, 0.5, |el| match el {
        kurbo::PathEl::MoveTo(p) => {
            if cur.len() > 1 {
                out.push(std::mem::take(&mut cur));
            }
            cur = vec![p];
        }
        kurbo::PathEl::LineTo(p) => cur.push(p),
        kurbo::PathEl::ClosePath => {
            if let Some(f) = cur.first().copied() {
                cur.push(f);
            }
        }
        _ => {}
    });
    if cur.len() > 1 {
        out.push(cur);
    }
    out
}

/// Menu klik kanan: perintah yang paling sering dipakai untuk pilihan saat ini.
fn context_menu(app: &mut Studio, ui: &mut egui::Ui) {
    ui.set_min_width(220.0);
    let (has_sel, text, cells) = app.session.active().map_or((false, false, false), |d| (!d.selection.items.is_empty(), d.selection.text.is_some(), d.selection.cells.is_some()));
    let item = |ui: &mut egui::Ui, label: &str, key: &str, enabled: bool| -> bool {
        ui.add_enabled(enabled, egui::Button::new(label).shortcut_text(key)).clicked()
    };
    if item(ui, "Potong", "⌘X", has_sel || text) {
        app.copy(ui.ctx(), true);
        ui.close();
    }
    if item(ui, "Salin", "⌘C", has_sel || text) {
        app.copy(ui.ctx(), false);
        ui.close();
    }
    if item(ui, "Tempel", "⌘V", true) {
        app.paste(None);
        ui.close();
    }
    if item(ui, "Duplikat", "", has_sel) {
        app.run("edit.duplicate", json!({}));
        ui.close();
    }
    if item(ui, "Hapus", "⌫", has_sel || text) {
        app.run("edit.clear", json!({}));
        ui.close();
    }
    if cells {
        ui.separator();
        for (label, id) in [("Sisipkan baris di bawah", "table.insertRowBelow"), ("Sisipkan kolom di kanan", "table.insertColumnRight"), ("Gabungkan sel", "table.merge"), ("Hapus baris", "table.deleteRow"), ("Hapus kolom", "table.deleteColumn")] {
            if item(ui, label, "", true) {
                app.run(id, json!({}));
                ui.close();
            }
        }
    }
    if has_sel && !text {
        ui.separator();
        for (label, id, p) in [
            ("Putar 90° ke kiri", "transform.rotate", json!({ "angle": 90 })),
            ("Putar 90° ke kanan", "transform.rotate", json!({ "angle": -90 })),
            ("Balik mendatar", "transform.flip", json!({ "axis": "horizontal" })),
            ("Balik tegak", "transform.flip", json!({ "axis": "vertical" })),
        ] {
            if item(ui, label, "", true) {
                app.run(id, p);
                ui.close();
            }
        }
        ui.menu_button("Lilit teks", |ui| {
            for (label, p) in [
                ("Tanpa lilit", json!({ "mode": "none" })),
                ("Kotak (Square)", json!({ "mode": "boundingBox", "offset": 6 })),
                ("Kontur (Tight)", json!({ "mode": "contour", "offset": 6, "contour": "boundingBox" })),
                ("Atas dan bawah", json!({ "mode": "jumpObject", "offset": 6 })),
            ] {
                if ui.button(label).clicked() {
                    app.run("object.textWrap", p);
                    ui.close();
                }
            }
        });
        ui.separator();
        for (label, id) in [("Bawa ke paling depan", "object.bringToFront"), ("Kirim ke paling belakang", "object.sendToBack"), ("Kelompokkan", "object.group"), ("Pisahkan kelompok", "object.ungroup"), ("Kunci posisi", "object.lock")] {
            if item(ui, label, "", true) {
                app.run(id, json!({}));
                ui.close();
            }
        }
    }
    if !has_sel && !text {
        ui.separator();
        if item(ui, "Sisipkan gambar konten…", "⌘D", true) {
            app.place_image();
            ui.close();
        }
        if item(ui, "Gambar bebas (tanpa keterangan)…", "", true) {
            app.place_free_image();
            ui.close();
        }
        if item(ui, "Sisipkan tabel BPS", "", true) {
            let spec = crate::panels::current_table_spec();
            crate::bpstable::insert(app, &spec);
            ui.close();
        }
        if item(ui, "Pilih semua", "⌘A", true) {
            app.run("edit.selectAll", json!({}));
            ui.close();
        }
    }
}

/// Buat bingkai teks dari seretan layar `a`→`b` (klik tanpa seret: kotak 180×60 pt), lalu
/// pindah ke alat Teks dengan kursor di dalamnya, seperti alat Teks InDesign.
fn create_text_box(app: &mut Studio, a: Pos2, b: Pos2) {
    let (ca, cb) = (app.canvas.to_canvas(a), app.canvas.to_canvas(b));
    let layout = app.session.layout();
    let Some(st) = app.session.active() else { return };
    let Some((sr, _)) = layout.page_at(&st.doc, ca) else {
        app.status = Some((false, "Mulai seret di atas halaman untuk membuat kotak teks.".into()));
        return;
    };
    let Some(slot) = layout.slot(sr) else { return };
    let inv = slot.xf.inverse();
    let (p, q) = (inv * ca, inv * cb);
    let (mut x0, mut y0, mut x1, mut y1) = (p.x.min(q.x), p.y.min(q.y), p.x.max(q.x), p.y.max(q.y));
    if x1 - x0 < 8.0 && y1 - y0 < 8.0 {
        (x0, y0, x1, y1) = (p.x, p.y, p.x + 180.0, p.y + 60.0);
    }
    let spread = match sr {
        tataletak_doc::SpreadRef::Doc(i) => json!(i),
        tataletak_doc::SpreadRef::Parent(i) => json!({ "kind": "parent", "index": i }),
    };
    let Some(r) = app.run("frame.create", json!({ "spread": spread, "rect": [x0, y0, x1, y1], "content": "text" })) else { return };
    app.session.set_tool("type");
    app.canvas.textbox = false;
    if app.run("text.placeCaret", json!({ "frame": r["id"], "point": [x0 + 2.0, y0 + 2.0] })).is_some() {
        app.status = Some((true, "Kotak teks dibuat — ketik sekarang. Tarik pegangannya (alat Pilih) untuk mengubah ukuran; port kanan bawah untuk menyambung.".into()));
    }
}

/// Label kecil membulat (ukuran saat menyeret, jarak panduan cerdas).
fn pill(painter: &egui::Painter, at: Pos2, text: &str, bg: Color32) {
    let galley = painter.layout_no_wrap(text.to_string(), egui::FontId::proportional(11.0), Color32::WHITE);
    let r = Rect::from_min_size(at, galley.size() + vec2(10.0, 4.0));
    painter.rect_filled(r, 4.0, bg);
    painter.galley(r.min + vec2(5.0, 2.0), galley, Color32::WHITE);
}

/// Warna piksel kanvas di titik layar `p` (untuk pipet).
pub fn sample(cv: &Canvas, p: Pos2) -> Option<[u8; 3]> {
    let (w, h) = cv.px_size;
    if w == 0 || !cv.rect.contains(p) {
        return None;
    }
    let x = ((p.x - cv.rect.min.x) / cv.rect.width() * w as f32) as usize;
    let y = ((p.y - cv.rect.min.y) / cv.rect.height() * h as f32) as usize;
    let i = (y.min(h as usize - 1) * w as usize + x.min(w as usize - 1)) * 4;
    let px = cv.pixels.get(i..i + 4)?;
    let a = px[3].max(1) as f32 / 255.0;
    Some([px[0], px[1], px[2]].map(|c| (c as f32 / a).round().min(255.0) as u8))
}
