use ::laravel::view::minijinja::{Environment, Error as ViewError, ErrorKind, Value};

use crate::purifier::Purifier;

/// Adds the `purify` filter to a view environment. The output is marked safe, so it is not
/// escaped again:
///
/// ```text
/// {{ post.body|purify }}
/// {{ comment.body|purify("comment") }}
/// ```
pub(crate) fn install(environment: &mut Environment<'static>, purifier: &Purifier) {
    let purifier = purifier.clone();

    environment.add_filter("purify", move |html: Option<String>, profile: Option<String>| {
        let html = html.unwrap_or_default();
        let cleaned = match profile {
            Some(name) => purifier
                .clean_with(&html, &name)
                .map_err(|error| ViewError::new(ErrorKind::InvalidOperation, error.to_string()))?,
            None => purifier.clean(&html),
        };

        Ok::<Value, ViewError>(Value::from_safe_string(cleaned))
    });
}
