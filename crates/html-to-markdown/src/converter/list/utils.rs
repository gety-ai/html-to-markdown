//! Utility functions for list processing.
//!
//! Contains helper functions for loose list detection, indentation calculation,
//! list spacing, and list child processing.

use crate::converter::main_helpers::{tag_name_eq, trim_trailing_whitespace};
use crate::options::{ConversionOptions, ListIndentType};
use tl;

type Context = crate::converter::Context;
type DomContext = crate::converter::DomContext;

/// Calculate indentation level for list item continuations.
///
/// Returns the number of 4-space indent groups needed for list continuations.
///
/// List continuations (block elements inside list items) need special indentation:
/// - Base indentation: (depth - 1) groups (for the nesting level)
/// - Content indentation: depth groups (for the list item content)
/// - Combined formula: (2 * depth - 1) groups of 4 spaces each
///
/// # Examples
///
/// ```text
/// * Item 1           (depth=0, no continuation)
/// * Item 2           (depth=0)
///     Continuation   (depth=0: 0 groups = 0 spaces)
///
/// * Level 1          (depth=0)
///     + Level 2      (depth=1)
///             Cont   (depth=1: (2*1-1) = 1 group = 4 spaces, total 12 with bullet indent)
/// ```
pub const fn calculate_list_continuation_indent(depth: usize) -> usize {
    if depth > 0 { 2 * depth - 1 } else { 0 }
}

/// Check if a list (ul or ol) is "loose".
///
/// A loose list is one where any list item contains block-level elements
/// like paragraphs (<p>). In loose lists, all items should have blank line
/// separation (ending with \n\n) regardless of their own content.
///
/// # Examples
///
/// ```html
/// <!-- Loose list (has <p> in an item) -->
/// <ul>
///   <li><p>Item 1</p></li>
///   <li>Item 2</li>  <!-- Also gets \n\n ending -->
/// </ul>
///
/// <!-- Tight list (no block elements) -->
/// <ul>
///   <li>Item 1</li>
///   <li>Item 2</li>
/// </ul>
/// ```
pub fn is_loose_list(node_handle: tl::NodeHandle, parser: &tl::Parser, dom_ctx: &DomContext) -> bool {
    if let Some(tl::Node::Tag(tag)) = node_handle.get(parser) {
        let children = tag.children();
        {
            for child_handle in children.top().iter() {
                let is_li = dom_ctx.tag_info(child_handle.get_inner(), parser).map_or_else(
                    || {
                        matches!(
                            child_handle.get(parser),
                            Some(tl::Node::Tag(child_tag))
                                if tag_name_eq(child_tag.name().as_utf8_str(), "li")
                        )
                    },
                    |info| info.name == "li",
                );
                if !is_li {
                    continue;
                }

                if let Some(tl::Node::Tag(child_tag)) = child_handle.get(parser) {
                    let li_children = child_tag.children();
                    for li_child_handle in li_children.top().iter() {
                        let is_p = dom_ctx.tag_info(li_child_handle.get_inner(), parser).map_or_else(
                            || {
                                matches!(
                                    li_child_handle.get(parser),
                                    Some(tl::Node::Tag(li_child_tag))
                                        if tag_name_eq(li_child_tag.name().as_utf8_str(), "p")
                                )
                            },
                            |info| info.name == "p",
                        );
                        if is_p {
                            return true;
                        }
                    }
                }
            }
        }
    }
    false
}

/// Add list continuation indentation to output.
///
/// Used when block elements (like <p> or <div>) appear inside list items.
/// Adds appropriate line separation and indentation to continue the list item.
///
/// # Arguments
///
/// * `output` - The output string to append to
/// * `list_depth` - Current list nesting depth
/// * `blank_line` - If true, adds blank line separation (\n\n); if false, single newline (\n)
///
/// # Examples
///
/// ```text
/// Paragraph continuation (blank_line = true):
///   * First para
///
///       Second para  (blank line + indentation)
///
/// Div continuation (blank_line = false):
///   * First div
///       Second div   (single newline + indentation)
/// ```
pub fn add_list_continuation_indent(
    output: &mut String,
    list_depth: usize,
    blank_line: bool,
    options: &ConversionOptions,
) {
    trim_trailing_whitespace(output);

    if blank_line {
        if !output.ends_with("\n\n") {
            if output.ends_with('\n') {
                output.push('\n');
            } else {
                output.push_str("\n\n");
            }
        }
    } else if !output.ends_with('\n') {
        output.push('\n');
    }

    let indent_level = calculate_list_continuation_indent(list_depth);
    let indent_char = match options.list_indent_type {
        ListIndentType::Tabs => "\t",
        ListIndentType::Spaces => {
            for _ in 0..options.list_indent_width {
                output.push(' ');
            }
            return;
        }
    };
    for _ in 0..indent_level {
        output.push_str(indent_char);
    }
}

/// Indentation that keeps a block inside the list item at `list_depth`.
///
/// A list marker sits at `(list_depth - 1)` indent widths and its content starts 2 to 4
/// columns later (`- `, `1. `, `10. `). Four columns past the marker is enough to stay in
/// the item, and never 4 or more past its content, which Markdown reads as a code block.
pub fn item_content_indent(list_depth: usize, options: &ConversionOptions) -> String {
    if list_depth == 0 {
        return String::new();
    }
    let marker_width = match options.list_indent_type {
        ListIndentType::Tabs => 4,
        ListIndentType::Spaces => options.list_indent_width,
    };
    " ".repeat((list_depth - 1) * marker_width + 4)
}

/// Whether a fence indented by [`item_content_indent`] would be read as a fence at the end of
/// `output`, inside a list item.
///
/// Some content of an item is written at the left margin or with less indentation than its
/// marker needs, and ends the list. Some elements render into a buffer of their own, where the
/// marker is out of reach. The indented fence would then be code itself.
///
/// Reads the lines since the last outermost marker the way Markdown does, keeping the content
/// columns of the items that are still open.
pub fn is_list_item_open(output: &str, list_depth: usize, options: &ConversionOptions) -> bool {
    let output = output.trim_end();
    // ~keep Start at a marker that begins a block. Right below text it may be text itself.
    let is_start = |&pos: &usize| {
        let first_line = output[pos..].lines().next().unwrap_or_default();
        (pos == 0 || output[..pos].ends_with("\n\n")) && list_marker(first_line, options).is_some()
    };
    let Some(start) = output
        .rmatch_indices('\n')
        .map(|(pos, _)| pos + 1)
        .chain(std::iter::once(0))
        .find(is_start)
    else {
        return false;
    };

    let mut items: Vec<usize> = Vec::new();
    let mut fence = None;
    let mut previous = LineKind::Blank;
    let mut lines = output[start..].lines().peekable();
    while let Some(line) = lines.next() {
        let mut text = line.trim_start();
        if text.is_empty() {
            // ~keep An item may not start with a blank line after its marker line.
            if previous == LineKind::EmptyMarker {
                items.pop();
            }
            previous = LineKind::Blank;
            continue;
        }
        let mut column: usize = line[..line.len() - text.len()]
            .chars()
            .map(|c| if c == '\t' { 4 } else { 1 })
            .sum();
        let open_items = items.iter().take_while(|&&content| content <= column).count();

        if let Some(marker) = fence {
            if open_items == items.len() {
                if text.starts_with(marker) {
                    fence = None;
                }
                previous = LineKind::Block;
                continue;
            }
            fence = None;
        }

        let mut kind = LineKind::of(text);
        let mut marker = list_marker(text, options);
        let item_ended = open_items < items.len();
        if item_ended {
            if previous == LineKind::Paragraph && kind == LineKind::Paragraph && marker.is_none() {
                continue;
            }
            items.truncate(open_items);
        }
        // ~keep Four columns past the content is code, or more of the paragraph above it.
        let is_indented = column - items.last().copied().unwrap_or(0) >= 4;
        if previous == LineKind::Paragraph && !item_ended {
            // ~keep Only a non-empty item, numbered 1 if at all, can interrupt a paragraph. The
            // ~keep last line is exempt: the code block puts a blank line above an empty marker.
            marker = marker.filter(|marker| {
                if marker.is_empty {
                    lines.peek().is_none()
                } else {
                    marker.can_interrupt
                }
            });
            if is_indented {
                kind = LineKind::Paragraph;
            }
        } else if is_indented {
            kind = LineKind::Block;
        } else if previous == LineKind::Table && !item_ended && kind == LineKind::Paragraph {
            kind = LineKind::Table;
        }

        while let Some(found) = marker {
            if column - items.last().copied().unwrap_or(0) >= 4 {
                break;
            }
            column += found.width;
            items.push(column);
            if found.is_empty {
                kind = LineKind::EmptyMarker;
                break;
            }
            text = &text[found.width..];
            // ~keep More than four spaces after a marker make the rest of the line code.
            kind = if text.starts_with(' ') {
                LineKind::Block
            } else {
                LineKind::of(text)
            };
            marker = list_marker(text, options);
        }
        if text.starts_with("```") {
            fence = Some("```");
        } else if text.starts_with("~~~") {
            fence = Some("~~~");
        }
        previous = kind;
    }

    let indent = item_content_indent(list_depth, options).len();
    items
        .iter()
        .rfind(|&&content| content <= indent)
        .is_some_and(|content| indent - content < 4)
}

/// What a line is to the lines after it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum LineKind {
    Blank,
    /// Text that the next line continues, wherever that line starts.
    Paragraph,
    Table,
    /// A list marker with nothing after it.
    EmptyMarker,
    Block,
}

impl LineKind {
    fn of(text: &str) -> Self {
        if text.starts_with('|') {
            Self::Table
        } else if ["#", ">", "```", "~~~", "---"]
            .iter()
            .any(|start| text.starts_with(start))
        {
            Self::Block
        } else {
            Self::Paragraph
        }
    }
}

struct ListMarker {
    /// Columns from the marker to the content after it.
    width: usize,
    is_empty: bool,
    can_interrupt: bool,
}

/// The list marker a line without indentation starts with.
fn list_marker(line: &str, options: &ConversionOptions) -> Option<ListMarker> {
    let marker = line.split(' ').next().unwrap_or_default();
    let can_interrupt = if let Some(number) = marker.strip_suffix('.') {
        if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        number == "1"
    } else {
        let mut chars = marker.chars();
        if !matches!((chars.next(), chars.next()), (Some(c), None) if c == '*' || options.bullets.contains(c)) {
            return None;
        }
        true
    };
    let rest = &line[marker.len()..];
    let spaces = rest.len() - rest.trim_start_matches(' ').len();
    Some(ListMarker {
        width: marker.len() + if spaces > 4 { 1 } else { spaces.max(1) },
        is_empty: rest.trim().is_empty(),
        can_interrupt,
    })
}

/// Check if the last line of the output holds nothing but a list marker, so the next block
/// is the first content of its list item.
pub fn ends_with_bare_list_marker(output: &str, options: &ConversionOptions) -> bool {
    let line = output[output.rfind('\n').map_or(0, |pos| pos + 1)..].trim();
    list_marker(line, options).is_some_and(|marker| marker.is_empty)
}

/// Calculate the indentation string for list continuations based on depth and options.
pub fn continuation_indent_string(list_depth: usize, options: &ConversionOptions) -> Option<String> {
    let indent_level = calculate_list_continuation_indent(list_depth);
    if indent_level == 0 {
        return None;
    }

    let mut indent = String::new();
    match options.list_indent_type {
        ListIndentType::Tabs => {
            for _ in 0..indent_level {
                indent.push('\t');
            }
        }
        ListIndentType::Spaces => {
            for _ in 0..(options.list_indent_width * indent_level) {
                indent.push(' ');
            }
        }
    }
    Some(indent)
}

/// Add appropriate leading separator before a list.
///
/// Lists need different separators depending on context:
/// - In table cells: <br> tag if there's already content
/// - Outside lists: blank line (\n\n) if needed
/// - Inside list items: blank line before nested list
pub fn add_list_leading_separator(output: &mut String, ctx: &Context) {
    if ctx.in_table_cell {
        let is_table_continuation =
            !output.is_empty() && !output.ends_with('|') && !output.ends_with(' ') && !output.ends_with("<br>");
        if is_table_continuation {
            output.push_str("<br>");
        }
        return;
    }

    if !output.is_empty() && !ctx.in_list {
        let needs_newline =
            !output.ends_with("\n\n") && !output.ends_with("* ") && !output.ends_with("- ") && !output.ends_with(". ");
        if needs_newline {
            output.push_str("\n\n");
        }
        return;
    }

    if ctx.in_list_item && !output.is_empty() {
        let needs_newline =
            !output.ends_with('\n') && !output.ends_with("* ") && !output.ends_with("- ") && !output.ends_with(". ");
        if needs_newline {
            trim_trailing_whitespace(output);
            output.push('\n');
        }
    }
}

/// Add appropriate trailing separator after a nested list.
///
/// Nested lists inside list items need trailing newlines to separate
/// from following content. In loose lists, use blank line (\n\n). In tight lists, single newline (\n).
pub fn add_nested_list_trailing_separator(output: &mut String, ctx: &Context) {
    if !ctx.in_list_item {
        return;
    }

    if ctx.loose_list {
        if !output.ends_with("\n\n") {
            if !output.ends_with('\n') {
                output.push('\n');
            }
            output.push('\n');
        }
    } else if !output.ends_with('\n') {
        output.push('\n');
    }
}

/// Calculate the nesting depth for a list.
///
/// If we're in a list but NOT in a list item, this is incorrectly nested HTML
/// and we need to increment the depth. If in a list item, the depth was already
/// incremented by the <li> element.
pub const fn calculate_list_nesting_depth(ctx: &Context) -> usize {
    if ctx.in_list && !ctx.in_list_item {
        ctx.list_depth + 1
    } else {
        ctx.list_depth
    }
}

/// Check if a node is a list item element.
pub fn is_list_item(node_handle: tl::NodeHandle, parser: &tl::Parser, dom_ctx: &DomContext) -> bool {
    if let Some(info) = dom_ctx.tag_info(node_handle.get_inner(), parser) {
        return info.name == "li";
    }
    matches!(
        node_handle.get(parser),
        Some(tl::Node::Tag(tag)) if tag_name_eq(tag.name().as_utf8_str(), "li")
    )
}

/// Process a list's children, tracking which items had block elements.
///
/// This is used to determine proper spacing between list items.
/// Returns true if the last processed item had block children.
#[allow(clippy::too_many_arguments)]
pub fn process_list_children(
    node_handle: tl::NodeHandle,
    parser: &tl::Parser,
    output: &mut String,
    options: &ConversionOptions,
    ctx: &Context,
    depth: usize,
    is_ordered: bool,
    is_loose: bool,
    nested_depth: usize,
    start_counter: usize,
    dom_ctx: &DomContext,
) {
    let mut counter = start_counter;

    if let Some(tl::Node::Tag(tag)) = node_handle.get(parser) {
        let children = tag.children();
        {
            // ~keep Build the per-list context once; only `list_counter` varies
            // ~keep per iteration, so mutate that field in place instead of
            // ~keep cloning ctx for every <li>.  Tier-2 hot-spot pass III.
            let mut list_ctx = Context {
                in_ordered_list: is_ordered,
                list_counter: if is_ordered { counter } else { 0 },
                in_list: true,
                list_depth: nested_depth,
                ul_depth: if is_ordered { ctx.ul_depth } else { ctx.ul_depth + 1 },
                loose_list: is_loose,
                prev_item_had_blocks: false,
                ..ctx.clone()
            };

            for child_handle in children.top().iter() {
                if let Some(tl::Node::Raw(bytes)) = child_handle.get(parser) {
                    if bytes.as_utf8_str().trim().is_empty() {
                        continue;
                    }
                }

                if is_ordered {
                    list_ctx.list_counter = counter;
                }

                use crate::converter::walk_node;
                walk_node(child_handle, parser, output, options, &list_ctx, depth, dom_ctx);

                if is_ordered && is_list_item(*child_handle, parser, dom_ctx) {
                    counter += 1;
                }
            }
        }
    }
}
