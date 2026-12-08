//! Step 14, PR 3: the clipboard with typed data.

use veka_ui::{
    ClipboardContent, clipboard_data, clipboard_has, clipboard_text, set_clipboard_text, write_clipboard,
};

#[test]
fn des_donnees_typees_avec_le_texte() {
    write_clipboard(ClipboardContent::text("Lampe").with_data("krampus/actor", b"{\"id\":7}".to_vec()));
    assert_eq!(
        clipboard_text().as_deref(),
        Some("Lampe"),
        "other apps see the text"
    );
    assert_eq!(
        clipboard_data("krampus/actor").as_deref(),
        Some(&b"{\"id\":7}"[..])
    );
    assert!(!clipboard_has("image/png"));
    // Another copy replaces the data.
    set_clipboard_text("autre chose");
    assert!(!clipboard_has("krampus/actor"));
}
