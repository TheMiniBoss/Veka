//! Text fields (step 9): name, e-mail and password. Tab goes from a field to the next, Return submits and
//! Escape clears. `cargo run --example sign_up_form` (same drawing as `vk/sign_up_form.vk`, tested).

use veka::prelude::*;

pub fn view() -> impl View {
    let name = State::new(String::new());
    let email = State::new(String::new());
    let password = State::new(String::new());
    let message = State::new(String::from("Fill in the form, then press Enter."));
    let submit = move || {
        if name.get().is_empty() {
            message.set("The name is missing.".into());
        } else {
            message.set(format!("Welcome, {} ({})!", name.get(), email.get()));
        }
    };
    let clear = move || {
        name.set(String::new());
        email.set(String::new());
        password.set(String::new());
        message.set("Form cleared.".into());
    };
    VStack![alignment: Alignment::Leading, spacing: 12;
        Text("Sign up").font(Font::Title),
        Text("Name"),
        TextField("Ana Martin", name).frame_width(280),
        Text("Email"),
        TextField("ana@example.com", email).frame_width(280),
        Text("Password"),
        SecureField("At least 8 characters", password).frame_width(280),
        Text(message.get()).font(Font::Headline),
        HStack![spacing: 12;
            Button("Clear", clear).keyboard_shortcut(KeyEquivalent::Escape, Modifiers::NONE),
            Button("Submit", submit),
        ],
        Text("Tab: next field · Enter: submit · Escape: clear").font(Font::Caption),
    ]
    .on_submit(submit)
    .padding(24)
}

#[allow(dead_code)]
fn main() {
    if let Err(e) = App::new().window("Form", view).run() {
        eprintln!("Veka: {e}");
        std::process::exit(1);
    }
}
