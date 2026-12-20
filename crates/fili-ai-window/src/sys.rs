// The calls into libc and Qt that have no safe Rust API: the only module with unsafe code (main.rs opts it in), each block
// with the reason it is sound. Everything else uses the safe functions below.
use cxx_qt_lib::{QMessageLogContext, QString, QtMsgType};

/// Hours, minutes and seconds of `secs` (seconds since the epoch) in the local time zone.
pub fn local_hms(secs: i64) -> (i32, i32, i32) {
    // SAFETY: libc::tm is plain old data (integers and a pointer), for which all zeroes is a valid value
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: both pointers come from references to live locals; localtime_r only writes into `tm` (on failure it leaves
    // it untouched: midnight is printed, as before)
    unsafe { libc::localtime_r(&raw const secs, &raw mut tm) };
    (tm.tm_hour, tm.tm_min, tm.tm_sec)
}

// Qt has no Rust API to install a message handler (cxx-qt-lib only formats messages), so the function is declared here by its
// symbol in libQt6Core: qInstallMessageHandler(QtMessageHandler), whose handler takes (QtMsgType, const QMessageLogContext &,
// const QString &): C++ references are plain pointers in the C calling convention, and QtMsgType is an int. The symbol is
// checked at link time: if a Qt version renames it, the build fails instead of silently losing the messages.
pub type QtHandler = extern "C" fn(QtMsgType, &QMessageLogContext<'_>, &QString);

unsafe extern "C" {
    #[link_name = "_Z22qInstallMessageHandlerPFv9QtMsgTypeRK18QMessageLogContextRK7QStringE"]
    fn q_install_message_handler(handler: Option<QtHandler>) -> Option<QtHandler>;
}

/// Makes `handler` receive every message of Qt from now on.
pub fn install_qt_message_handler(handler: QtHandler) {
    // SAFETY: the signature matches the C++ declaration (see above); the handler is a plain function, valid for the whole
    // program, and Qt may call it from any thread, which it supports (it only takes locks of its own)
    unsafe { q_install_message_handler(Some(handler)) };
}
