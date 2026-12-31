/// CXX-Qt bridge — exposes the file engine to QML as the `FileOps` singleton
/// (import dev.vamoraos.Files 1.0).
///
/// Every call returns a JSON string: `{"ok":true,...}` or
/// `{"ok":false,"error":"..."}`. QML parses it with JSON.parse().

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[namespace = "dev_vamoraos_files"]
        type FileOps = super::FileOpsRust;

        // ── async results (emitted from worker threads) ──
        #[qsignal]
        #[cxx_name = "thumbnailReady"]
        fn thumbnail_ready(self: Pin<&mut FileOps>, path: &QString, size: i32, page: i32, thumb: &QString);

        #[qsignal]
        #[cxx_name = "deviceActionDone"]
        fn device_action_done(
            self: Pin<&mut FileOps>,
            action: &QString,
            device: &QString,
            ok: bool,
            message: &QString,
            mountpoint: &QString,
        );

        /// "" = not generated yet, "none" = no thumbnail possible, else a file path.
        #[cxx_name = "cachedThumbnail"]
        #[qinvokable]
        fn cached_thumbnail(self: &FileOps, path: &QString, size: i32, page: i32) -> QString;

        /// Generates in the background; answers with thumbnailReady().
        #[cxx_name = "requestThumbnail"]
        #[qinvokable]
        fn request_thumbnail(self: &FileOps, path: &QString, size: i32, page: i32);

        #[cxx_name = "mediaInfo"]
        #[qinvokable]
        fn media_info(self: &FileOps, path: &QString) -> QString;

        #[cxx_name = "pdfPages"]
        #[qinvokable]
        fn pdf_pages(self: &FileOps, path: &QString) -> QString;

        #[cxx_name = "archiveList"]
        #[qinvokable]
        fn archive_list(self: &FileOps, path: &QString) -> QString;

        #[cxx_name = "devices"]
        #[qinvokable]
        fn devices(self: &FileOps) -> QString;

        #[cxx_name = "devicesKey"]
        #[qinvokable]
        fn devices_key(self: &FileOps) -> QString;

        #[cxx_name = "mountDevice"]
        #[qinvokable]
        fn mount_device(self: &FileOps, device: &QString);

        #[cxx_name = "unmountDevice"]
        #[qinvokable]
        fn unmount_device(self: &FileOps, device: &QString, mountpoint: &QString);

        #[cxx_name = "ejectDevice"]
        #[qinvokable]
        fn eject_device(self: &FileOps, device: &QString, parent: &QString, mountpoint: &QString, removable: bool);

        #[cxx_name = "homeDir"]
        #[qinvokable]
        fn home_dir(self: &FileOps) -> QString;

        /// Folder passed on the command line (or its parent for a file); "" if none.
        #[cxx_name = "startPath"]
        #[qinvokable]
        fn start_path(self: &FileOps) -> QString;

        #[cxx_name = "parentDir"]
        #[qinvokable]
        fn parent_dir(self: &FileOps, path: &QString) -> QString;

        /// Expands ~ and resolves the path; "" if it isn't an existing folder.
        #[cxx_name = "normalizeDir"]
        #[qinvokable]
        fn normalize_dir(self: &FileOps, path: &QString) -> QString;

        #[cxx_name = "listDir"]
        #[qinvokable]
        fn list_dir(self: &FileOps, path: &QString, show_hidden: bool, sort_by: &QString, ascending: bool) -> QString;

        #[cxx_name = "search"]
        #[qinvokable]
        fn search(self: &FileOps, root: &QString, query: &QString, show_hidden: bool, max: i32) -> QString;

        #[cxx_name = "categoryCounts"]
        #[qinvokable]
        fn category_counts(self: &FileOps, root: &QString) -> QString;

        #[cxx_name = "listKind"]
        #[qinvokable]
        fn list_kind(self: &FileOps, root: &QString, group: &QString, max: i32) -> QString;

        #[cxx_name = "places"]
        #[qinvokable]
        fn places(self: &FileOps) -> QString;

        #[cxx_name = "storageInfo"]
        #[qinvokable]
        fn storage_info(self: &FileOps, path: &QString) -> QString;

        #[cxx_name = "suggestName"]
        #[qinvokable]
        fn suggest_name(self: &FileOps, parent: &QString, base: &QString, is_dir: bool) -> QString;

        #[cxx_name = "createFolder"]
        #[qinvokable]
        fn create_folder(self: &FileOps, parent: &QString, name: &QString) -> QString;

        #[cxx_name = "createFile"]
        #[qinvokable]
        fn create_file(self: &FileOps, parent: &QString, name: &QString) -> QString;

        #[cxx_name = "renameItem"]
        #[qinvokable]
        fn rename_item(self: &FileOps, path: &QString, new_name: &QString) -> QString;

        /// `paths` is a JSON array of absolute paths.
        #[cxx_name = "copyItems"]
        #[qinvokable]
        fn copy_items(self: &FileOps, paths: &QString, dest: &QString) -> QString;

        #[cxx_name = "moveItems"]
        #[qinvokable]
        fn move_items(self: &FileOps, paths: &QString, dest: &QString) -> QString;

        #[cxx_name = "trashItems"]
        #[qinvokable]
        fn trash_items(self: &FileOps, paths: &QString) -> QString;

        #[cxx_name = "restoreItems"]
        #[qinvokable]
        fn restore_items(self: &FileOps, paths: &QString) -> QString;

        #[cxx_name = "deleteItems"]
        #[qinvokable]
        fn delete_items(self: &FileOps, paths: &QString) -> QString;

        #[cxx_name = "emptyTrash"]
        #[qinvokable]
        fn empty_trash(self: &FileOps) -> QString;

        #[cxx_name = "itemInfo"]
        #[qinvokable]
        fn item_info(self: &FileOps, path: &QString) -> QString;

        #[cxx_name = "imageSize"]
        #[qinvokable]
        fn image_size(self: &FileOps, path: &QString) -> QString;

        #[cxx_name = "readTextPreview"]
        #[qinvokable]
        fn read_text_preview(self: &FileOps, path: &QString, max_bytes: i32) -> QString;

        #[cxx_name = "openItem"]
        #[qinvokable]
        fn open_item(self: &FileOps, path: &QString) -> QString;

        #[cxx_name = "folderSvg"]
        #[qinvokable]
        fn folder_svg(self: &FileOps, style: &QString, color: &QString) -> QString;

        #[cxx_name = "loadPrefs"]
        #[qinvokable]
        fn load_prefs(self: &FileOps) -> QString;

        #[cxx_name = "savePrefs"]
        #[qinvokable]
        fn save_prefs(self: &FileOps, json: &QString) -> QString;
    }

    impl cxx_qt::Threading for FileOps {}
}

use crate::{devices, fsops, thumbs};
use cxx_qt::Threading;
use cxx_qt_lib::QString;

#[derive(Default)]
pub struct FileOpsRust;

fn qs(s: &str) -> QString {
    QString::from(s)
}

fn paths_from_json(json: &QString) -> Result<Vec<String>, String> {
    serde_json::from_str::<Vec<String>>(&json.to_string())
        .map_err(|_| "Invalid path list".to_string())
}

impl qobject::FileOps {
    pub fn cached_thumbnail(&self, path: &QString, size: i32, page: i32) -> QString {
        qs(&thumbs::cached(&path.to_string(), size.max(16) as u32, page.max(0) as u32))
    }

    pub fn request_thumbnail(&self, path: &QString, size: i32, page: i32) {
        let qt = self.qt_thread();
        let p = path.to_string();
        let (s, pg) = (size.max(16) as u32, page.max(0) as u32);
        let p2 = p.clone();
        thumbs::submit(p, s, pg, move |out| {
            let _ = qt.queue(move |obj| {
                obj.thumbnail_ready(&QString::from(p2.as_str()), s as i32, pg as i32, &QString::from(out.as_str()));
            });
        });
    }

    pub fn media_info(&self, path: &QString) -> QString {
        qs(&fsops::wrap(thumbs::media_info(&path.to_string())))
    }

    pub fn pdf_pages(&self, path: &QString) -> QString {
        qs(&fsops::wrap(thumbs::pdf_pages(&path.to_string())))
    }

    pub fn archive_list(&self, path: &QString) -> QString {
        qs(&fsops::wrap(thumbs::archive_list(&path.to_string())))
    }

    pub fn devices(&self) -> QString {
        qs(&fsops::wrap(devices::list()))
    }

    pub fn devices_key(&self) -> QString {
        qs(&devices::state_key())
    }

    fn spawn_device_action<F>(&self, action: &'static str, device: String, work: F)
    where
        F: FnOnce() -> Result<serde_json::Value, String> + Send + 'static,
    {
        let qt = self.qt_thread();
        std::thread::spawn(move || {
            let r = work();
            let (ok, msg, mp) = match r {
                Ok(v) => (
                    true,
                    v["message"].as_str().unwrap_or("").to_string(),
                    v["mountpoint"].as_str().unwrap_or("").to_string(),
                ),
                Err(e) => (false, e, String::new()),
            };
            let _ = qt.queue(move |obj| {
                obj.device_action_done(
                    &QString::from(action),
                    &QString::from(device.as_str()),
                    ok,
                    &QString::from(msg.as_str()),
                    &QString::from(mp.as_str()),
                );
            });
        });
    }

    pub fn mount_device(&self, device: &QString) {
        let d = device.to_string();
        let d2 = d.clone();
        self.spawn_device_action("mount", d, move || devices::mount(&d2));
    }

    pub fn unmount_device(&self, device: &QString, mountpoint: &QString) {
        let (d, m) = (device.to_string(), mountpoint.to_string());
        let d2 = d.clone();
        self.spawn_device_action("unmount", d, move || devices::unmount(&d2, &m));
    }

    pub fn eject_device(&self, device: &QString, parent: &QString, mountpoint: &QString, removable: bool) {
        let (d, p, m) = (device.to_string(), parent.to_string(), mountpoint.to_string());
        let d2 = d.clone();
        self.spawn_device_action("eject", d, move || devices::eject(&d2, &p, &m, removable));
    }

    pub fn home_dir(&self) -> QString {
        qs(&fsops::home().to_string_lossy())
    }

    pub fn start_path(&self) -> QString {
        // First non-flag CLI argument.
        let arg = std::env::args().skip(1).find(|a| !a.starts_with('-'));
        let Some(arg) = arg else { return qs("") };
        if let Some(dir) = fsops::normalize_dir(&arg) {
            return qs(&dir);
        }
        // A file: open its folder.
        let parent = fsops::parent_dir(&arg);
        qs(&fsops::normalize_dir(&parent).unwrap_or_default())
    }

    pub fn parent_dir(&self, path: &QString) -> QString {
        qs(&fsops::parent_dir(&path.to_string()))
    }

    pub fn normalize_dir(&self, path: &QString) -> QString {
        qs(&fsops::normalize_dir(&path.to_string()).unwrap_or_default())
    }

    pub fn list_dir(&self, path: &QString, show_hidden: bool, sort_by: &QString, ascending: bool) -> QString {
        qs(&fsops::wrap(fsops::list_dir(
            &path.to_string(),
            show_hidden,
            &sort_by.to_string(),
            ascending,
        )))
    }

    pub fn search(&self, root: &QString, query: &QString, show_hidden: bool, max: i32) -> QString {
        qs(&fsops::wrap(fsops::search(
            &root.to_string(),
            &query.to_string(),
            show_hidden,
            max.max(1) as usize,
        )))
    }

    pub fn category_counts(&self, root: &QString) -> QString {
        qs(&fsops::wrap(fsops::category_counts(&root.to_string())))
    }

    pub fn list_kind(&self, root: &QString, group: &QString, max: i32) -> QString {
        qs(&fsops::wrap(fsops::list_kind(&root.to_string(), &group.to_string(), max.max(1) as usize)))
    }

    pub fn places(&self) -> QString {
        qs(&fsops::wrap(fsops::places()))
    }

    pub fn storage_info(&self, path: &QString) -> QString {
        qs(&fsops::wrap(fsops::storage_info(&path.to_string())))
    }

    pub fn suggest_name(&self, parent: &QString, base: &QString, is_dir: bool) -> QString {
        qs(&fsops::suggest_name(&parent.to_string(), &base.to_string(), is_dir))
    }

    pub fn create_folder(&self, parent: &QString, name: &QString) -> QString {
        qs(&fsops::wrap(fsops::create_folder(&parent.to_string(), &name.to_string())))
    }

    pub fn create_file(&self, parent: &QString, name: &QString) -> QString {
        qs(&fsops::wrap(fsops::create_file(&parent.to_string(), &name.to_string())))
    }

    pub fn rename_item(&self, path: &QString, new_name: &QString) -> QString {
        qs(&fsops::wrap(fsops::rename_item(&path.to_string(), &new_name.to_string())))
    }

    pub fn copy_items(&self, paths: &QString, dest: &QString) -> QString {
        qs(&fsops::wrap(
            paths_from_json(paths).and_then(|p| fsops::copy_items(&p, &dest.to_string())),
        ))
    }

    pub fn move_items(&self, paths: &QString, dest: &QString) -> QString {
        qs(&fsops::wrap(
            paths_from_json(paths).and_then(|p| fsops::move_items(&p, &dest.to_string())),
        ))
    }

    pub fn trash_items(&self, paths: &QString) -> QString {
        qs(&fsops::wrap(paths_from_json(paths).and_then(|p| fsops::trash_items(&p))))
    }

    pub fn restore_items(&self, paths: &QString) -> QString {
        qs(&fsops::wrap(paths_from_json(paths).and_then(|p| fsops::restore_items(&p))))
    }

    pub fn delete_items(&self, paths: &QString) -> QString {
        qs(&fsops::wrap(paths_from_json(paths).and_then(|p| fsops::delete_items(&p))))
    }

    pub fn empty_trash(&self) -> QString {
        qs(&fsops::wrap(fsops::empty_trash()))
    }

    pub fn item_info(&self, path: &QString) -> QString {
        qs(&fsops::wrap(fsops::item_info(&path.to_string())))
    }

    pub fn image_size(&self, path: &QString) -> QString {
        qs(&fsops::wrap(fsops::image_size(&path.to_string())))
    }

    pub fn read_text_preview(&self, path: &QString, max_bytes: i32) -> QString {
        qs(&fsops::wrap(fsops::read_text_preview(
            &path.to_string(),
            max_bytes.max(1) as usize,
        )))
    }

    pub fn open_item(&self, path: &QString) -> QString {
        qs(&fsops::wrap(fsops::open_item(&path.to_string())))
    }

    pub fn folder_svg(&self, style: &QString, color: &QString) -> QString {
        qs(&fsops::folder_svg(&style.to_string(), &color.to_string()))
    }

    pub fn load_prefs(&self) -> QString {
        qs(&fsops::load_prefs())
    }

    pub fn save_prefs(&self, json: &QString) -> QString {
        qs(&fsops::wrap(fsops::save_prefs(&json.to_string())))
    }
}
