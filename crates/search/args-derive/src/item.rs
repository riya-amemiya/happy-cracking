use std::iter::Peekable;
use std::mem;

use proc_macro::token_stream::IntoIter;
use proc_macro::{Delimiter, TokenStream, TokenTree};

type Tokens = Peekable<IntoIter>;

pub struct Attribute {
    pub name: String,
    pub items: Vec<(String, String)>,
}

pub struct Field {
    pub attributes: Vec<Attribute>,
    pub name: String,
    pub ty: String,
}

pub enum Shape {
    Unit,
    Named(Vec<Field>),
    Tuple(String),
}

pub struct Variant {
    pub attributes: Vec<Attribute>,
    pub name: String,
    pub shape: Shape,
}

pub struct Enum {
    pub name: String,
    pub variants: Vec<Variant>,
}

fn is(token: &TokenTree, mark: char) -> bool {
    matches!(token, TokenTree::Punct(punct) if punct.as_char() == mark)
}

fn source(tokens: Vec<TokenTree>) -> String {
    tokens.into_iter().collect::<TokenStream>().to_string()
}

fn items(stream: TokenStream) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut key = String::new();
    let mut value = Vec::new();
    let mut assigned = false;
    for token in stream {
        if is(&token, ',') {
            if !key.is_empty() {
                found.push((mem::take(&mut key), source(mem::take(&mut value))));
            }
            assigned = false;
        } else if assigned {
            value.push(token);
        } else if key.is_empty() {
            key = token.to_string();
        } else {
            assigned = is(&token, '=');
        }
    }
    if !key.is_empty() {
        found.push((key, source(value)));
    }
    found
}

fn attributes(tokens: &mut Tokens) -> Vec<Attribute> {
    let mut found = Vec::new();
    while tokens.next_if(|token| is(token, '#')).is_some() {
        let Some(TokenTree::Group(group)) = tokens.next() else {
            break;
        };
        let mut inner = group.stream().into_iter();
        if let (Some(TokenTree::Ident(name)), Some(TokenTree::Group(list))) =
            (inner.next(), inner.next())
        {
            found.push(Attribute {
                name: name.to_string(),
                items: items(list.stream()),
            });
        }
    }
    found
}

fn field_name(tokens: &mut Tokens) -> Option<String> {
    loop {
        match tokens.next()? {
            TokenTree::Ident(ident) if ident.to_string() == "pub" => {
                tokens.next_if(|token| matches!(token, TokenTree::Group(_)));
            }
            TokenTree::Ident(ident) => return Some(ident.to_string()),
            _ => {}
        }
    }
}

fn fields(stream: TokenStream) -> Vec<Field> {
    let mut tokens = stream.into_iter().peekable();
    let mut found = Vec::new();
    loop {
        let attributes = attributes(&mut tokens);
        let Some(name) = field_name(&mut tokens) else {
            break;
        };
        tokens.next();
        let mut depth = 0_usize;
        let mut ty = Vec::new();
        for token in tokens.by_ref() {
            if is(&token, '<') {
                depth += 1;
            } else if is(&token, '>') {
                depth = depth.saturating_sub(1);
            } else if depth == 0 && is(&token, ',') {
                break;
            }
            ty.push(token);
        }
        found.push(Field {
            attributes,
            name,
            ty: source(ty),
        });
    }
    found
}

fn variants(stream: TokenStream) -> Vec<Variant> {
    let mut tokens = stream.into_iter().peekable();
    let mut found = Vec::new();
    loop {
        let attributes = attributes(&mut tokens);
        let Some(TokenTree::Ident(name)) = tokens.next() else {
            break;
        };
        let shape = match tokens.peek() {
            Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Brace => {
                Shape::Named(fields(group.stream()))
            }
            Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Parenthesis => {
                Shape::Tuple(group.stream().to_string())
            }
            _ => Shape::Unit,
        };
        while tokens.next().is_some_and(|token| !is(&token, ',')) {}
        found.push(Variant {
            attributes,
            name: name.to_string(),
            shape,
        });
    }
    found
}

pub fn read(input: TokenStream) -> Result<Enum, String> {
    let mut tokens = input
        .into_iter()
        .skip_while(
            |token| !matches!(token, TokenTree::Ident(ident) if ident.to_string() == "enum"),
        )
        .skip(1);
    let Some(TokenTree::Ident(name)) = tokens.next() else {
        return Err("only an enum can derive this".to_owned());
    };
    match tokens.next() {
        Some(TokenTree::Group(body)) if body.delimiter() == Delimiter::Brace => Ok(Enum {
            name: name.to_string(),
            variants: variants(body.stream()),
        }),
        _ => Err(format!("the enum {name} cannot have generic parameters")),
    }
}
