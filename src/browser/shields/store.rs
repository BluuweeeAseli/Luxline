// WebKit's compiled filter store (not wrapped by the Rust bindings)
use crate::data::storage::data_file;
use gtk::{
    gio,
    glib::{self, translate::ToGlibPtr},
};
use std::{
    ffi::{CString, c_void},
    os::unix::ffi::OsStrExt,
    ptr,
};
use webkit2gtk_sys as ffi;

pub(in crate::browser) type Done = Box<dyn FnOnce(*mut ffi::WebKitUserContentFilter)>;
type Finish = unsafe extern "C" fn(
    *mut ffi::WebKitUserContentFilterStore,
    *mut gio::ffi::GAsyncResult,
    *mut *mut glib::ffi::GError,
) -> *mut ffi::WebKitUserContentFilter;

unsafe fn finish(
    store: *mut glib::gobject_ffi::GObject,
    result: *mut gio::ffi::GAsyncResult,
    data: *mut c_void,
    get: Finish,
) {
    // SAFETY: `data` is the box created in `load` or `save`, used exactly once
    unsafe {
        let done = Box::from_raw(data as *mut Done);
        let mut error = ptr::null_mut();
        let filter = get(store.cast(), result, &mut error);
        if !error.is_null() {
            glib::ffi::g_error_free(error);
        }
        done(filter);
    }
}

unsafe extern "C" fn loaded(
    store: *mut glib::gobject_ffi::GObject,
    result: *mut gio::ffi::GAsyncResult,
    data: *mut c_void,
) {
    unsafe {
        finish(
            store,
            result,
            data,
            ffi::webkit_user_content_filter_store_load_finish,
        )
    }
}

unsafe extern "C" fn saved(
    store: *mut glib::gobject_ffi::GObject,
    result: *mut gio::ffi::GAsyncResult,
    data: *mut c_void,
) {
    unsafe {
        finish(
            store,
            result,
            data,
            ffi::webkit_user_content_filter_store_save_finish,
        )
    }
}

fn new_store() -> Option<*mut ffi::WebKitUserContentFilterStore> {
    let folder = CString::new(data_file("filters").as_os_str().as_bytes()).ok()?;
    Some(unsafe { ffi::webkit_user_content_filter_store_new(folder.as_ptr()) })
}

pub(super) fn load(key: &str, done: Done) {
    let (Some(store), Ok(key)) = (new_store(), CString::new(key)) else {
        return;
    };
    let data = Box::into_raw(Box::new(done));
    unsafe {
        ffi::webkit_user_content_filter_store_load(
            store,
            key.as_ptr(),
            ptr::null_mut(),
            Some(loaded),
            data.cast(),
        );
        glib::gobject_ffi::g_object_unref(store.cast());
    }
}

pub(in crate::browser) fn save(key: &str, json: String, done: Done) {
    let (Some(store), Ok(key)) = (new_store(), CString::new(key)) else {
        return;
    };
    let source = glib::Bytes::from_owned(json.into_bytes());
    let data = Box::into_raw(Box::new(done));
    unsafe {
        let bytes = ToGlibPtr::<*mut glib::ffi::GBytes>::to_glib_none(&source);
        ffi::webkit_user_content_filter_store_save(
            store,
            key.as_ptr(),
            bytes.0,
            ptr::null_mut(),
            Some(saved),
            data.cast(),
        );
        glib::gobject_ffi::g_object_unref(store.cast());
    }
}
