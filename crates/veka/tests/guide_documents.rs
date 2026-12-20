//! The Rust example of the site's guide "Apps à documents" builds (it is not run: it opens windows).
#![cfg(feature = "app")]

use veka::prelude::*;
use veka::ui::{ContentType, FileDocument};

#[derive(Clone, Default)]
struct Note {
    texte: String,
}

impl FileDocument for Note {
    fn readable_types() -> Vec<ContentType> {
        vec![ContentType::new("Note", &["note", "txt"])]
    }
    fn read(octets: &[u8]) -> Result<Self, String> {
        Ok(Note {
            texte: String::from_utf8_lossy(octets).into_owned(),
        })
    }
    fn write(&self) -> Result<Vec<u8>, String> {
        Ok(self.texte.clone().into_bytes())
    }
}

#[allow(dead_code)]
fn main_of_the_guide() {
    App::new()
        .app_id("com.exemple.notes")
        .document_group(Note::default, |doc: Document<Note>| {
            TextEditor(doc.bind(|n| n.texte.clone(), |n, t| n.texte = t)).padding(12)
        })
        .run()
        .unwrap();
}

#[test]
fn the_note_reads_and_writes() {
    let doc = Document::new(Note::read(b"hi").unwrap());
    assert_eq!(doc.bytes().unwrap(), b"hi");
    assert!(!doc.is_edited());
    doc.update(|n| n.texte.push('!'));
    assert!(doc.is_edited());
}
