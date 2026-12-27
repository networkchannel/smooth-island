//! Notifications of a phone that come through Phone Link. Each app on the phone is a sender of its
//! own there; Phone Link keeps the names and icons of those it has met.
use crate::image::{self, Pixels};
use crate::sqlite::Db;
use std::ffi::CString;

/// Phone Link itself, which can open what the phone sent.
pub const LINK: &str = "Microsoft.YourPhone_8wekyb3d8bbwe!App";
const SENDER: &str = "Microsoft.YourPhone_8wekyb3d8bbwe!YourPhoneNotifications_";

/// The app on the phone that is behind a sender, as `com.google.Gmail`.
pub fn app(sender: &str) -> Option<&str> {
    // It becomes part of a question to a database.
    sender.strip_prefix(SENDER).filter(|a| !a.is_empty() && a.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')))
}
fn ask<T>(app: &str, what: &str, answer: impl Fn(&Db, CString) -> Option<T>) -> Option<T> {
    let root = std::path::Path::new(&std::env::var_os("LOCALAPPDATA")?).join(r"Packages\Microsoft.YourPhone_8wekyb3d8bbwe\LocalCache\Indexed");
    // One folder for each phone.
    std::fs::read_dir(root).ok()?.flatten().find_map(|phone| {
        let db = Db::open(&phone.path().join(r"System\Database\phoneapps.db"))?;
        answer(&db, CString::new(format!("SELECT {what} FROM phone_apps WHERE package_name = '{app}' COLLATE NOCASE LIMIT 1")).ok()?)
    })
}
pub fn name(sender: &str) -> Option<String> {
    let app = app(sender)?;
    let known = ask(app, "app_name", |db, sql| db.rows(&sql, 0)?.pop()?.pop());
    known.filter(|n| !n.is_empty()).or_else(|| guess(app))
}
pub fn icon(sender: &str) -> Option<Pixels> {
    image::decode(&ask(app(sender)?, "blob", |db, sql| db.blob(&sql))?, 128).ok()
}
/// `net.whatsapp.WhatsApp` says it well enough until Phone Link knows better.
fn guess(app: &str) -> Option<String> {
    let last = app.rsplit('.').next()?;
    let mut c = last.chars();
    Some(c.next()?.to_uppercase().chain(c).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn senders_on_a_phone() {
        let of = |a: &str| format!("{SENDER}{a}");
        assert_eq!(app(&of("com.google.Gmail")), Some("com.google.Gmail"));
        assert_eq!(app("Microsoft.YourPhone_8wekyb3d8bbwe!App"), None);
        assert_eq!(app(&of("x' OR 1=1")), None);
        assert_eq!(guess("com.revolut.revolut").as_deref(), Some("Revolut"));
        assert_eq!(guess("net.whatsapp.WhatsApp").as_deref(), Some("WhatsApp"));
    }
}
