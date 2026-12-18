use std::{collections::HashMap, error::Error};

use lsp_server::{Connection, ErrorCode, Message, Notification, Request, Response};
use lsp_types::{
    DidChangeTextDocumentParams, DidCloseTextDocumentParams, DidOpenTextDocumentParams,
    DocumentSymbol, DocumentSymbolParams, DocumentSymbolResponse, InitializeParams, Location,
    OneOf, Position, Range, ServerCapabilities, SymbolInformation, SymbolKind,
    TextDocumentSyncCapability, TextDocumentSyncKind, TextDocumentSyncOptions, Url,
    notification::{
        DidChangeTextDocument, DidCloseTextDocument, DidOpenTextDocument, Notification as _,
    },
    request::{DocumentSymbolRequest, Request as _},
};

use crate::parser::{self, Block};

pub fn run() -> Result<(), Box<dyn Error + Send + Sync>> {
    let capabilities = ServerCapabilities {
        text_document_sync: Some(TextDocumentSyncCapability::Options(
            TextDocumentSyncOptions {
                open_close: Some(true),
                change: Some(TextDocumentSyncKind::FULL),
                ..Default::default()
            },
        )),
        document_symbol_provider: Some(OneOf::Left(true)),
        ..Default::default()
    };

    let (connection, threads) = Connection::stdio();
    let init: InitializeParams =
        serde_json::from_value(connection.initialize(serde_json::to_value(capabilities)?)?)?;
    let hierarchical_symbols = init
        .capabilities
        .text_document
        .and_then(|document| document.document_symbol)
        .and_then(|symbol| symbol.hierarchical_document_symbol_support)
        .unwrap_or(false);

    let mut documents = HashMap::new();
    for message in &connection.receiver {
        match message {
            Message::Request(request) => {
                if connection.handle_shutdown(&request)? {
                    drop(connection);
                    threads.join()?;
                    return Ok(());
                }
                connection
                    .sender
                    .send(respond(request, &documents, hierarchical_symbols).into())?;
            }
            Message::Notification(notification) => {
                if notification.method == "exit" {
                    return Err("client exited without shutting down the language server".into());
                }
                if let Err(error) = update_documents(&mut documents, notification) {
                    eprintln!("maki lsp: invalid document notification: {error}");
                }
            }
            Message::Response(_) => {}
        }
    }
    Ok(())
}

fn update_documents(
    documents: &mut HashMap<Url, String>,
    notification: Notification,
) -> serde_json::Result<()> {
    match notification.method.as_str() {
        DidOpenTextDocument::METHOD => {
            let params: DidOpenTextDocumentParams = serde_json::from_value(notification.params)?;
            let document = params.text_document;
            documents.insert(document.uri, document.text);
        }
        DidChangeTextDocument::METHOD => {
            let params: DidChangeTextDocumentParams = serde_json::from_value(notification.params)?;
            if let Some(text) = documents.get_mut(&params.text_document.uri)
                && let Some(change) = params
                    .content_changes
                    .into_iter()
                    .rfind(|change| change.range.is_none())
            {
                *text = change.text;
            }
        }
        DidCloseTextDocument::METHOD => {
            let params: DidCloseTextDocumentParams = serde_json::from_value(notification.params)?;
            documents.remove(&params.text_document.uri);
        }
        _ => {}
    }
    Ok(())
}

fn respond(
    request: Request,
    documents: &HashMap<Url, String>,
    hierarchical_symbols: bool,
) -> Response {
    if request.method != DocumentSymbolRequest::METHOD {
        return Response::new_err(
            request.id,
            ErrorCode::MethodNotFound as i32,
            format!("unknown method: {}", request.method),
        );
    }

    let params: DocumentSymbolParams = match serde_json::from_value(request.params) {
        Ok(params) => params,
        Err(error) => {
            return Response::new_err(
                request.id,
                ErrorCode::InvalidParams as i32,
                error.to_string(),
            );
        }
    };
    let uri = params.text_document.uri;
    let Some(source) = documents.get(&uri) else {
        return Response::new_ok(request.id, serde_json::Value::Null);
    };
    match document_symbols(source, uri, hierarchical_symbols) {
        Ok(symbols) => Response::new_ok(request.id, symbols),
        Err(error) => Response::new_err(
            request.id,
            ErrorCode::InternalError as i32,
            error.to_string(),
        ),
    }
}

#[allow(deprecated)] // The protocol structs retain a deprecated field alongside tags.
fn document_symbols(
    source: &str,
    uri: Url,
    hierarchical: bool,
) -> std::io::Result<DocumentSymbolResponse> {
    let document = parser::parse(source)?;
    let mut line_starts = vec![0];
    for (offset, ending) in source.match_indices(['\r', '\n']) {
        if ending != "\r" || source.as_bytes().get(offset + 1) != Some(&b'\n') {
            line_starts.push(offset + 1);
        }
    }
    let position = |offset| {
        let line = line_starts.partition_point(|&start| start <= offset) - 1;
        let character = source[line_starts[line]..offset].encode_utf16().count();
        Position::new(line as u32, character as u32)
    };

    let make_symbol = |text: String, span: std::ops::Range<usize>, kind| {
        let title_end = span.start + source[span.clone()].trim_end().len();
        DocumentSymbol {
            selection_range: Range::new(position(title_end - text.len()), position(title_end)),
            range: Range::new(position(span.start), position(span.end)),
            name: text,
            kind,
            detail: None,
            tags: None,
            deprecated: None,
            children: None,
        }
    };
    let title = document
        .title
        .into_iter()
        .map(|title| make_symbol(title.text, title.span, SymbolKind::FILE));
    let headings = document.blocks.into_iter().filter_map(|block| {
        let Block::Heading { text, span, .. } = block else {
            return None;
        };
        Some(make_symbol(text, span, SymbolKind::STRING))
    });
    let symbols = title.chain(headings);
    Ok(if hierarchical {
        DocumentSymbolResponse::Nested(symbols.collect())
    } else {
        DocumentSymbolResponse::Flat(
            symbols
                .map(|symbol| SymbolInformation {
                    name: symbol.name,
                    kind: symbol.kind,
                    tags: None,
                    deprecated: None,
                    location: Location::new(uri.clone(), symbol.selection_range),
                    container_name: None,
                })
                .collect(),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_heading_text_in_utf16_columns() {
        let uri = Url::parse("file:///note.maki").unwrap();
        let symbols = document_symbols("= 문서\r\n==  한🙂   \r\n= 문단", uri, true).unwrap();
        let DocumentSymbolResponse::Nested(symbols) = symbols else {
            panic!("expected document symbols");
        };
        assert_eq!(symbols.len(), 2);
        assert_eq!(symbols[0].name, "문서");
        assert_eq!(symbols[0].kind, SymbolKind::FILE);
        let symbol = &symbols[1];
        assert_eq!(symbol.name, "한🙂");
        assert_eq!(
            symbol.selection_range,
            Range::new(Position::new(1, 4), Position::new(1, 7))
        );
    }
}
