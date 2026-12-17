//! The PDF viewer: hayro rasterises only the pages in view, off the UI thread,
//! into a bounded per-document cache (D-0068).

use std::collections::{BTreeMap, VecDeque};
use std::ops::Range;
use std::sync::Arc;

use gpui_kit::base::Disableable as _;
use gpui_kit::{IsZero as _, ObjectFit, RenderImage, img};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::{DecryptionError, LoadPdfError, Pdf};
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::vello_cpu::peniko::ImageAlphaType;
use hayro::{PixmapSettings, RenderCache, RenderSettings};

use super::*;

const MAX_CACHE_BYTES: usize = 64 * 1024 * 1024;
const MAX_CACHED_PAGES: usize = 32;
/// Raster jobs running at once for one document: enough to render both pages a
/// fit-width viewport usually shows, without piling up work while zooming.
// shortcut: two concurrent page jobs per document, upgrade when heavy pages on a
// many-core host make a second visible page wait noticeably.
const MAX_JOBS_PER_DOC: usize = 2;
/// Upper bound on one raster page: 40 MB at RGBA8, below the cache budget.
const MAX_PAGE_PIXELS: f64 = 10_000_000.0;
const MAX_PAGE_DIM: f32 = 8192.0;
const ZOOM_MIN: f32 = 0.5;
const ZOOM_MAX: f32 = 4.0;
const ZOOM_STEP: f32 = 1.25;
const ZOOM_WHEEL_PER_PIXEL: f32 = 0.0025;
const MIN_PAGE_WIDTH: f32 = 64.0;
const LEVEL_MIN: i32 = -6;
const LEVEL_MAX: i32 = 8;
/// Render-scale buckets: a page changes raster level only when crossing 1.5×.
const LEVEL_BASE: f32 = 1.5;

/// Whether a vault path names a PDF, matched case-insensitively.
pub(super) fn is_pdf(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.')
        .is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("pdf"))
}

#[derive(Default)]
pub(super) struct Pdfs {
    docs: BTreeMap<String, PdfDoc>,
}

impl Pdfs {
    fn get(&self, path: &str) -> Option<&PdfDoc> {
        self.docs.get(path)
    }

    fn get_mut(&mut self, path: &str) -> Option<&mut PdfDoc> {
        self.docs.get_mut(path)
    }

    fn find_token_mut(&mut self, token: u64) -> Option<&mut PdfDoc> {
        self.docs.values_mut().find(|doc| doc.token == token)
    }

    pub(super) fn close(&mut self, path: &str) {
        self.docs.remove(path);
    }

    pub(super) fn insert(&mut self, path: String, doc: PdfDoc) {
        self.docs.insert(path, doc);
    }

    /// Move an open viewer to another window without dropping its cached pages.
    pub(super) fn take(&mut self, path: &str) -> Option<PdfDoc> {
        let mut doc = self.docs.remove(path)?;
        // Jobs belong to the old shell; the new window starts fresh from the cache.
        doc.jobs.clear();
        doc.shown = false;
        Some(doc)
    }

    /// Release page rasters and drop jobs for PDFs no pane is showing.
    pub(super) fn retain_visible(&mut self, main: Option<&str>, split: Option<&str>) {
        for (path, doc) in &mut self.docs {
            let shown = Some(path.as_str()) == main || Some(path.as_str()) == split;
            if !shown {
                if !doc.cache.entries.is_empty() {
                    doc.cache.clear();
                }
                if !doc.jobs.is_empty() {
                    doc.jobs.clear();
                }
            }
            doc.shown = shown;
        }
    }

    /// Keep an open viewer's state on its tab when the file is renamed or moved.
    pub(super) fn remap(&mut self, from: &str, to: &str) {
        let moved: Vec<String> = self
            .docs
            .keys()
            .filter(|path| entry_contains(from, path))
            .cloned()
            .collect();
        for path in moved {
            let Some(doc) = self.docs.remove(&path) else {
                continue;
            };
            let rest = &path[from.len()..];
            self.docs.insert(format!("{to}{rest}"), doc);
        }
    }
}

#[cfg(test)]
impl Pdfs {
    pub(super) fn doc_count(&self) -> usize {
        self.docs.len()
    }

    pub(super) fn page_count(&self, path: &str) -> Option<usize> {
        let doc = self.get(path)?;
        match &doc.status {
            PdfStatus::Ready(meta) => Some(meta.pages.len()),
            _ => None,
        }
    }

    pub(super) fn zoom(&self, path: &str) -> Option<f32> {
        self.get(path).map(|doc| doc.zoom)
    }

    pub(super) fn visible_range(&self, path: &str) -> Option<Range<usize>> {
        self.get(path).map(|doc| doc.visible.clone())
    }

    pub(super) fn has_image(&self, path: &str, page: usize) -> bool {
        self.get(path)
            .is_some_and(|doc| doc.cache.entries.iter().any(|entry| entry.key.page == page))
    }

    pub(super) fn image_size(&self, path: &str, page: usize) -> Option<(i32, i32)> {
        let doc = self.get(path)?;
        let entry = doc
            .cache
            .entries
            .iter()
            .find(|entry| entry.key.page == page)?;
        let size = entry.image.size(0);
        Some((size.width.0, size.height.0))
    }

    pub(super) fn cache_bytes(&self, path: &str) -> usize {
        self.get(path).map_or(0, |doc| doc.cache.bytes)
    }
}

fn entry_contains(entry: &str, path: &str) -> bool {
    path == entry
        || path
            .strip_prefix(entry)
            .is_some_and(|rest| rest.starts_with('/'))
}

pub(super) struct PdfDoc {
    token: u64,
    status: PdfStatus,
    /// Multiplier of fit-width; 1.0 is fit width.
    zoom: f32,
    layout: Option<PdfLayout>,
    /// A page/fraction to keep under `viewport_y` when the layout changes.
    anchor: Option<PdfAnchor>,
    cache: PageCache,
    /// Raster jobs in flight, by job id and requested page/level.
    jobs: Vec<RunningPage>,
    job_seq: u64,
    /// Whether either content pane currently shows this document.
    shown: bool,
    scroll: ScrollHandle,
    visible: Range<usize>,
    current_page: usize,
}

#[derive(Clone, Copy)]
struct RunningPage {
    id: u64,
    request: PageRequest,
}

impl PdfDoc {
    fn loading(token: u64) -> Self {
        Self {
            token,
            status: PdfStatus::Loading,
            zoom: 1.0,
            layout: None,
            anchor: None,
            cache: PageCache::default(),
            jobs: Vec::new(),
            job_seq: 0,
            shown: false,
            scroll: ScrollHandle::new(),
            visible: 0..0,
            current_page: 0,
        }
    }

    fn reset_load(&mut self, token: u64) {
        self.token = token;
        self.status = PdfStatus::Loading;
        self.layout = None;
        self.anchor = None;
        self.cache.clear();
        self.jobs.clear();
        self.job_seq = 0;
        self.visible = 0..0;
        self.current_page = 0;
    }

    fn zoom_percent(&self) -> i32 {
        (self.zoom * 100.0).round() as i32
    }

    fn scroll_top(&self) -> f32 {
        (-f32::from(self.scroll.offset().y)).max(0.0)
    }

    fn clamp_scroll(scroll: &ScrollHandle, layout: Option<&PdfLayout>, viewport_h: f32) {
        let Some(layout) = layout else {
            return;
        };
        let content_w = layout.viewport_w.max(layout.page_w + 2.0 * layout.pad);
        let max_x = (content_w - layout.viewport_w).max(0.0);
        let max_y = (layout.total_height - viewport_h).max(0.0);
        let offset = scroll.offset();
        let x = f32::from(offset.x).clamp(-max_x, 0.0);
        let y = f32::from(offset.y).clamp(-max_y, 0.0);
        if f32::from(offset.x) != x || f32::from(offset.y) != y {
            scroll.set_offset(point(px(x), px(y)));
        }
    }

    fn set_zoom_around(&mut self, new_zoom: f32, viewport_y: f32) {
        let new_zoom = new_zoom.clamp(ZOOM_MIN, ZOOM_MAX);
        if (new_zoom - self.zoom).abs() < 0.001 {
            return;
        }
        if let Some(layout) = &self.layout {
            let top = self.scroll_top();
            let y = (top + viewport_y.max(0.0)).clamp(0.0, layout.total_height);
            let page = layout.page_at(y);
            if let Some(page_box) = layout.boxes.get(page) {
                let fraction = ((y - page_box.y) / page_box.height.max(1.0)).clamp(0.0, 1.0);
                self.anchor = Some(PdfAnchor {
                    page,
                    fraction,
                    viewport_y: viewport_y.max(0.0),
                });
            }
        }
        self.zoom = new_zoom;
    }
}

enum PdfStatus {
    Loading,
    Error(String),
    Ready(PdfMeta),
}

struct PdfMeta {
    pdf: Arc<Pdf>,
    pages: Vec<PageSize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct PageSize {
    width: f32,
    height: f32,
}

#[derive(Clone, Copy)]
struct PdfAnchor {
    page: usize,
    fraction: f32,
    viewport_y: f32,
}

struct PdfLayout {
    viewport_w: f32,
    zoom: f32,
    page_w: f32,
    pad: f32,
    gap: f32,
    boxes: Vec<PdfBox>,
    total_height: f32,
}

#[derive(Clone, Copy)]
struct PdfBox {
    y: f32,
    height: f32,
}

impl PdfLayout {
    fn visible(&self, scroll_top: f32, viewport_h: f32) -> Range<usize> {
        if self.boxes.is_empty() {
            return 0..0;
        }
        let top = scroll_top.max(0.0);
        let bottom = top + viewport_h.max(1.0);
        let start = self
            .boxes
            .partition_point(|page| page.y + page.height <= top);
        if start >= self.boxes.len() {
            return self.boxes.len()..self.boxes.len();
        }
        let mut end = start;
        while end < self.boxes.len() && self.boxes[end].y < bottom {
            end += 1;
        }
        start..end
    }

    fn page_at(&self, y: f32) -> usize {
        if self.boxes.is_empty() {
            return 0;
        }
        let y = y.max(0.0);
        self.boxes
            .partition_point(|page| page.y + page.height <= y)
            .min(self.boxes.len() - 1)
    }
}

fn compute_page_w(viewport_w: f32, zoom: f32, pad: f32) -> f32 {
    ((viewport_w - 2.0 * pad).max(MIN_PAGE_WIDTH)) * zoom
}

fn compute_layout(pages: &[PageSize], viewport_w: f32, zoom: f32, pad: f32, gap: f32) -> PdfLayout {
    let page_w = compute_page_w(viewport_w, zoom, pad);
    let mut boxes = Vec::with_capacity(pages.len());
    let mut y = pad;
    for (index, page) in pages.iter().enumerate() {
        let height = page_w * (page.height / page.width.max(1.0)).max(0.01);
        boxes.push(PdfBox { y, height });
        y += height;
        if index + 1 < pages.len() {
            y += gap;
        }
    }
    PdfLayout {
        viewport_w,
        zoom,
        page_w,
        pad,
        gap,
        boxes,
        total_height: y + pad,
    }
}

/// Recompute the page boxes when the viewport or zoom changed, keeping the
/// anchored document point under the same viewport offset.
#[allow(clippy::too_many_arguments)]
fn ensure_layout(
    layout: &mut Option<PdfLayout>,
    anchor: &mut Option<PdfAnchor>,
    scroll: &ScrollHandle,
    pages: &[PageSize],
    viewport_w: f32,
    viewport_h: f32,
    rem: f32,
    zoom: f32,
) -> bool {
    let pad = scale::X6 * rem;
    let gap = scale::X4 * rem;
    let fresh = layout.as_ref().is_some_and(|old| {
        (old.viewport_w - viewport_w).abs() < 0.5
            && (old.zoom - zoom).abs() < 0.001
            && (old.pad - pad).abs() < 0.01
            && (old.gap - gap).abs() < 0.01
            && old.page_w == compute_page_w(viewport_w, zoom, pad)
            && old.boxes.len() == pages.len()
    });
    if fresh {
        return false;
    }
    let pending = anchor.take().or_else(|| {
        let old = layout.as_ref()?;
        let top = (-f32::from(scroll.offset().y)).max(0.0);
        let page = old.page_at(top);
        let page_box = old.boxes.get(page)?;
        let fraction = ((top - page_box.y) / page_box.height.max(1.0)).clamp(0.0, 1.0);
        Some(PdfAnchor {
            page,
            fraction,
            viewport_y: 0.0,
        })
    });
    let next = compute_layout(pages, viewport_w, zoom, pad, gap);
    if let Some(anchor) = pending
        && let Some(page_box) = next.boxes.get(anchor.page)
    {
        let y = page_box.y + anchor.fraction * page_box.height;
        let max = (next.total_height - viewport_h.max(1.0)).max(0.0);
        let top = (y - anchor.viewport_y).clamp(0.0, max);
        scroll.set_offset(point(px(0.), px(-top)));
    }
    *layout = Some(next);
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct PageKey {
    page: usize,
    level: i32,
}

struct CachedPage {
    key: PageKey,
    image: Arc<RenderImage>,
    bytes: usize,
}

#[derive(Default)]
struct PageCache {
    entries: VecDeque<CachedPage>,
    bytes: usize,
}

impl PageCache {
    fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
    }

    /// Whether the exact page/level is cached; refreshes its LRU position.
    fn contains(&mut self, key: PageKey) -> bool {
        let Some(position) = self.entries.iter().position(|entry| entry.key == key) else {
            return false;
        };
        if let Some(entry) = self.entries.remove(position) {
            self.entries.push_front(entry);
        }
        true
    }

    /// The exact image, else the closest cached level of that page, without
    /// changing the LRU order (called from render with `&self`).
    fn peek(&self, page: usize, level: i32) -> Option<Arc<RenderImage>> {
        if let Some(exact) = self
            .entries
            .iter()
            .find(|entry| entry.key == PageKey { page, level })
        {
            return Some(exact.image.clone());
        }
        self.entries
            .iter()
            .filter(|entry| entry.key.page == page)
            .min_by_key(|entry| ((entry.key.level - level).abs(), -entry.key.level))
            .map(|entry| entry.image.clone())
    }

    fn put(&mut self, key: PageKey, image: Arc<RenderImage>) {
        if let Some(position) = self.entries.iter().position(|entry| entry.key == key)
            && let Some(old) = self.entries.remove(position)
        {
            self.bytes -= old.bytes;
        }
        let bytes = image.as_bytes(0).map_or(0, |data| data.len());
        self.entries.push_front(CachedPage { key, image, bytes });
        self.bytes += bytes;
        while self.bytes > MAX_CACHE_BYTES || self.entries.len() > MAX_CACHED_PAGES {
            let Some(entry) = self.entries.pop_back() else {
                break;
            };
            self.bytes -= entry.bytes;
        }
    }

    #[cfg(test)]
    fn insert_dummy(&mut self, key: PageKey, bytes: usize) {
        let image = Arc::new(RenderImage::new(Vec::new()));
        self.put_with_bytes(key, image, bytes);
    }

    #[cfg(test)]
    fn put_with_bytes(&mut self, key: PageKey, image: Arc<RenderImage>, bytes: usize) {
        if let Some(position) = self.entries.iter().position(|entry| entry.key == key)
            && let Some(old) = self.entries.remove(position)
        {
            self.bytes -= old.bytes;
        }
        self.entries.push_front(CachedPage { key, image, bytes });
        self.bytes += bytes;
        while self.bytes > MAX_CACHE_BYTES || self.entries.len() > MAX_CACHED_PAGES {
            let Some(entry) = self.entries.pop_back() else {
                break;
            };
            self.bytes -= entry.bytes;
        }
    }
}

fn level_for_scale(scale: f32) -> i32 {
    if !scale.is_finite() || scale <= 0.0 {
        return 0;
    }
    let raw = (scale.ln() / LEVEL_BASE.ln()).ceil();
    (raw as i32).clamp(LEVEL_MIN, LEVEL_MAX)
}

fn level_scale(level: i32) -> f32 {
    LEVEL_BASE.powi(level)
}

/// The scale actually rasterised at a level: the bucket, capped so one page
/// stays under the pixel, dimension and memory ceilings.
fn effective_scale(size: PageSize, level: i32) -> f32 {
    let bucket = level_scale(level);
    let area = (size.width * size.height).max(1.0) as f64;
    let by_area = (MAX_PAGE_PIXELS / area).sqrt() as f32;
    let by_dim = MAX_PAGE_DIM / size.width.max(size.height).max(1.0);
    bucket.min(by_area).min(by_dim).max(0.01)
}

fn desired_level(size: PageSize, display_width: f32, dpr: f32) -> i32 {
    let scale = (display_width * dpr / size.width.max(1.0)).max(0.01);
    level_for_scale(scale)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PageRequest {
    page: usize,
    level: i32,
}

struct RenderedPage {
    key: PageKey,
    image: Arc<RenderImage>,
}

/// Read, parse and measure a PDF in the background.
fn load_pdf_file(root: &Path, path: &str) -> Result<PdfMeta, String> {
    let bytes = app_core::fs::read(root.join(path)).map_err(|error| error.to_string())?;
    let pdf = Pdf::new(bytes).map_err(|error| match error {
        LoadPdfError::Decryption(DecryptionError::PasswordProtected) => {
            "This PDF is password-protected.".to_owned()
        }
        LoadPdfError::Decryption(DecryptionError::UnsupportedAlgorithm) => {
            "This PDF uses an unsupported encryption.".to_owned()
        }
        LoadPdfError::Decryption(DecryptionError::InvalidEncryption) => {
            "Could not open the PDF: invalid encryption.".to_owned()
        }
        LoadPdfError::Invalid => "Could not open the PDF: invalid PDF".to_owned(),
    })?;
    let pages = pdf
        .pages()
        .iter()
        .map(|page| {
            let (width, height) = page.render_dimensions();
            PageSize { width, height }
        })
        .collect();
    Ok(PdfMeta {
        pdf: Arc::new(pdf),
        pages,
    })
}

/// Rasterise one page into a GPUI-ready BGRA image.
fn render_pdf_page(pdf: Arc<Pdf>, request: PageRequest) -> Option<RenderedPage> {
    let cache = RenderCache::new();
    let interpreter = InterpreterSettings::default();
    let settings = RenderSettings::default();
    let page = pdf.pages().get(request.page)?;
    let (width, height) = page.render_dimensions();
    let scale = effective_scale(PageSize { width, height }, request.level);
    let pixmap = hayro::render(
        page,
        &cache,
        &interpreter,
        &settings,
        &PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        },
    );
    let (pixel_w, pixel_h) = (pixmap.width(), pixmap.height());
    if pixel_w == 0 || pixel_h == 0 {
        return None;
    }
    let mut data = pixmap.take_rgba8(ImageAlphaType::AlphaPremultiplied);
    // GPUI paints BGRA; hayro's pixmap starts from opaque white, so alpha is 255
    // everywhere and premultiplied equals straight colour: swap R and B in place.
    for pixel in data.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let buffer = image::RgbaImage::from_raw(u32::from(pixel_w), u32::from(pixel_h), data)?;
    let image = Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]));
    Some(RenderedPage {
        key: PageKey {
            page: request.page,
            level: request.level,
        },
        image,
    })
}

impl Shell {
    pub(super) fn pdf_selected(&self) -> bool {
        self.selected_file().is_some_and(is_pdf)
    }

    fn selected_pdf_path(&self) -> Option<String> {
        self.selected_file()
            .filter(|path| is_pdf(path))
            .map(str::to_owned)
    }

    /// Open the viewer state for a selected PDF file tab, loading it once.
    pub(super) fn open_pdf(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.pdf.get(path).is_none() {
            self.start_pdf_load(path, window, cx);
        }
    }

    fn start_pdf_load(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(root) = self.vault_root().map(Path::to_path_buf) else {
            return;
        };
        self.load_seq = self.load_seq.wrapping_add(1);
        let token = self.load_seq;
        if let Some(doc) = self.pdf.get_mut(path) {
            doc.reset_load(token);
        } else {
            self.pdf
                .docs
                .insert(path.to_owned(), PdfDoc::loading(token));
        }
        let relative = path.to_owned();
        self.spawn_guarded(
            window,
            cx,
            move || load_pdf_file(&root, &relative),
            |_| true,
            move |shell, result, _window, cx| {
                if let Some(doc) = shell.pdf.find_token_mut(token) {
                    match result {
                        Ok(meta) => {
                            doc.status = PdfStatus::Ready(meta);
                            doc.layout = None;
                            doc.anchor = None;
                        }
                        Err(error) => doc.status = PdfStatus::Error(error),
                    }
                }
                cx.notify();
            },
        );
        cx.notify();
    }

    fn retry_pdf(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.start_pdf_load(path, window, cx);
    }

    fn finish_pdf_job(
        &mut self,
        token: u64,
        job_id: u64,
        rendered: Option<RenderedPage>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.pdf.find_token_mut(token) else {
            return;
        };
        let Some(position) = doc.jobs.iter().position(|job| job.id == job_id) else {
            return;
        };
        doc.jobs.remove(position);
        if doc.shown
            && let Some(page) = rendered
        {
            doc.cache.put(page.key, page.image);
        }
        self.settle_pdf(window, cx);
    }

    /// Recompute layout/visible pages and start background raster jobs for the
    /// closest visible pages still missing at the current zoom level. Jobs run
    /// per page so the first page paints without waiting for the others; jobs
    /// for pages that scrolled away or zoomed out of date are dropped.
    pub(super) fn settle_pdf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let main_path = match self.selected.and_then(|index| self.tabs.get(index)) {
            Some(Tab::File(path)) if is_pdf(path) => Some(path.as_str()),
            _ => None,
        };
        let split_path = match self.split.and_then(|split| self.tabs.get(split.tab)) {
            Some(Tab::File(path)) if is_pdf(path) && Some(path.as_str()) != main_path => {
                Some(path.as_str())
            }
            _ => None,
        };
        self.pdf.retain_visible(main_path, split_path);
        let main_owned = main_path.map(str::to_owned);
        let split_owned = split_path.map(str::to_owned);
        if let Some(path) = main_owned {
            self.settle_pdf_path(&path, window, cx);
        }
        if let Some(path) = split_owned {
            self.settle_pdf_path(&path, window, cx);
        }
    }

    fn settle_pdf_path(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        let rem = f32::from(window.rem_size());
        let dpr = window.scale_factor();
        let launches = {
            let Some(doc) = self.pdf.get_mut(path) else {
                return;
            };
            let PdfDoc {
                token,
                status,
                zoom,
                layout,
                anchor,
                cache,
                jobs,
                job_seq,
                shown: _,
                scroll,
                visible: visible_slot,
                current_page,
            } = doc;
            let PdfStatus::Ready(meta) = status else {
                return;
            };
            let pages = &meta.pages;
            if pages.is_empty() {
                return;
            }
            let bounds = scroll.bounds();
            let viewport_w = f32::from(bounds.size.width);
            let viewport_h = f32::from(bounds.size.height);
            if viewport_w <= 0.0 || viewport_h <= 0.0 {
                // The first prepaint sizes the scroll viewport; ask for a frame
                // after this draw, where refresh is no longer ignored.
                window.defer(cx, |window, _| window.refresh());
                return;
            }
            ensure_layout(
                layout, anchor, scroll, pages, viewport_w, viewport_h, rem, *zoom,
            );
            PdfDoc::clamp_scroll(scroll, layout.as_ref(), viewport_h);
            let scroll_top = (-f32::from(scroll.offset().y)).max(0.0);
            let visible = layout
                .as_ref()
                .map_or(0..0, |layout| layout.visible(scroll_top, viewport_h));
            *visible_slot = visible.clone();
            *current_page = layout
                .as_ref()
                .map_or(0, |layout| layout.page_at(scroll_top + viewport_h * 0.5));
            if visible.is_empty() {
                jobs.clear();
                return;
            }
            let Some(page_w) = layout.as_ref().map(|layout| layout.page_w) else {
                jobs.clear();
                return;
            };
            let center = scroll_top + viewport_h * 0.5;
            let mut missing: Vec<(f32, PageRequest)> = Vec::new();
            for page in visible {
                let Some(size) = pages.get(page) else {
                    continue;
                };
                let level = desired_level(*size, page_w, dpr);
                let key = PageKey { page, level };
                if cache.contains(key) {
                    continue;
                }
                let distance = layout
                    .as_ref()
                    .and_then(|layout| layout.boxes.get(page))
                    .map_or(f32::MAX, |page_box| {
                        ((page_box.y + page_box.height * 0.5) - center).abs()
                    });
                missing.push((distance, PageRequest { page, level }));
            }
            if missing.is_empty() {
                jobs.clear();
                return;
            }
            missing.sort_by(|a, b| a.0.total_cmp(&b.0));
            // Forget jobs whose page/level is no longer wanted; their results are
            // ignored when they arrive, so the visible page never waits on them.
            jobs.retain(|job| missing.iter().any(|(_, request)| *request == job.request));
            let mut launches = Vec::new();
            for (_, request) in missing {
                if jobs.len() >= MAX_JOBS_PER_DOC {
                    break;
                }
                if jobs.iter().any(|job| job.request == request) {
                    continue;
                }
                *job_seq = job_seq.wrapping_add(1);
                let id = *job_seq;
                jobs.push(RunningPage { id, request });
                launches.push((*token, id, Arc::clone(&meta.pdf), request));
            }
            launches
        };
        for (token, id, pdf, request) in launches {
            cx.spawn_in(window, async move |this, cx| {
                let rendered = cx
                    .background_spawn(async move { render_pdf_page(pdf, request) })
                    .await;
                let _ = this.update_in(cx, |shell, window, cx| {
                    shell.finish_pdf_job(token, id, rendered, window, cx);
                    cx.notify();
                });
            })
            .detach();
        }
    }

    fn pdf_scroll(
        &mut self,
        event: &ScrollEvent,
        path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let zoom = event.modifiers.control || event.modifiers.platform;
        let Some(doc) = self.pdf.get_mut(path) else {
            return;
        };
        if zoom {
            // The overflow container already applied this wheel step; take it back
            // so a zoom gesture never also pans the document.
            let delta = event.delta.pixel_delta(window.line_height());
            let mut dx = delta.x;
            let mut dy = delta.y;
            if !dx.is_zero() && !dy.is_zero() {
                if dx.abs() > dy.abs() {
                    dy = px(0.);
                } else {
                    dx = px(0.);
                }
            }
            let offset = doc.scroll.offset();
            doc.scroll.set_offset(point(offset.x - dx, offset.y - dy));
            let bounds = doc.scroll.bounds();
            let pointer_y = (f32::from(event.position.y - bounds.origin.y))
                .clamp(0.0, f32::from(bounds.size.height));
            let factor = (f32::from(delta.y) * ZOOM_WHEEL_PER_PIXEL).exp();
            doc.set_zoom_around(doc.zoom * factor, pointer_y);
        }
        cx.notify();
    }

    pub(super) fn pdf_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.selected_pdf_path() else {
            return;
        };
        let Some(doc) = self.pdf.get(&path) else {
            return;
        };
        let bounds = doc.scroll.bounds();
        let viewport_h = f32::from(bounds.size.height);
        match key {
            "-" | "_" => {
                let zoom = doc.zoom;
                if let Some(doc) = self.pdf.get_mut(&path) {
                    doc.set_zoom_around(zoom / ZOOM_STEP, viewport_h * 0.5);
                }
            }
            "=" | "+" => {
                let zoom = doc.zoom;
                if let Some(doc) = self.pdf.get_mut(&path) {
                    doc.set_zoom_around(zoom * ZOOM_STEP, viewport_h * 0.5);
                }
            }
            "0" => {
                if let Some(doc) = self.pdf.get_mut(&path) {
                    doc.set_zoom_around(1.0, viewport_h * 0.5);
                }
            }
            "pagedown" | "pageup" | "home" | "end" | "down" | "up" => {
                let Some(doc) = self.pdf.get_mut(&path) else {
                    return;
                };
                let Some(layout) = &doc.layout else {
                    return;
                };
                let max = (layout.total_height - viewport_h).max(0.0);
                let top = doc.scroll_top();
                let next = match key {
                    "pagedown" => (top + viewport_h * 0.9).min(max),
                    "pageup" => (top - viewport_h * 0.9).max(0.0),
                    "home" => 0.0,
                    "end" => max,
                    "down" => (top + 48.0).min(max),
                    "up" => (top - 48.0).max(0.0),
                    _ => top,
                };
                doc.scroll.set_offset(point(px(0.), px(-next)));
            }
            "left" | "right" => {
                let Some(doc) = self.pdf.get_mut(&path) else {
                    return;
                };
                let Some(layout) = &doc.layout else {
                    return;
                };
                let content_w = layout.viewport_w.max(layout.page_w + 2.0 * layout.pad);
                let max = (content_w - layout.viewport_w).max(0.0);
                let offset = doc.scroll.offset();
                let current = f32::from(offset.x);
                let next = match key {
                    "left" => (current + 48.0).min(0.0),
                    "right" => (current - 48.0).max(-max),
                    _ => current,
                };
                doc.scroll.set_offset(point(px(next), offset.y));
            }
            _ => return,
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    fn pdf_set_zoom_for(
        &mut self,
        path: &str,
        zoom: f32,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(doc) = self.pdf.get_mut(path) else {
            return;
        };
        let viewport_h = f32::from(doc.scroll.bounds().size.height);
        doc.set_zoom_around(zoom, viewport_h * 0.5);
        cx.notify();
    }

    pub(super) fn pdf_content_for(
        &self,
        path: &str,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (muted, border, background, popover) = {
            let theme = cx.theme();
            (
                theme.muted_foreground,
                theme.border,
                theme.background,
                theme.popover,
            )
        };
        let Some(doc) = self.pdf.get(path) else {
            return centered_message("pdf-loading", "Loading PDF…".to_owned(), muted)
                .into_any_element();
        };
        match &doc.status {
            PdfStatus::Loading => {
                centered_message("pdf-loading", "Loading PDF…".to_owned(), muted).into_any_element()
            }
            PdfStatus::Error(error) => {
                let retry_path = path.to_owned();
                view_error("pdf-error", error.clone(), cx, move |this, window, cx| {
                    this.retry_pdf(&retry_path, window, cx);
                })
            }
            PdfStatus::Ready(meta) if meta.pages.is_empty() => centered_hint_message(
                "pdf-empty",
                "No pages".to_owned(),
                "This PDF has no pages to show.".to_owned(),
                cx,
                Vec::new(),
            )
            .into_any_element(),
            PdfStatus::Ready(meta) => {
                let scroll = doc.scroll.clone();
                let listener_scroll = scroll.clone();
                let total_pages = meta.pages.len();
                let zoom_percent = format!("{}%", doc.zoom_percent());
                let current_page = doc.current_page.min(total_pages - 1) + 1;
                let page_label = format!("Page {current_page} of {total_pages}");
                let fit = (doc.zoom - 1.0).abs() < 0.005;

                let toolbar =
                    div()
                        .id("pdf-toolbar")
                        .test_support()
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .h(rems(scale::BAR))
                        .px_2()
                        .bg(background)
                        .border_b_1()
                        .border_color(border)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .h_full()
                                .px_1()
                                .child(
                                    Button::new("pdf-zoom-out")
                                        .ghost()
                                        .small()
                                        .icon(Icon::default().path("icons/minus.svg"))
                                        .tooltip("Zoom out")
                                        .accessibility_label("Zoom out")
                                        .disabled(doc.zoom <= ZOOM_MIN + 0.001)
                                        .on_click(cx.listener({
                                            let path = path.to_owned();
                                            move |this, _: &ClickEvent, window, cx| {
                                                if let Some(doc) = this.pdf.get_mut(&path) {
                                                    let zoom = doc.zoom / ZOOM_STEP;
                                                    let viewport_h =
                                                        f32::from(doc.scroll.bounds().size.height);
                                                    doc.set_zoom_around(zoom, viewport_h * 0.5);
                                                }
                                                window.focus(&this.focus, cx);
                                                cx.notify();
                                            }
                                        })),
                                )
                                .child(
                                    div()
                                        .id("pdf-zoom")
                                        .test_support()
                                        .aria_label(zoom_percent.clone())
                                        .w(rems(scale::X10))
                                        .flex()
                                        .justify_center()
                                        .text_xs()
                                        .text_color(muted)
                                        .child(zoom_percent),
                                )
                                .child(
                                    Button::new("pdf-zoom-in")
                                        .ghost()
                                        .small()
                                        .icon(Icon::default().path("icons/plus.svg"))
                                        .tooltip("Zoom in")
                                        .accessibility_label("Zoom in")
                                        .disabled(doc.zoom >= ZOOM_MAX - 0.001)
                                        .on_click(cx.listener({
                                            let path = path.to_owned();
                                            move |this, _: &ClickEvent, window, cx| {
                                                if let Some(doc) = this.pdf.get_mut(&path) {
                                                    let zoom = doc.zoom * ZOOM_STEP;
                                                    let viewport_h =
                                                        f32::from(doc.scroll.bounds().size.height);
                                                    doc.set_zoom_around(zoom, viewport_h * 0.5);
                                                }
                                                window.focus(&this.focus, cx);
                                                cx.notify();
                                            }
                                        })),
                                ),
                        )
                        .child(divider(cx))
                        .child(div().flex().items_center().h_full().flex_shrink_0().child(
                            text_button("pdf-zoom-fit", "Fit width", fit, cx, {
                                let path = path.to_owned();
                                move |this, window, cx| {
                                    this.pdf_set_zoom_for(&path, 1.0, window, cx)
                                }
                            }),
                        ))
                        .child(
                            div()
                                .id("pdf-page-indicator")
                                .test_support()
                                .aria_label(page_label.clone())
                                .ml_auto()
                                .h_full()
                                .flex()
                                .items_center()
                                .px_3()
                                .text_xs()
                                .text_color(muted)
                                .child(page_label),
                        );

                let mut scroll_area = div()
                    .id("pdf-scroll")
                    .test_support()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .w_full()
                    .overflow_scroll()
                    .track_scroll(&scroll)
                    .on_scroll(cx.listener({
                        let path = path.to_owned();
                        move |this, event: &ScrollEvent, window, cx| {
                            this.pdf_scroll(event, &path, window, cx);
                        }
                    }));
                scroll_area = motion::smooth_wheel_when(
                    scroll_area,
                    &listener_scroll,
                    self.layout.smooth_scroll,
                    |event| !(event.modifiers.control || event.modifiers.platform),
                );

                let content = match &doc.layout {
                    Some(layout) if !doc.visible.is_empty() => {
                        let start = doc.visible.start;
                        let end = doc.visible.end;
                        let pages_n = layout.boxes.len();
                        let top = layout.boxes.get(start).map_or(0.0, |page| page.y);
                        let last = end - 1;
                        let last_box = layout.boxes.get(last).copied().unwrap_or(PdfBox {
                            y: 0.0,
                            height: 0.0,
                        });
                        let last_extent =
                            last_box.height + if last + 1 < pages_n { layout.gap } else { 0.0 };
                        let bottom = (layout.total_height - (last_box.y + last_extent)).max(0.0);
                        let dpr = window.scale_factor();
                        let page_w = layout.page_w;
                        let gap = layout.gap;
                        let content_w = layout.viewport_w.max(layout.page_w + 2.0 * layout.pad);
                        let rows: Vec<AnyElement> = (start..end)
                            .filter_map(|page| {
                                let page_box = layout.boxes.get(page)?;
                                let size = meta.pages.get(page)?;
                                let level = desired_level(*size, page_w, dpr);
                                let image = doc.cache.peek(page, level);
                                let row_h =
                                    page_box.height + if page + 1 < pages_n { gap } else { 0.0 };
                                let sheet = div()
                                    .id(("pdf-page", page))
                                    .test_support()
                                    .aria_label(format!("Page {}", page + 1))
                                    .w(px(page_w))
                                    .h(px(page_box.height))
                                    .flex_none()
                                    .border_1()
                                    .border_color(border)
                                    .bg(popover);
                                let sheet = match image {
                                    Some(image) => sheet.child(
                                        img(image)
                                            .id(("pdf-image", page))
                                            .size_full()
                                            .object_fit(ObjectFit::Contain)
                                            .test_support(),
                                    ),
                                    None => sheet,
                                };
                                Some(
                                    div()
                                        .flex_none()
                                        .w(px(page_w))
                                        .h(px(row_h))
                                        .child(sheet)
                                        .into_any_element(),
                                )
                            })
                            .collect();
                        let mut column = div()
                            .id("pdf-pages")
                            .w(px(content_w))
                            .flex()
                            .flex_col()
                            .items_center();
                        if top > 0.0 {
                            column = column.child(div().flex_none().w_full().h(px(top)));
                        }
                        column = column.children(rows);
                        if bottom > 0.0 {
                            column = column.child(div().flex_none().w_full().h(px(bottom)));
                        }
                        column.into_any_element()
                    }
                    Some(layout) => div()
                        .w(px(layout.viewport_w.max(layout.page_w + 2.0 * layout.pad)))
                        .h(px(layout.total_height))
                        .into_any_element(),
                    None => div().id("pdf-measure").w_full().h_full().into_any_element(),
                };

                div()
                    .id("pdf-viewer")
                    .test_support()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .w_full()
                    .bg(background)
                    .child(toolbar)
                    .child(scroll_area.child(content))
                    .into_any_element()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(width: f32, height: f32) -> PageSize {
        PageSize { width, height }
    }

    #[test]
    fn pdf_extension_matches_case_insensitively() {
        assert!(is_pdf("report.pdf"));
        assert!(is_pdf("folder/READ.PDF"));
        assert!(!is_pdf("folder/pdf"));
        assert!(!is_pdf("report.pdf.txt"));
        assert!(!is_pdf("report.bin"));
    }

    #[test]
    fn render_levels_round_up_to_1_5_buckets_and_cap_huge_pages() {
        assert_eq!(level_for_scale(1.0), 0);
        assert_eq!(level_for_scale(1.5), 1);
        assert_eq!(level_for_scale(1.51), 2);
        assert_eq!(level_for_scale(0.01), LEVEL_MIN);
        assert_eq!(level_for_scale(100.0), LEVEL_MAX);
        let a4 = page(595.0, 842.0);
        let normal = effective_scale(a4, 2);
        assert!(normal <= level_scale(2));
        let huge = page(50_000.0, 50_000.0);
        let capped = effective_scale(huge, 8);
        assert!(capped * 50_000.0 <= MAX_PAGE_DIM + 1.0);
        assert!(
            f64::from(capped) * 50_000.0 * f64::from(capped) * 50_000.0 <= MAX_PAGE_PIXELS + 1.0
        );
        let tall = page(10.0, 100_000.0);
        assert!(effective_scale(tall, 8) * 100_000.0 <= MAX_PAGE_DIM + 1.0);
    }

    #[test]
    fn page_cache_is_lru_and_bounded_by_bytes_and_count() {
        let mut cache = PageCache::default();
        let key = |page, level| PageKey { page, level };
        for level in 0..MAX_CACHED_PAGES as i32 + 4 {
            cache.put_with_bytes(key(0, level), Arc::new(RenderImage::new(Vec::new())), 1);
        }
        assert!(cache.entries.len() <= MAX_CACHED_PAGES);
        assert!(cache.contains(key(0, MAX_CACHED_PAGES as i32 + 3)));
        assert!(!cache.contains(key(0, 0)));
        // Touching an old page keeps it across the next insert.
        cache.insert_dummy(key(1, 0), 1);
        assert!(cache.contains(key(1, 0)));
        cache.put_with_bytes(key(2, 0), Arc::new(RenderImage::new(Vec::new())), 1);
        assert!(cache.contains(key(1, 0)));
        // A single oversized entry evicts everything, including older pages.
        let mut bytes = PageCache::default();
        bytes.insert_dummy(key(0, 0), MAX_CACHE_BYTES / 2 + 1);
        bytes.insert_dummy(key(1, 0), MAX_CACHE_BYTES / 2 + 1);
        assert_eq!(bytes.entries.len(), 1);
        assert!(bytes.bytes <= MAX_CACHE_BYTES);
    }

    #[test]
    fn cache_prefers_exact_level_then_nearest_for_the_page() {
        let mut cache = PageCache::default();
        cache.insert_dummy(PageKey { page: 0, level: 1 }, 1);
        cache.insert_dummy(PageKey { page: 0, level: 3 }, 1);
        cache.insert_dummy(PageKey { page: 1, level: 0 }, 1);
        assert!(cache.peek(0, 1).is_some());
        let nearest = cache.peek(0, 2).expect("nearest level");
        let higher = cache.peek(0, 3).expect("higher level");
        assert_eq!(nearest.id, higher.id);
        assert!(cache.peek(2, 0).is_none());
    }

    #[test]
    fn layout_places_pages_centered_and_finds_visible_range() {
        let pages = [page(600.0, 800.0), page(600.0, 400.0), page(300.0, 600.0)];
        let layout = compute_layout(&pages, 800.0, 1.0, 24.0, 16.0);
        assert_eq!(layout.page_w, 752.0);
        assert!((layout.boxes[0].y - 24.0).abs() < 0.01);
        let h0 = 752.0 * 800.0 / 600.0;
        let h1 = 752.0 * 400.0 / 600.0;
        assert!((layout.boxes[0].height - h0).abs() < 0.01);
        assert!((layout.boxes[1].y - (24.0 + h0 + 16.0)).abs() < 0.01);
        assert!((layout.boxes[1].height - h1).abs() < 0.01);
        let h2 = 752.0 * 600.0 / 300.0;
        assert!((layout.total_height - (24.0 + h0 + 16.0 + h1 + 16.0 + h2 + 24.0)).abs() < 0.01);
        assert_eq!(layout.visible(0.0, 500.0), 0..1);
        assert_eq!(layout.visible(24.0 + h0 + 16.0, 500.0), 1..2);
        assert_eq!(layout.page_at(0.0), 0);
        assert_eq!(layout.page_at(layout.total_height), 2);
    }

    #[test]
    fn hidden_documents_release_page_cache_and_pending_jobs() {
        let mut pdfs = Pdfs::default();
        let mut doc = PdfDoc::loading(1);
        doc.shown = true;
        doc.cache.insert_dummy(PageKey { page: 0, level: 0 }, 8);
        doc.jobs.push(RunningPage {
            id: 1,
            request: PageRequest { page: 0, level: 0 },
        });
        pdfs.insert("a.pdf".to_owned(), doc);
        pdfs.retain_visible(Some("a.pdf"), None);
        assert_eq!(pdfs.cache_bytes("a.pdf"), 8);
        assert_eq!(pdfs.get("a.pdf").map(|doc| doc.jobs.len()), Some(1));
        pdfs.retain_visible(Some("b.pdf"), None);
        assert_eq!(pdfs.cache_bytes("a.pdf"), 0);
        assert_eq!(pdfs.get("a.pdf").map(|doc| doc.jobs.len()), Some(0));
        assert!(!pdfs.get("a.pdf").is_some_and(|doc| doc.shown));
        pdfs.take("a.pdf").expect("take open document");
        assert!(pdfs.get("a.pdf").is_none());
        pdfs.retain_visible(None, None);
    }

    #[test]
    fn remap_moves_open_viewer_state_and_removes_trashed_ones() {
        let mut pdfs = Pdfs::default();
        pdfs.docs
            .insert("folder/a.pdf".to_owned(), PdfDoc::loading(7));
        pdfs.docs.insert("other.pdf".to_owned(), PdfDoc::loading(8));
        pdfs.remap("folder", "renamed");
        assert!(pdfs.get("folder/a.pdf").is_none());
        assert_eq!(pdfs.get("renamed/a.pdf").map(|doc| doc.token), Some(7));
        assert_eq!(pdfs.get("other.pdf").map(|doc| doc.token), Some(8));
        pdfs.remap("renamed/a.pdf", "b.pdf");
        assert_eq!(pdfs.get("b.pdf").map(|doc| doc.token), Some(7));
        pdfs.close("b.pdf");
        assert_eq!(pdfs.doc_count(), 1);
    }

    /// Ignored measurement over a real PDF:
    /// `KSIC_BENCH_PDF=/path.pdf cargo test --release -p app-ui --lib pdf_pipeline_timing -- --ignored --nocapture`
    #[test]
    #[ignore = "measurement"]
    fn pdf_pipeline_timing() {
        let Some(path) = std::env::var_os("KSIC_BENCH_PDF") else {
            println!("set KSIC_BENCH_PDF to a PDF file");
            return;
        };
        let bytes = app_core::fs::read(&path).expect("bench PDF");
        let file_bytes = bytes.len();
        let mut parse_times = Vec::new();
        for _ in 0..5 {
            let t = std::time::Instant::now();
            let pdf = Pdf::new(bytes.clone()).expect("valid PDF");
            let _ = pdf.pages().iter().count();
            parse_times.push(t.elapsed());
        }
        parse_times.sort();
        let pdf = Arc::new(Pdf::new(bytes.clone()).expect("valid PDF"));
        let sizes: Vec<PageSize> = pdf
            .pages()
            .iter()
            .map(|page| {
                let (width, height) = page.render_dimensions();
                PageSize { width, height }
            })
            .collect();
        println!(
            "file {file_bytes} bytes, {} pages, parse median {:.1} ms",
            sizes.len(),
            parse_times[parse_times.len() / 2].as_secs_f64() * 1e3
        );
        let n = sizes.len().min(6);
        let requests: Vec<PageRequest> = (0..n)
            .map(|page| PageRequest {
                page,
                level: desired_level(sizes[page], 752.0, 1.5),
            })
            .collect();

        let first = requests[0];
        let mut first_times = Vec::new();
        let mut first_images = Vec::new();
        for _ in 0..5 {
            let t = std::time::Instant::now();
            let rendered = render_pdf_page(Arc::clone(&pdf), first).expect("first page");
            first_times.push(t.elapsed());
            let size = rendered.image.size(0);
            first_images = vec![(size.width.0, size.height.0)];
        }
        first_times.sort();

        let mut all_times = Vec::new();
        for _ in 0..5 {
            let t = std::time::Instant::now();
            for request in &requests {
                let _ = render_pdf_page(Arc::clone(&pdf), *request);
            }
            all_times.push(t.elapsed());
        }
        all_times.sort();

        println!(
            "page 0 alone median {:.1} ms ({first_images:?})",
            first_times[2].as_secs_f64() * 1e3
        );
        println!(
            "same {n} pages one job each median {:.1} ms",
            all_times[2].as_secs_f64() * 1e3
        );

        let mut cache_times = Vec::new();
        for _ in 0..100 {
            let t = std::time::Instant::now();
            let cache = RenderCache::new();
            std::hint::black_box(&cache);
            cache_times.push(t.elapsed());
        }
        cache_times.sort();
        println!(
            "RenderCache::new median {:.3} ms",
            cache_times[50].as_secs_f64() * 1e3
        );

        let page = pdf.pages().first().expect("first page");
        let (width, height) = page.render_dimensions();
        let size = PageSize { width, height };
        let level = desired_level(size, 752.0, 1.5);
        let scale = effective_scale(size, level);
        let cache = RenderCache::new();
        let interpreter = InterpreterSettings::default();
        let settings = RenderSettings::default();
        let t = std::time::Instant::now();
        let pixmap = hayro::render(
            page,
            &cache,
            &interpreter,
            &settings,
            &PixmapSettings {
                x_scale: scale,
                y_scale: scale,
                bg_color: WHITE,
            },
        );
        let render_time = t.elapsed();
        let t = std::time::Instant::now();
        let mut data = pixmap.take_rgba8(ImageAlphaType::AlphaPremultiplied);
        let take_time = t.elapsed();
        let t = std::time::Instant::now();
        for pixel in data.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        let swizzle_time = t.elapsed();
        let translucent = data
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[3] != 255)
            .count();
        println!(
            "page 0 level {level} scale {scale:.3}: hayro.render {:.1} ms, take_rgba8 {:.2} ms, swizzle {:.1} ms, {} bytes, {translucent} non-opaque pixels",
            render_time.as_secs_f64() * 1e3,
            take_time.as_secs_f64() * 1e3,
            swizzle_time.as_secs_f64() * 1e3,
            data.len()
        );
    }

    #[test]
    fn zoom_anchor_keeps_the_same_document_point_in_view() {
        let pages = [page(600.0, 800.0), page(600.0, 800.0)];
        let rem = 16.0;
        let mut layout = None;
        let mut anchor = None;
        let scroll = ScrollHandle::new();
        ensure_layout(
            &mut layout,
            &mut anchor,
            &scroll,
            &pages,
            800.0,
            600.0,
            rem,
            1.0,
        );
        let old = layout.as_ref().expect("first layout");
        let h = old.boxes[0].height;
        let y = old.boxes[0].y + 0.5 * h;
        scroll.set_offset(point(px(0.), px(-(y - 300.0))));
        let mut doc = PdfDoc::loading(1);
        doc.layout = layout;
        doc.scroll = scroll;
        doc.set_zoom_around(2.0, 300.0);
        let mut anchor = doc.anchor;
        let mut layout = doc.layout;
        ensure_layout(
            &mut layout,
            &mut anchor,
            &doc.scroll,
            &pages,
            800.0,
            600.0,
            rem,
            doc.zoom,
        );
        let new = layout.as_ref().expect("zoomed layout");
        let expected_page = new.boxes[0];
        let top = -f32::from(doc.scroll.offset().y);
        let pointer = top + 300.0;
        assert!((pointer - (expected_page.y + 0.5 * expected_page.height)).abs() < 0.5);
    }
}
