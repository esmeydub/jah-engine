//! Literal callback arguments that require the request's PHP diagnostics.
use super::{K, Token};

pub(super) fn invalid_literal_callback(tokens: &[Token<'_>]) -> bool {
    let mut tokens = tokens.iter().map(|token| token.k);
    if matches!(tokens.clone().next(), Some(K::Name(b"callback")))
        && matches!(tokens.clone().nth(1), Some(K::Colon))
    {
        tokens.next();
        tokens.next();
    }
    match (tokens.next(), tokens.next(), tokens.next()) {
        (Some(K::True | K::False | K::Num(_)), Some(K::Comma), _) => true,
        (Some(K::Ls), Some(K::Null | K::True | K::False | K::Num(_)), Some(K::Comma)) => true,
        _ => false,
    }
}
