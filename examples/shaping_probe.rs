use pdf2::{Document, DocumentBuilder, Rect, TextLine};

fn line(text: &str, y: f64) -> TextLine {
    TextLine { text: text.to_string(), x: 56.0, y, font_size: 24.0 }
}

fn main() {
    let lines = [
        line("Hello Helvetica", 730.0),
        line("بت", 680.0),
        line("مرحبا", 660.0),
        line("بالعالم", 630.0),
        line("مرحبا بالعالم!", 600.0),
        line("ب ت", 570.0),
        line("नमस्ते", 540.0),
        line("क्ष", 510.0),
    ];
    let mut builder = DocumentBuilder::new();
    builder.add_text_page(Rect::new(0.0, 0.0, 612.0, 792.0), &lines).unwrap();
    let bytes = builder.save().unwrap();
    std::fs::write("/tmp/pdf2-shaped.pdf", &bytes).unwrap();
    let document = Document::open(&bytes[..]).unwrap();
    let page = document.page(0).unwrap();
    println!("{}", String::from_utf8_lossy(&document.page_content(&page).unwrap()));
    println!("EXTRACT: {:?}", document.extract_text(&page).unwrap());
}
