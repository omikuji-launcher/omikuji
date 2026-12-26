use std::ffi::{CStr, CString};
use std::os::raw::c_char;

use cxx_qt_lib::QString;
use mitsuki_core::i18n::{self, Text};

unsafe extern "C" {
    fn mitsuki_languages(lang: *const c_char) -> *const c_char;
    fn mitsuki_translate(context: *const c_char, text: *const c_char) -> *const c_char;
}

pub fn use_languages_of(lang: &CStr) {
    let languages = unsafe { CStr::from_ptr(mitsuki_languages(lang.as_ptr())) };
    i18n::set_languages(
        languages
            .to_string_lossy()
            .split(',')
            .map(String::from)
            .collect(),
    );
}

pub fn translate(text: &Text) -> QString {
    let rendered = text.render(|template| {
        let Ok(source) = CString::new(template) else {
            return template.to_string();
        };
        let ptr = unsafe { mitsuki_translate(i18n::CONTEXT.as_ptr(), source.as_ptr()) };
        unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned()
    });
    QString::from(&rendered)
}
