use std::{borrow::Cow, io, ops::Range};

use serde::Serialize;
use tree_sitter::{Node, Parser};
use tree_sitter_language::LanguageFn;

unsafe extern "C" {
    fn tree_sitter_maki() -> *const ();
}

#[derive(Debug, Serialize)]
pub struct Document {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<DocumentTitle>,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Serialize)]
pub struct DocumentTitle {
    pub text: String,
    pub span: Range<usize>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Block {
    Heading {
        level: usize,
        text: String,
        span: Range<usize>,
    },
    Paragraph {
        text: String,
        span: Range<usize>,
    },
}

pub fn parse(source: &str) -> io::Result<Document> {
    let mut parser = Parser::new();
    // The build script links the language function emitted by Tree-sitter.
    let language = unsafe { LanguageFn::from_raw(tree_sitter_maki) };
    parser
        .set_language(&language.into())
        .map_err(io::Error::other)?;

    // The lexer skips a leading BOM and excludes NUL from its text tokens.
    // Substitute equally wide text characters and extract from the original.
    let mut input = if source.as_bytes().contains(&0) {
        Cow::Owned(source.replace('\0', "\u{1}"))
    } else {
        Cow::Borrowed(source)
    };
    if source.starts_with('\u{feff}') {
        input
            .to_mut()
            .replace_range(..'\u{feff}'.len_utf8(), "\u{fffd}");
    }
    let tree = parser
        .parse(input.as_bytes(), None)
        .ok_or_else(|| io::Error::other("Tree-sitter did not return a syntax tree"))?;
    let root = tree.root_node();
    if root.has_error() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "could not parse the Maki document",
        ));
    }

    let mut document = Document {
        title: None,
        blocks: Vec::new(),
    };
    collect_nodes(source, root, &mut document);
    Ok(document)
}

fn collect_nodes(source: &str, container: Node<'_>, document: &mut Document) {
    let mut cursor = container.walk();
    for node in container.named_children(&mut cursor) {
        match node.kind() {
            "document_title" => {
                let (_, text, span) = heading_parts(source, node);
                document.title = Some(DocumentTitle { text, span });
            }
            "section" => collect_nodes(source, node, document),
            "heading" => {
                let (marker_len, text, span) = heading_parts(source, node);
                document.blocks.push(Block::Heading {
                    level: marker_len - 1,
                    text,
                    span,
                });
            }
            "paragraph" => document.blocks.push(paragraph(source, node)),
            _ => unreachable!("unexpected document node: {}", node.kind()),
        }
    }
}

fn heading_parts(source: &str, node: Node<'_>) -> (usize, String, Range<usize>) {
    let span = line_span(source, node);
    let (marker, text) = source[span.clone()]
        .split_once(' ')
        .expect("a heading includes a space after its marker");
    (marker.len(), text.trim().to_owned(), span)
}

fn paragraph(source: &str, node: Node<'_>) -> Block {
    let mut cursor = node.walk();
    let mut text = String::new();
    let mut span = node.start_byte()..node.start_byte();

    for line in node.named_children(&mut cursor) {
        if !text.is_empty() {
            text.push('\n');
        }
        let range = line_span(source, line);
        let start = match line.kind() {
            "escaped_heading" => range.start + 1,
            _ => range.start,
        };
        text.push_str(&source[start..range.end]);
        span.end = range.end;
    }

    Block::Paragraph { text, span }
}

fn line_span(source: &str, node: Node<'_>) -> Range<usize> {
    let mut span = node.byte_range();
    if source[span.clone()].ends_with('\r') && source.as_bytes().get(span.end) == Some(&b'\n') {
        span.end -= 1;
    }
    span
}

#[cfg(test)]
mod tests {
    use super::{Block, parse};

    #[test]
    fn tracks_utf8_spans_across_crlf_and_escaped_prefixes() {
        let source = "\u{3000}\r\n= 제목\r\n《문단》\r\n\\= 그대로\r\n\r\n======= 끝";
        let document = parse(source).expect("parse example");
        let title = document.title.expect("document title");
        let [
            Block::Paragraph {
                text,
                span: paragraph_span,
            },
            Block::Heading { level: 6, .. },
        ] = document.blocks.as_slice()
        else {
            panic!("unexpected blocks: {:?}", document.blocks);
        };

        assert_eq!(title.text, "제목");
        assert_eq!(&source[title.span], "= 제목");
        assert_eq!(text, "《문단》\n= 그대로");
        assert_eq!(&source[paragraph_span.clone()], "《문단》\r\n\\= 그대로");
    }

    #[test]
    fn keeps_bom_and_nul_as_text_and_accepts_unicode_blank_lines() {
        let source = "\u{feff}= 문단\0\r\n\u{3000}\r\n= \u{3000}\r\n== 제목\0";
        let document = parse(source).expect("parse example");
        assert!(document.title.is_none());
        let [
            Block::Paragraph { text: first, .. },
            Block::Paragraph { text: second, .. },
            Block::Heading {
                level: 1,
                text: heading,
                ..
            },
        ] = document.blocks.as_slice()
        else {
            panic!("unexpected blocks: {:?}", document.blocks);
        };

        assert_eq!(first, "\u{feff}= 문단\0");
        assert_eq!(second, "= \u{3000}");
        assert_eq!(heading, "제목\0");
    }
}
