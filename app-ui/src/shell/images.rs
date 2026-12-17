//! Inline note images: a path-confined, cached decoder for the editor's image
//! provider, and the clipboard paste that writes `attachments/<name>`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::SystemTime;

use gpui_kit::{ClipboardEntry, Global, Image, ImageFormat, RenderImage};

use super::*;

/// Files above this are left as raw `![](src)` rather than decoded on the UI thread.
const MAX_IMAGE_BYTES: u64 = 8 * 1024 * 1024;
/// Where pasted images go, relative to the vault root.
const ATTACHMENTS: &str = "attachments";

/// The open vault's root and every decoded (or refused) image so far, shared by all
/// tabs' editors through a global because the provider closure outlives any `&Shell`.
#[derive(Default)]
pub(super) struct ImageStore {
    root: RefCell<Option<PathBuf>>,
    // shortcut: keyed by path text and never evicted, and a raster image edited on disk
    // shows its old pixels until restart; upgrade when such images are edited in place.
    // A drawing (`.svg`) is the exception: it is edited while a note shows it, so its
    // file's modified time is checked on every load.
    cache: RefCell<HashMap<String, Option<Arc<RenderImage>>>>,
    /// The file and modified time each cached drawing was rendered from.
    stamps: RefCell<HashMap<String, (PathBuf, SystemTime)>>,
}

#[derive(Clone, Default)]
struct Images(Rc<ImageStore>);

impl Global for Images {}

/// Point the shared store at a vault; drops images cached from the previous one.
pub(super) fn set_image_root(root: &Path, cx: &mut App) {
    let store = cx.default_global::<Images>().0.clone();
    if store.root.borrow().as_deref() == Some(root) {
        return;
    }
    *store.root.borrow_mut() = Some(root.to_path_buf());
    store.cache.borrow_mut().clear();
}

/// Give `editor` an image provider for the note at `note_path`.
pub(super) fn install_image_provider(editor: &mut EditorState, note_path: &str, cx: &mut App) {
    let store = cx.default_global::<Images>().0.clone();
    let renderer = cx.svg_renderer();
    let note_dir = note_path
        .rsplit_once('/')
        .map_or("", |(dir, _)| dir)
        .to_owned();
    editor.set_block_image_provider(move |src| store.load(&note_dir, src, &renderer));
}

impl ImageStore {
    fn load(
        &self,
        note_dir: &str,
        src: &str,
        renderer: &gpui_kit::SvgRenderer,
    ) -> Option<Arc<RenderImage>> {
        let key = format!("{note_dir}\0{src}");
        if let Some(hit) = self.cache.borrow().get(&key) {
            let stale = self
                .stamps
                .borrow()
                .get(&key)
                .is_some_and(|(path, stamp)| modified(path).is_some_and(|now| now != *stamp));
            if !stale {
                return hit.clone();
            }
        }
        let image = self.decode(note_dir, src, renderer);
        self.cache.borrow_mut().insert(key.clone(), image.clone());
        match self.resolved_drawing(note_dir, src) {
            Some(path) => {
                if let Some(stamp) = modified(&path) {
                    self.stamps.borrow_mut().insert(key, (path, stamp));
                }
            }
            None => {
                self.stamps.borrow_mut().remove(&key);
            }
        }
        image
    }

    /// The file `src` names when it is an `.svg`.
    fn resolved_drawing(&self, note_dir: &str, src: &str) -> Option<PathBuf> {
        let root = app_core::fs::canonicalize(self.root.borrow().clone()?).ok()?;
        let path = resolve_image(&root, note_dir, src)?;
        is_svg(&path).then_some(path)
    }

    fn decode(
        &self,
        note_dir: &str,
        src: &str,
        renderer: &gpui_kit::SvgRenderer,
    ) -> Option<Arc<RenderImage>> {
        let root = app_core::fs::canonicalize(self.root.borrow().clone()?).ok()?;
        let path = resolve_image(&root, note_dir, src)?;
        if app_core::fs::metadata(&path).ok()?.len() > MAX_IMAGE_BYTES {
            return None;
        }
        // A drawing, or any SVG, goes through the vector renderer; it draws at 2x, so it
        // stays sharp on HiDPI.
        if is_svg(&path) {
            let bytes = app_core::fs::read(path).ok()?;
            return renderer.render_single_frame(&bytes, 1.0).ok();
        }
        let format = format_of(&path)?;
        let bytes = app_core::fs::read(path).ok()?;
        Image::from_bytes(format, bytes)
            .to_image_data(renderer.clone())
            .ok()
    }
}

/// A local file under `root`, tried next to the note first, then from the vault root.
/// Remote, absolute and `..` references, and symlinks leading out of the vault, are refused.
fn resolve_image(root: &Path, note_dir: &str, src: &str) -> Option<PathBuf> {
    let src = src.trim();
    let escapes = src.is_empty()
        || src.contains("://")
        || Path::new(src).is_absolute()
        || src.split(['/', '\\']).any(|part| part == "..");
    if escapes {
        return None;
    }
    [note_dir, ""].iter().find_map(|dir| {
        let found = app_core::fs::canonicalize(root.join(dir).join(src)).ok()?;
        (found.starts_with(root) && app_core::fs::is_file(&found)).then_some(found)
    })
}

fn is_svg(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"))
}

fn modified(path: &Path) -> Option<SystemTime> {
    app_core::fs::metadata(path).ok()?.modified().ok()
}

fn format_of(path: &Path) -> Option<ImageFormat> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "png" => Some(ImageFormat::Png),
        "jpg" | "jpeg" => Some(ImageFormat::Jpeg),
        "gif" => Some(ImageFormat::Gif),
        "webp" => Some(ImageFormat::Webp),
        "bmp" => Some(ImageFormat::Bmp),
        _ => None,
    }
}

/// File extension a pasted image is saved under; None for formats not shown inline.
fn extension_of(format: ImageFormat) -> Option<&'static str> {
    match format {
        ImageFormat::Png => Some("png"),
        ImageFormat::Jpeg => Some("jpg"),
        ImageFormat::Gif => Some("gif"),
        ImageFormat::Webp => Some("webp"),
        _ => None,
    }
}

/// Write `bytes` as a new `attachments/<stem>[-n].<ext>`; never overwrites. Returns the
/// vault-relative path.
fn write_attachment(vault: &Vault, stem: &str, ext: &str, bytes: &[u8]) -> Result<String, String> {
    match vault.create_folder(ATTACHMENTS) {
        Ok(()) | Err(VaultError::AlreadyExists(_)) => {}
        Err(error) => return Err(error.to_string()),
    }
    for attempt in 1..=999 {
        let name = if attempt == 1 {
            format!("{ATTACHMENTS}/{stem}.{ext}")
        } else {
            format!("{ATTACHMENTS}/{stem}-{attempt}.{ext}")
        };
        match vault.create_note_bytes(&name, bytes) {
            Ok(_) => return Ok(name),
            Err(VaultError::AlreadyExists(_)) => continue,
            Err(error) => return Err(error.to_string()),
        }
    }
    Err("Too many pasted images with the same name.".to_owned())
}

impl Shell {
    /// Ctrl-V reached the shell: the editor declines a clipboard with no text, so an
    /// image on it is saved under `attachments/` and embedded at the caret.
    pub(super) fn paste_image(
        &mut self,
        _: &zorite_editor::Paste,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(image) = cx.read_from_clipboard().and_then(|item| {
            item.entries().iter().find_map(|entry| match entry {
                ClipboardEntry::Image(image) => Some(image.clone()),
                _ => None,
            })
        }) else {
            return;
        };
        let Some(vault) = self.vault.as_ref().map(|view| view.vault.clone()) else {
            return;
        };
        let Some(note) = self.active_tab() else {
            return;
        };
        let NoteBody::Loaded { editor, .. } = &note.body else {
            return;
        };
        let (path, editor) = (note.path.clone(), editor.clone());
        let Some(ext) = extension_of(image.format) else {
            self.show_notice(
                Notice::danger("That image format cannot be pasted.".to_owned()),
                cx,
            );
            return;
        };
        let stem = format!(
            "pasted-{}",
            jiff::ZonedDateTime::now().strftime("%Y%m%d-%H%M%S")
        );
        self.spawn_guarded(
            window,
            cx,
            move || write_attachment(&vault, &stem, ext, &image.bytes),
            |_| true,
            move |shell, result, _, cx| match result {
                Err(error) => shell.show_notice(
                    Notice::danger(format!("Could not save the pasted image: {error}")),
                    cx,
                ),
                Ok(attachment) => {
                    // The tab may have closed while the file was written; the file stays.
                    if shell.notes().any(|tab| tab.path == path) {
                        let embed = format!("![]({attachment})\n");
                        editor.update(cx, |editor, cx| {
                            let at = editor.cursor();
                            let lead = if at == 0 || editor.text()[..at].ends_with('\n') {
                                ""
                            } else {
                                "\n"
                            };
                            editor.replace_range(at..at, &format!("{lead}{embed}"), cx);
                        });
                        shell.note_changed(&editor, cx);
                        cx.notify();
                    }
                }
            },
        );
    }
}

/// A 1x1 PNG, for tests.
#[cfg(test)]
pub(super) const TINY_PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4,
    0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0x64, 0x60, 0xf8, 0x5f,
    0x0f, 0x00, 0x02, 0x87, 0x01, 0x80, 0xeb, 0x47, 0xba, 0x92, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::TestAppContext;

    #[test]
    fn only_local_files_inside_the_vault_resolve() {
        let temp = tempfile::tempdir().expect("vault");
        let root = temp.path().canonicalize().expect("root");
        app_core::fs::create_dir_all(root.join("attachments")).expect("dir");
        app_core::fs::write(root.join("attachments/a.png"), TINY_PNG).expect("png");
        app_core::fs::create_dir_all(root.join("Course/attachments")).expect("dir");
        app_core::fs::write(root.join("Course/attachments/b.png"), TINY_PNG).expect("png");
        let outside = tempfile::tempdir().expect("outside");
        app_core::fs::write(outside.path().join("c.png"), TINY_PNG).expect("png");
        // shortcut: the symlink escape is only exercised on unix; on Windows `link/c.png`
        // is just a missing file, upgrade when CI has a runner that can create symlinks.
        #[cfg(unix)]
        std::os::unix::fs::symlink(outside.path(), root.join("link")).expect("symlink");

        // Vault-relative, and next to the note first.
        assert!(resolve_image(&root, "Course", "attachments/a.png").is_some());
        assert_eq!(
            resolve_image(&root, "Course", "attachments/b.png"),
            Some(root.join("Course/attachments/b.png"))
        );
        for bad in [
            "../x.png",
            "attachments/../../x.png",
            "https://example.com/a.png",
            "/etc/passwd",
            "link/c.png",
            "missing.png",
            "",
        ] {
            assert_eq!(resolve_image(&root, "", bad), None, "{bad}");
        }
    }

    #[test]
    fn a_pasted_name_never_overwrites() {
        let temp = tempfile::tempdir().expect("vault");
        let vault = Vault::open(temp.path()).expect("open");
        let first = write_attachment(&vault, "shot", "png", b"one").expect("first");
        let second = write_attachment(&vault, "shot", "png", b"two").expect("second");
        assert_eq!(first, "attachments/shot.png");
        assert_eq!(second, "attachments/shot-2.png");
        assert_eq!(
            app_core::fs::read(temp.path().join(&first)).expect("read"),
            b"one"
        );
    }

    #[gpui_kit::test]
    fn a_png_under_the_vault_decodes_and_is_cached(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir().expect("vault");
        app_core::fs::create_dir_all(temp.path().join("attachments")).expect("dir");
        app_core::fs::write(temp.path().join("attachments/a.png"), TINY_PNG).expect("png");
        let store = ImageStore::default();
        *store.root.borrow_mut() = Some(temp.path().to_path_buf());
        let renderer = cx.update(|cx| cx.svg_renderer());
        let image = store
            .load("", "attachments/a.png", &renderer)
            .expect("decoded");
        assert_eq!(image.size(0).width.0, 1);
        assert!(store.load("", "attachments/none.png", &renderer).is_none());
        assert_eq!(store.cache.borrow().len(), 2, "misses are cached too");
    }

    fn drawing_with(width: f32) -> String {
        let mut scene = app_draw::Scene::new();
        scene.add(app_draw::Element {
            kind: app_draw::Kind::Rect,
            w: width,
            h: 40.0,
            ..app_draw::Element::default()
        });
        app_draw::to_svg(&scene)
    }

    #[gpui_kit::test]
    fn a_drawing_shows_in_a_note_and_follows_its_edits(cx: &mut TestAppContext) {
        let temp = tempfile::tempdir().expect("vault");
        let file = temp.path().join("flow.svg");
        app_core::fs::write(&file, drawing_with(100.0)).expect("drawing");
        let store = ImageStore::default();
        *store.root.borrow_mut() = Some(temp.path().to_path_buf());
        let renderer = cx.update(|cx| cx.svg_renderer());

        let first = store.load("", "flow.svg", &renderer).expect("rendered");
        assert!(
            first.size(0).width.0 > 100,
            "the page is wider than the box"
        );
        // Unchanged, the same picture comes back from the cache.
        let again = store.load("", "flow.svg", &renderer).expect("cached");
        assert!(Arc::ptr_eq(&first, &again));

        // Editing the drawing changes the file's time, and the note shows the new one.
        app_core::fs::write(&file, drawing_with(400.0)).expect("edit");
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
        app_core::fs::File::options()
            .write(true)
            .open(&file)
            .and_then(|f| f.set_modified(later))
            .expect("touch");
        let second = store.load("", "flow.svg", &renderer).expect("re-rendered");
        assert!(second.size(0).width.0 > first.size(0).width.0 * 2);
    }
}
