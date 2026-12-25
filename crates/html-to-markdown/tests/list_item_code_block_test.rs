//! Code blocks and the paragraphs around them must stay inside their list item.
//!
//! A code block at the left margin ends the list, and Markdown then reads the
//! indented rest of the item as code.

use html_to_markdown_rs::{CodeBlockStyle, ConversionOptions, convert};

fn convert_with(html: &str, options: ConversionOptions) -> String {
    let options = ConversionOptions {
        extract_metadata: false,
        ..options
    };
    convert(html, Some(options)).unwrap().content.unwrap_or_default()
}

fn markdown(html: &str) -> String {
    convert_with(html, ConversionOptions::default())
}

#[test]
fn paragraph_after_code_block_stays_in_the_item() {
    assert_eq!(
        markdown("<ul><li><p>Item text</p><pre>code</pre><p>after</p></li></ul>"),
        "- Item text\n\n    ```\n    code\n    ```\n\n    after\n"
    );
}

#[test]
fn ordered_list_continues_after_a_code_block() {
    assert_eq!(
        markdown("<ol><li>one<pre>x</pre><p>after</p></li><li>two</li></ol>"),
        "1. one\n\n    ```\n    x\n    ```\n\n    after\n\n2. two\n"
    );
}

#[test]
fn blank_lines_in_code_do_not_change_its_indentation() {
    assert_eq!(
        markdown("<ul><li>a<pre>one\n\n  two</pre></li></ul>"),
        "- a\n\n    ```\n    one\n\n      two\n    ```\n"
    );
}

#[test]
fn nested_item_indents_blocks_to_its_own_content() {
    assert_eq!(
        markdown("<ul><li>outer<ul><li><p>a</p><p>b</p><pre>x</pre><p>c</p></li></ul></li></ul>"),
        "- outer\n  * a\n\n      b\n\n      ```\n      x\n      ```\n\n      c\n"
    );
}

#[test]
fn paragraphs_in_a_third_level_item_are_not_over_indented() {
    assert_eq!(
        markdown("<ul><li>a<ul><li>b<ul><li><p>c</p><p>d</p></li></ul></li></ul></li></ul>"),
        "- a\n  * b\n    + c\n\n        d\n"
    );
}

#[test]
fn code_block_can_open_an_item() {
    // The marker line may not be followed by a blank line, or the item ends there.
    assert_eq!(
        markdown("<ul><li><pre>x</pre><p>after</p></li></ul>"),
        "-\n    ```\n    x\n    ```\n\n    after\n"
    );
    // An item with an empty first line cannot interrupt the paragraph above it.
    assert_eq!(
        markdown("<ul><li>outer<ul><li><pre>x</pre></li></ul></li></ul>"),
        "- outer\n\n  *\n      ```\n      x\n      ```\n"
    );
}

#[test]
fn enclosing_div_does_not_add_to_the_indentation() {
    assert_eq!(
        markdown("<ul><li><p>a</p><div><pre>x</pre></div><div><p>after</p></div></li></ul>"),
        "- a\n\n    ```\n    x\n    ```\n\n    after\n"
    );
}

#[test]
fn other_code_block_styles_are_indented_too() {
    let html = "<ul><li>a<pre>x</pre><p>after</p></li></ul>";
    let with_style = |code_block_style| {
        convert_with(
            html,
            ConversionOptions {
                code_block_style,
                ..ConversionOptions::default()
            },
        )
    };
    assert_eq!(
        with_style(CodeBlockStyle::Tildes),
        "- a\n\n    ~~~\n    x\n    ~~~\n\n    after\n"
    );
    assert_eq!(with_style(CodeBlockStyle::Indented), "- a\n\n        x\n\n    after\n");
}

#[test]
fn code_block_outside_a_list_is_unchanged() {
    assert_eq!(
        markdown("<p>a</p><pre>x\n\ny</pre><p>b</p>"),
        "a\n\n```\nx\n\ny\n```\n\nb\n"
    );
}

#[test]
fn fences_stay_paired_in_elements_rendered_on_their_own() {
    assert_eq!(
        markdown("<ul><li>a<figure><pre>x</pre></figure></li><li>b</li></ul>"),
        "- a\n\n```\nx\n```\n\n- b\n"
    );
    let definition = markdown("<ul><li>a<dl><dt>t</dt><dd><pre>x</pre></dd></dl></li></ul><p>body</p>");
    assert!(definition.contains("\n```\nx\n```\n"), "{definition}");
}

#[test]
fn code_block_after_the_list_has_ended_is_not_indented() {
    // Bare text after the first block is written at the left margin and ends the list.
    assert_eq!(
        markdown("<ul><li>Run:<pre>x</pre>Then run:<pre>y</pre></li></ul>"),
        "- Run:\n\n    ```\n    x\n    ```\n\nThen run:\n\n```\ny\n```\n"
    );
    for block in ["<h3>t</h3>", "<blockquote>q</blockquote>"] {
        let output = markdown(&format!("<ul><li><p>a</p>{block}<pre>y</pre></li></ul>"));
        assert!(output.contains("\n```\ny\n```\n"), "{output}");
    }
}

#[test]
fn code_block_after_a_wrapped_paragraph_is_indented() {
    assert_eq!(
        markdown("<ul><li><p>one\ntwo</p><pre>x</pre></li></ul>"),
        "- one\ntwo\n\n    ```\n    x\n    ```\n"
    );
}

#[test]
fn code_block_is_not_indented_when_the_marker_is_too_wide() {
    let html = |start| format!("<ol start=\"{start}\"><li>a<pre>x</pre></li></ol>");
    assert_eq!(markdown(&html(99)), "99. a\n\n    ```\n    x\n    ```\n");
    assert_eq!(markdown(&html(100)), "100. a\n\n```\nx\n```\n");
}

#[test]
fn code_block_follows_the_state_of_the_items_around_it() {
    // The nested ordered marker needs more room than the outer item gives, so it ends that item.
    assert_eq!(
        markdown("<ol><li>a<ol><li>b</li></ol><pre>x</pre></li></ol>"),
        "1. a\n  1. b\n\n```\nx\n```\n"
    );
    // The blockquote ended both lists, so the nested item is not a list item any more.
    let output = markdown(
        "<ul><li>a<ul><li><p>b</p><blockquote>q</blockquote><ul><li>c<pre>x</pre></li></ul></li></ul></li></ul>",
    );
    assert!(output.contains("\n```\nx\n```\n"), "{output}");
}

#[test]
fn ordered_and_unordered_lists_can_be_mixed() {
    assert_eq!(
        markdown("<ol><li>a<ul><li>b<ol><li>c<pre>x</pre><p>after</p></li></ol></li></ul></li></ol>"),
        "1. a\n  - b\n    1. c\n\n        ```\n        x\n        ```\n\n        after\n"
    );
}

#[test]
fn code_block_is_not_indented_after_text_that_misses_the_content_column() {
    // Text in a <div> is indented by two columns, one short of the content of `1. `.
    assert_eq!(
        markdown("<ol><li><p>a</p><div>text</div><pre>y</pre></li></ol>"),
        "1. a\n\n  text\n\n```\ny\n```\n"
    );
    assert_eq!(
        markdown("<ul><li><p>a</p><div>text</div><pre>y</pre></li></ul>"),
        "- a\n\n  text\n\n    ```\n    y\n    ```\n"
    );
    // The content of an item that starts with a list begins after the spaces before that list.
    let output = markdown("<ol><li><ul><li>b</li></ul><pre>y</pre></li></ol>");
    assert!(output.contains("\n```\ny\n```\n"), "{output}");
}

#[test]
fn code_block_is_not_indented_when_the_marker_is_read_as_text() {
    // Right below a paragraph `2.` does not start a list.
    let output = markdown("<ol><li><details><summary>s</summary>t</details>bare</li><li>b<pre>x</pre></li></ol>");
    assert!(output.contains("bare\n2. b\n\n```\nx\n```\n"), "{output}");
}

#[test]
fn div_can_open_a_third_level_item() {
    assert_eq!(
        markdown("<ul><li>a<ul><li>b<ul><li><div><pre>x</pre></div></li></ul></li></ul></li></ul>"),
        "- a\n  * b\n\n    +\n        ```\n        x\n        ```\n"
    );
}
