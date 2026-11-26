use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

use gloo_events::{EventListener, EventListenerOptions};
use gloo_timers::callback::Timeout;
use js_sys::{Array, Uint8Array};
use serde::{Deserialize, Serialize};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    Document, Element, HtmlDialogElement, HtmlElement, HtmlIFrameElement, KeyboardEvent, Node,
    PointerEvent, Range,
};

use crate::{
    book::{Book, Location, SAMPLE, resolve},
    examples::{EXAMPLES, normalize},
};

type Reader = Rc<RefCell<App>>;
const POSITION_KEY: &str = "zenkai:22367:position:v1";
const FONT_KEY: &str = "zenkai:font-size:v1";
const BOOK_CSS: &str = r#"
html { background: #f7f5ef; scroll-behavior: auto; scrollbar-width: thin; scrollbar-color: #d6d8cb transparent; }
body, body.x-ebookmaker { width: calc(100% - 64px); max-width: 640px; margin: 0 auto; padding: 60px 0 100px; background: #f7f5ef; color: #34392f; font-family: Georgia, 'Times New Roman', serif; font-size: var(--reader-size, 22px); line-height: 1.85; }
img, svg { max-width: 100%; height: auto; }
p { hyphens: auto; }
body.x-ebookmaker-coverpage { width: calc(100% - 48px); max-width: 640px; margin: 0 auto; padding: 24px 0; }
.x-ebookmaker-cover { background: transparent; }
.x-ebookmaker-cover svg { display: block; width: 100%; height: calc(100vh - 48px); }
a { color: inherit; }
:focus-visible { outline: 2px solid #657852; outline-offset: 3px; }
@media (max-width: 650px) { body, body.x-ebookmaker { width: calc(100% - 44px); padding-top: 32px; padding-bottom: 80px; line-height: 1.8; } }
"#;

#[derive(Clone, Serialize, Deserialize)]
struct Position {
    path: String,
    block: usize,
    fraction: f64,
}

struct Gloss {
    example: usize,
    range: Range,
}

struct App {
    document: Document,
    frame: HtmlIFrameElement,
    book: Book,
    urls: BTreeMap<String, String>,
    path: String,
    destination: Option<Location>,
    restore: Option<Position>,
    font_size: u32,
    glosses: Vec<Gloss>,
    active: Option<usize>,
    pending: Option<usize>,
    keyboard_cursor: Option<usize>,
    keyboard_help: Option<Timeout>,
    keyboard_scroll: bool,
    dwell: Option<Timeout>,
    dismissal: Option<Timeout>,
    save: Option<Timeout>,
    touch_start: Option<(i32, i32)>,
    listeners: Vec<EventListener>,
    book_listeners: Vec<EventListener>,
}

fn window() -> web_sys::Window {
    web_sys::window().expect("browser window")
}
fn element(document: &Document, id: &str) -> Element {
    document
        .get_element_by_id(id)
        .expect("reader shell element")
}
fn html(document: &Document, id: &str) -> HtmlElement {
    element(document, id).unchecked_into()
}
fn store(key: &str, value: &str) {
    if let Ok(Some(storage)) = window().local_storage() {
        let _ = storage.set_item(key, value);
    }
}
fn stored(key: &str) -> Option<String> {
    window()
        .local_storage()
        .ok()
        .flatten()?
        .get_item(key)
        .ok()
        .flatten()
}
fn report(error: JsValue) {
    web_sys::console::error_1(&error);
}

pub fn start() -> Result<(), JsValue> {
    let document = window().document().ok_or("Missing browser document")?;
    let book = Book::from_epub(SAMPLE).map_err(JsValue::from)?;
    let frame: HtmlIFrameElement = element(&document, "book").dyn_into()?;
    let mut urls = BTreeMap::new();
    for (path, resource) in &book.resources {
        if resource.media_type == "application/xhtml+xml" {
            continue;
        }
        let data = Array::new();
        data.push(&Uint8Array::from(resource.bytes.as_slice()));
        let options = web_sys::BlobPropertyBag::new();
        options.set_type(&resource.media_type);
        let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&data, &options)?;
        urls.insert(
            path.clone(),
            web_sys::Url::create_object_url_with_blob(&blob)?,
        );
    }
    let restore: Option<Position> = stored(POSITION_KEY)
        .and_then(|s| serde_json::from_str(&s).ok())
        .filter(|p: &Position| {
            book.spine.contains(&p.path)
                && p.fraction.is_finite()
                && (0.0..=1.0).contains(&p.fraction)
        });
    let font_size = stored(FONT_KEY)
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or_else(|| {
            if window()
                .inner_width()
                .ok()
                .and_then(|v| v.as_f64())
                .unwrap_or(1024.0)
                < 650.0
            {
                20
            } else {
                22
            }
        })
        .clamp(18, 30);
    element(&document, "book-title").set_text_content(Some(&book.title));
    element(&document, "book-author").set_text_content(Some(&book.author));
    let initial = restore
        .as_ref()
        .map(|p| Location {
            path: p.path.clone(),
            fragment: None,
        })
        .unwrap_or_else(|| book.contents[1].location.clone());
    let app = Rc::new(RefCell::new(App {
        document,
        frame,
        book,
        urls,
        path: String::new(),
        destination: None,
        restore,
        font_size,
        glosses: Vec::new(),
        active: None,
        pending: None,
        keyboard_cursor: None,
        keyboard_help: None,
        keyboard_scroll: false,
        dwell: None,
        dismissal: None,
        save: None,
        touch_start: None,
        listeners: Vec::new(),
        book_listeners: Vec::new(),
    }));
    build_contents(&app)?;
    bind_shell(&app);
    navigate(&app, initial)?;
    Ok(())
}

fn bind_shell(app: &Reader) {
    let document = app.borrow().document.clone();
    let frame = app.borrow().frame.clone();
    let handle = app.clone();
    app.borrow_mut()
        .listeners
        .push(EventListener::new(&frame, "load", move |_| {
            if let Err(error) = loaded(&handle) {
                report(error);
            }
        }));
    for (button, dialog) in [
        ("contents-button", "contents-dialog"),
        ("chapter-button", "contents-dialog"),
        ("type-button", "type-dialog"),
        ("about-button", "about-dialog"),
        ("help-button", "about-dialog"),
    ] {
        let handle = app.clone();
        app.borrow_mut().listeners.push(EventListener::new(
            &element(&document, button),
            "click",
            move |_| {
                hide(&handle);
                let dialog: HtmlDialogElement =
                    element(&handle.borrow().document, dialog).unchecked_into();
                let _ = dialog.show_modal();
            },
        ));
    }
    for (button, change) in [("smaller", -2_i32), ("larger", 2)] {
        let handle = app.clone();
        app.borrow_mut().listeners.push(EventListener::new(
            &element(&document, button),
            "click",
            move |_| {
                hide(&handle);
                let before = capture_position(&handle.borrow());
                {
                    let mut state = handle.borrow_mut();
                    state.font_size = (state.font_size as i32 + change).clamp(18, 30) as u32;
                    apply_font(&state);
                    store(FONT_KEY, &state.font_size.to_string());
                    if let Some(position) = before {
                        restore_position(&state, &position);
                    }
                }
                update_position(&handle);
            },
        ));
    }
    let handle = app.clone();
    app.borrow_mut().listeners.push(EventListener::new(
        &element(&document, "meaning"),
        "pointerenter",
        move |_| {
            handle.borrow_mut().dismissal = None;
        },
    ));
    let handle = app.clone();
    app.borrow_mut().listeners.push(EventListener::new(
        &element(&document, "meaning"),
        "pointerleave",
        move |_| {
            schedule_dismissal(&handle);
        },
    ));
    let handle = app.clone();
    app.borrow_mut()
        .listeners
        .push(EventListener::new(&frame, "pointerleave", move |_| {
            schedule_dismissal(&handle)
        }));
    let handle = app.clone();
    app.borrow_mut()
        .listeners
        .push(EventListener::new_with_options(
            &document,
            "keydown",
            EventListenerOptions::enable_prevent_default(),
            move |event| {
                keyboard(&handle, event.unchecked_ref::<KeyboardEvent>());
            },
        ));
    let handle = app.clone();
    app.borrow_mut()
        .listeners
        .push(EventListener::new(&document, "pointerdown", move |event| {
            let on_help = event
                .target()
                .and_then(|t| t.dyn_into::<Element>().ok())
                .is_some_and(|e| e.closest("#meaning").ok().flatten().is_some());
            if !on_help {
                hide(&handle);
            }
        }));
    let handle = app.clone();
    app.borrow_mut()
        .listeners
        .push(EventListener::new(&window(), "resize", move |_| {
            hide(&handle);
            update_position(&handle);
        }));
    let handle = app.clone();
    app.borrow_mut()
        .listeners
        .push(EventListener::new(&window(), "pagehide", move |_| {
            update_position(&handle)
        }));
    let handle = app.clone();
    app.borrow_mut().listeners.push(EventListener::new(
        &document,
        "visibilitychange",
        move |_| {
            hide(&handle);
            update_position(&handle);
        },
    ));
}

fn build_contents(app: &Reader) -> Result<(), JsValue> {
    let state = app.borrow();
    let nav = element(&state.document, "contents");
    let mut entries = vec![(
        "Cover".to_owned(),
        Location {
            path: state.book.spine[0].clone(),
            fragment: None,
        },
    )];
    entries.extend(
        state
            .book
            .contents
            .iter()
            .map(|c| (c.title.clone(), c.location.clone())),
    );
    drop(state);
    for (index, (title, location)) in entries.into_iter().enumerate() {
        let document = app.borrow().document.clone();
        let button = document.create_element("button")?;
        if matches!(title.as_str(), "I." | "II." | "III.") {
            button.set_class_name("chapter-entry");
        }
        let label = match title.as_str() {
            "DIE VERWANDLUNG" => "Title & publication notices".to_owned(),
            "THE FULL PROJECT GUTENBERG™ LICENSE" => "License & credits".to_owned(),
            "I." | "II." | "III." => format!("Chapter {title}"),
            _ => title,
        };
        button.set_text_content(Some(&label));
        let marker = document.create_element("span")?;
        marker.set_class_name("current-marker");
        marker.set_attribute("aria-hidden", "true")?;
        marker.set_text_content(Some("Reading"));
        button.append_child(&marker)?;
        button.set_attribute("data-entry", &index.to_string())?;
        nav.append_child(&button)?;
        let handle = app.clone();
        app.borrow_mut()
            .listeners
            .push(EventListener::new(&button, "click", move |_| {
                let dialog: HtmlDialogElement =
                    element(&handle.borrow().document, "contents-dialog").unchecked_into();
                dialog.close();
                if let Err(error) = navigate(&handle, location.clone()) {
                    report(error);
                }
                let _ = handle.borrow().frame.focus();
            }));
    }
    Ok(())
}

fn prepare_document(state: &App, path: &str) -> Result<String, JsValue> {
    let resource = state.book.resources.get(path).ok_or("Missing chapter")?;
    if resource.media_type != "application/xhtml+xml" {
        return Err("Unsupported spine content".into());
    }
    let source =
        std::str::from_utf8(&resource.bytes).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let parser = web_sys::DomParser::new()?;
    let xhtml = parser.parse_from_string(source, web_sys::SupportedType::ApplicationXhtmlXml)?;
    if xhtml.query_selector("parsererror")?.is_some() {
        return Err("Invalid EPUB XHTML document".into());
    }
    // Import into an HTML document so XML self-closing elements serialize with HTML end tags.
    let document = parser.parse_from_string(
        "<!doctype html><html><head></head><body></body></html>",
        web_sys::SupportedType::TextHtml,
    )?;
    let root = document.import_node_with_deep(
        &xhtml.document_element().ok_or("Missing XHTML root")?.into(),
        true,
    )?;
    document.replace_child(
        &root,
        &document
            .document_element()
            .ok_or("Missing HTML root")?
            .into(),
    )?;
    let forbidden = document.query_selector_all("script, iframe, object, embed, base, form, input, button, textarea, select, meta[http-equiv], link:not([rel='stylesheet'])")?;
    for i in 0..forbidden.length() {
        if let Some(node) = forbidden.item(i)
            && let Some(parent) = node.parent_node()
        {
            parent.remove_child(&node)?;
        }
    }
    let elements = document.query_selector_all("*")?;
    for i in 0..elements.length() {
        let Some(node) = elements.item(i).and_then(|n| n.dyn_into::<Element>().ok()) else {
            continue;
        };
        for name in node
            .get_attribute_names()
            .iter()
            .filter_map(|name| name.as_string())
        {
            if name.to_ascii_lowercase().starts_with("on")
                || [
                    "srcdoc",
                    "srcset",
                    "formaction",
                    "target",
                    "contenteditable",
                    "autofocus",
                ]
                .contains(&name.as_str())
            {
                node.remove_attribute(&name)?;
            }
        }
        if node.tag_name().eq_ignore_ascii_case("a") {
            if let Some(href) = node.get_attribute("href") {
                if href.starts_with("https://") || href.starts_with("http://") {
                    node.set_attribute("data-external-href", &href)?;
                } else if let Ok(location) = resolve(path, &href)
                    && state.book.spine.contains(&location.path)
                {
                    node.set_attribute("data-book-href", &href)?;
                }
                node.set_attribute("href", "#")?;
            }
            continue;
        }
        for attribute in ["href", "src", "xlink:href", "poster"] {
            if let Some(reference) = node.get_attribute(attribute) {
                let url = resolve(path, &reference)
                    .ok()
                    .and_then(|l| state.urls.get(&l.path));
                if let Some(url) = url {
                    node.set_attribute(attribute, url)?;
                } else {
                    node.remove_attribute(attribute)?;
                }
            }
        }
    }
    let head = document.head().ok_or("Chapter is missing its head")?;
    let csp = document.create_element("meta")?;
    csp.set_attribute("http-equiv", "Content-Security-Policy")?;
    csp.set_attribute("content", "default-src 'none'; script-src 'none'; style-src 'unsafe-inline' blob:; img-src blob: data:; font-src blob: data:; base-uri 'none'; form-action 'none'")?;
    head.insert_before(&csp, head.first_child().as_ref())?;
    let style = document.create_element("style")?;
    style.set_text_content(Some(BOOK_CSS));
    head.append_child(&style)?;
    Ok(format!(
        "<!doctype html>{}",
        document
            .document_element()
            .ok_or("Missing chapter root")?
            .outer_html()
    ))
}

fn navigate(app: &Reader, location: Location) -> Result<(), JsValue> {
    hide(app);
    let mut state = app.borrow_mut();
    if !state.book.spine.contains(&location.path) {
        return Err("Navigation target is not in this book".into());
    }
    state.save = None;
    if state.path == location.path {
        scroll_to(&state, &location);
        drop(state);
        update_position(app);
        return Ok(());
    }
    let source = prepare_document(&state, &location.path)?;
    state.book_listeners.clear();
    state.glosses.clear();
    state.keyboard_cursor = None;
    state.path = location.path.clone();
    state.destination = Some(location);
    state.frame.set_srcdoc(&source);
    Ok(())
}

fn loaded(app: &Reader) -> Result<(), JsValue> {
    let document = app
        .borrow()
        .frame
        .content_document()
        .ok_or("Cannot access book document")?;
    if app.borrow().destination.is_none() {
        return Ok(());
    }
    {
        let mut state = app.borrow_mut();
        apply_font(&state);
        state.glosses = find_glosses(&document)?;
        if let Some(position) = state.restore.take() {
            restore_position(&state, &position);
        } else if let Some(location) = state.destination.as_ref() {
            scroll_to(&state, location);
        }
        state.destination = None;
        html(&state.document, "loading").set_hidden(true);
    }
    bind_book(app, &document);
    update_position(app);
    Ok(())
}

fn apply_font(state: &App) {
    if let Some(root) = state
        .frame
        .content_document()
        .and_then(|document| document.document_element())
        .map(|e| e.unchecked_into::<HtmlElement>())
    {
        let _ = root
            .style()
            .set_property("--reader-size", &format!("{}px", state.font_size));
    }
    element(&state.document, "font-size").set_text_content(Some(&state.font_size.to_string()));
    for (id, disabled) in [
        ("smaller", state.font_size <= 18),
        ("larger", state.font_size >= 30),
    ] {
        let button: web_sys::HtmlButtonElement = element(&state.document, id).unchecked_into();
        button.set_disabled(disabled);
    }
}

fn scroll_to(state: &App, location: &Location) {
    if let Some(document) = state.frame.content_document()
        && let Some(window) = document.default_view()
    {
        let y = location
            .fragment
            .as_ref()
            .and_then(|id| document.get_element_by_id(id))
            .map(|e| e.get_bounding_client_rect().top() + window.scroll_y().unwrap_or(0.0) - 42.0)
            .unwrap_or(0.0);
        window.scroll_to_with_x_and_y(0.0, y.max(0.0));
    }
}

fn blocks(document: &Document) -> Option<web_sys::NodeList> {
    document
        .query_selector_all("h1, h2, p, pre, figure, svg")
        .ok()
}

fn capture_position(state: &App) -> Option<Position> {
    let document = state.frame.content_document()?;
    let blocks = blocks(&document)?;
    let mut position = Position {
        path: state.path.clone(),
        block: 0,
        fraction: 0.0,
    };
    for i in 0..blocks.length() {
        let node: Element = blocks.item(i)?.unchecked_into();
        let rect = node.get_bounding_client_rect();
        if rect.top() > 45.0 {
            break;
        }
        if rect.height() > 0.0 {
            position.block = i as usize;
            position.fraction = ((42.0 - rect.top()) / rect.height()).clamp(0.0, 1.0);
        }
    }
    Some(position)
}

fn restore_position(state: &App, position: &Position) {
    let Some(document) = state.frame.content_document() else {
        return;
    };
    let Some(window) = document.default_view() else {
        return;
    };
    if let Some(node) = blocks(&document)
        .and_then(|nodes| nodes.item(position.block as u32))
        .map(|n| n.unchecked_into::<Element>())
    {
        let rect = node.get_bounding_client_rect();
        window.scroll_to_with_x_and_y(
            0.0,
            (rect.top() + window.scroll_y().unwrap_or(0.0) + rect.height() * position.fraction
                - 42.0)
                .max(0.0),
        );
    }
}

fn update_position(app: &Reader) {
    let state = app.borrow();
    if state.destination.is_some() {
        return;
    }
    if let Some(position) = capture_position(&state)
        && let Ok(json) = serde_json::to_string(&position)
    {
        store(POSITION_KEY, &json);
    }
    let Some(document) = state.frame.content_document() else {
        return;
    };
    let Some(window) = document.default_view() else {
        return;
    };
    let scroll = window.scroll_y().unwrap_or(0.0);
    let height = document
        .document_element()
        .map(|e| e.scroll_height())
        .unwrap_or(1) as f64
        - state.frame.client_height() as f64;
    let progress = (scroll / height.max(1.0)).clamp(0.0, 1.0);
    let _ = html(&state.document, "progress")
        .style()
        .set_property("width", &format!("{}%", progress * 100.0));
    let mut current = if state.path == state.book.spine[0] {
        "Cover"
    } else {
        "Publication"
    };
    let mut selected = 0;
    for (i, chapter) in state.book.contents.iter().enumerate() {
        if chapter.location.path != state.path {
            continue;
        }
        let reached = chapter
            .location
            .fragment
            .as_ref()
            .and_then(|id| document.get_element_by_id(id))
            .is_none_or(|e| e.get_bounding_client_rect().top() <= 100.0);
        if reached {
            current = match chapter.title.as_str() {
                "THE FULL PROJECT GUTENBERG™ LICENSE" => "License",
                "DIE VERWANDLUNG" => "Title page",
                title => title,
            };
            selected = i + 1;
        }
    }
    let label = match current {
        "I." | "II." | "III." => format!("Chapter {current}"),
        _ => current.to_owned(),
    };
    element(&state.document, "chapter-label").set_text_content(Some(&label));
    let help_available = state.glosses.iter().any(|gloss| {
        let rect = gloss.range.get_bounding_client_rect();
        rect.bottom() > 0.0 && rect.top() < state.frame.client_height() as f64
    });
    let status = if help_available {
        "Sample help in view"
    } else {
        "Sample help · opening only"
    };
    element(&state.document, "help-status").set_text_content(Some(status));
    let _ = element(&state.document, "help-button").set_attribute(
        "data-available",
        if help_available { "true" } else { "false" },
    );
    if let Ok(buttons) = state.document.query_selector_all("#contents button") {
        for i in 0..buttons.length() {
            if let Some(button) = buttons.item(i).and_then(|n| n.dyn_into::<Element>().ok()) {
                if i as usize == selected {
                    let _ = button.set_attribute("aria-current", "location");
                } else {
                    let _ = button.remove_attribute("aria-current");
                }
            }
        }
    }
}

fn find_glosses(document: &Document) -> Result<Vec<Gloss>, JsValue> {
    let paragraphs = document.query_selector_all("p")?;
    let mut glosses = Vec::new();
    for i in 0..paragraphs.length() {
        let Some(paragraph) = paragraphs.item(i) else {
            continue;
        };
        let content = normalize(&paragraph.text_content().unwrap_or_default());
        let matches: Vec<_> = EXAMPLES
            .iter()
            .enumerate()
            .filter(|(_, e)| content.starts_with(e.passage))
            .collect();
        if matches.is_empty() {
            continue;
        }
        let walker = document.create_tree_walker_with_what_to_show(&paragraph, 4)?;
        let mut normalized = String::new();
        let mut positions: Vec<(Node, u32, u32)> = Vec::new();
        while let Some(node) = walker.next_node()? {
            let mut offset = 0;
            for character in node.text_content().unwrap_or_default().chars() {
                let length = character.len_utf16() as u32;
                if !character.is_whitespace()
                    || (!normalized.is_empty() && !normalized.ends_with(' '))
                {
                    normalized.push(if character.is_whitespace() {
                        ' '
                    } else {
                        character
                    });
                    positions.push((node.clone(), offset, offset + length));
                }
                offset += length;
            }
        }
        for (example, entry) in matches {
            if let Some(start) = normalized.find(entry.phrase) {
                let first = normalized[..start].chars().count();
                let last = first + entry.phrase.chars().count() - 1;
                let range = document.create_range()?;
                range.set_start(&positions[first].0, positions[first].1)?;
                range.set_end(&positions[last].0, positions[last].2)?;
                glosses.push(Gloss { example, range });
            }
        }
    }
    Ok(glosses)
}

// Browser event types are fixed by the listener. Cross-frame instanceof checks reject them.
fn bind_book(app: &Reader, document: &Document) {
    let handle = app.clone();
    app.borrow_mut().book_listeners.push(EventListener::new(
        document,
        "pointermove",
        move |event| {
            let event = event.unchecked_ref::<PointerEvent>();
            if event.pointer_type() == "touch" {
                return;
            }
            let target = hit_test(
                &handle.borrow(),
                event.client_x() as f64,
                event.client_y() as f64,
            );
            hover(&handle, target);
        },
    ));
    let handle = app.clone();
    app.borrow_mut().book_listeners.push(EventListener::new(
        document,
        "pointerdown",
        move |event| {
            let event = event.unchecked_ref::<PointerEvent>();
            handle.borrow_mut().touch_start = Some((event.client_x(), event.client_y()));
            if event.pointer_type() == "touch" {
                hide(&handle);
            }
        },
    ));
    let handle = app.clone();
    app.borrow_mut()
        .book_listeners
        .push(EventListener::new(document, "pointerup", move |event| {
            let event = event.unchecked_ref::<PointerEvent>();
            if event.pointer_type() != "touch" {
                return;
            }
            let start = handle.borrow_mut().touch_start.take();
            if start.is_some_and(|(x, y)| {
                (x - event.client_x()).abs() < 10 && (y - event.client_y()).abs() < 10
            }) {
                let target = hit_test(
                    &handle.borrow(),
                    event.client_x() as f64,
                    event.client_y() as f64,
                );
                if let Some(target) = target {
                    show(&handle, target);
                }
            }
        }));
    let handle = app.clone();
    app.borrow_mut()
        .book_listeners
        .push(EventListener::new_with_options(
            document,
            "keydown",
            EventListenerOptions::enable_prevent_default(),
            move |event| {
                keyboard(&handle, event.unchecked_ref::<KeyboardEvent>());
            },
        ));
    let handle = app.clone();
    app.borrow_mut()
        .book_listeners
        .push(EventListener::new(document, "scroll", move |_| {
            if !handle.borrow().keyboard_scroll {
                hide(&handle);
            }
            let callback = handle.clone();
            handle.borrow_mut().save = Some(Timeout::new(160, move || update_position(&callback)));
        }));
    let handle = app.clone();
    app.borrow_mut()
        .book_listeners
        .push(EventListener::new_with_options(
            document,
            "click",
            EventListenerOptions::enable_prevent_default(),
            move |event| {
                let anchor = event
                    .target()
                    .map(|t| t.unchecked_into::<Element>())
                    .and_then(|e| e.closest("a").ok().flatten());
                if let Some(anchor) = anchor {
                    event.prevent_default();
                    if let Some(reference) = anchor.get_attribute("data-book-href") {
                        let location = resolve(&handle.borrow().path, &reference);
                        if let Ok(location) = location
                            && let Err(error) = navigate(&handle, location)
                        {
                            report(error);
                        }
                    } else if let Some(url) = anchor.get_attribute("data-external-href") {
                        let _ = window().open_with_url_and_target_and_features(
                            &url,
                            "_blank",
                            "noopener,noreferrer",
                        );
                    }
                }
            },
        ));
}

fn keyboard(app: &Reader, event: &KeyboardEvent) {
    if event.key() == "Escape" {
        hide(app);
    }
    if !event.alt_key() || !["ArrowDown", "ArrowUp"].contains(&event.key().as_str()) {
        return;
    }
    if app
        .borrow()
        .document
        .query_selector("dialog[open]")
        .ok()
        .flatten()
        .is_some()
    {
        return;
    }
    event.prevent_default();
    hide(app);
    let mut state = app.borrow_mut();
    let length = state.glosses.len();
    if length == 0 {
        return;
    }
    let index = match (state.keyboard_cursor, event.key().as_str()) {
        (Some(i), "ArrowDown") => (i + 1) % length,
        (Some(i), _) => (i + length - 1) % length,
        (None, _) => 0,
    };
    state.keyboard_cursor = Some(index);
    let rect = state.glosses[index].range.get_bounding_client_rect();
    if let Some(window) = state.frame.content_window() {
        let height = state.frame.client_height() as f64;
        if rect.top() < 30.0 || rect.bottom() > height - 40.0 {
            state.keyboard_scroll = true;
            window.scroll_to_with_x_and_y(
                0.0,
                window.scroll_y().unwrap_or(0.0) + rect.top() - height / 3.0,
            );
        }
    }
    let callback = app.clone();
    state.keyboard_help = Some(Timeout::new(40, move || {
        callback.borrow_mut().keyboard_scroll = false;
        show(&callback, index);
    }));
}

fn hit_test(state: &App, x: f64, y: f64) -> Option<usize> {
    // ponytail: scan 28 fixed sample ranges; use caret hit-testing for full-book assistance.
    state.glosses.iter().position(|gloss| {
        gloss.range.get_client_rects().is_some_and(|rects| {
            (0..rects.length()).any(|i| {
                rects.item(i).is_some_and(|r| {
                    x >= r.left() && x <= r.right() && y >= r.top() && y <= r.bottom()
                })
            })
        })
    })
}

fn hide(app: &Reader) {
    let mut state = app.borrow_mut();
    state.keyboard_help = None;
    state.keyboard_scroll = false;
    state.dwell = None;
    state.dismissal = None;
    state.active = None;
    state.pending = None;
    html(&state.document, "meaning").set_hidden(true);
    element(&state.document, "source-mark").set_inner_html("");
}

fn schedule_dismissal(app: &Reader) {
    let mut state = app.borrow_mut();
    state.dwell = None;
    state.pending = None;
    if state.dismissal.is_some() || state.active.is_none() {
        return;
    }
    let handle = app.clone();
    state.dismissal = Some(Timeout::new(180, move || hide(&handle)));
}

fn hover(app: &Reader, target: Option<usize>) {
    if let Some(target) = target {
        let mut state = app.borrow_mut();
        state.dismissal = None;
        if state.active == Some(target) || state.pending == Some(target) {
            return;
        }
        drop(state);
        hide(app);
        let handle = app.clone();
        let mut state = app.borrow_mut();
        state.pending = Some(target);
        state.dwell = Some(Timeout::new(380, move || {
            if handle.borrow().pending == Some(target) {
                show(&handle, target);
            }
        }));
    } else {
        schedule_dismissal(app);
    }
}

fn show(app: &Reader, index: usize) {
    let mut state = app.borrow_mut();
    if index >= state.glosses.len() {
        return;
    }
    state.pending = None;
    state.dismissal = None;
    state.active = Some(index);
    let gloss = &state.glosses[index];
    let example = &EXAMPLES[gloss.example];
    let frame = state.frame.get_bounding_client_rect();
    let source = gloss.range.get_bounding_client_rect();
    let tooltip = html(&state.document, "meaning");
    element(&state.document, "meaning-source").set_text_content(Some(example.phrase));
    element(&state.document, "meaning-text").set_text_content(Some(example.meaning));
    tooltip.set_hidden(false);
    let width = window()
        .inner_width()
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(800.0);
    let top_limit = frame.top() + 8.0;
    let bottom_limit = frame.bottom() - 8.0;
    let box_width = tooltip.offset_width() as f64;
    let box_height = tooltip.offset_height() as f64;
    let body = state
        .frame
        .content_document()
        .and_then(|d| d.body())
        .map(|b| b.get_bounding_client_rect());
    let margin = body.as_ref().and_then(|body| {
        let right = frame.left() + body.right() + 24.0;
        let left = frame.left() + body.left() - box_width - 24.0;
        let prefer_left = source.left() + source.width() / 2.0 < body.left() + body.width() / 2.0;
        if prefer_left && left >= 12.0 {
            Some(left)
        } else if right + box_width <= width - 12.0 {
            Some(right)
        } else if left >= 12.0 {
            Some(left)
        } else {
            None
        }
    });
    let (left, top) = if let Some(left) = margin {
        (
            left,
            (frame.top() + source.top() - 8.0)
                .clamp(top_limit, (bottom_limit - box_height).max(top_limit)),
        )
    } else {
        let left = (frame.left() + source.left()).clamp(12.0, (width - box_width - 12.0).max(12.0));
        let below = frame.top() + source.bottom() + 10.0;
        let top = if below + box_height <= bottom_limit {
            below
        } else {
            (frame.top() + source.top() - box_height - 10.0).max(top_limit)
        };
        (left, top)
    };
    let _ = tooltip.style().set_property("left", &format!("{left}px"));
    let _ = tooltip.style().set_property("top", &format!("{top}px"));
    let marks = element(&state.document, "source-mark");
    marks.set_inner_html("");
    if let Some(rects) = gloss.range.get_client_rects() {
        for i in 0..rects.length() {
            if let Some(rect) = rects.item(i)
                && let Ok(mark) = state.document.create_element("div")
            {
                let _ = mark.set_attribute(
                    "style",
                    &format!(
                        "left:{}px;top:{}px;width:{}px;height:{}px",
                        frame.left() + rect.left(),
                        frame.top() + rect.top(),
                        rect.width(),
                        rect.height()
                    ),
                );
                let _ = marks.append_child(&mark);
            }
        }
    }
}
