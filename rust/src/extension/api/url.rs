//! The `Url` host global: parsing, resolving and query building. It is not the
//! browser `URL` class, and grants no network access.

use reqwest::Url;
use rquickjs::{Array, Ctx, Exception, Function, Object, Result, Value, function::Opt};

fn error(ctx: &Ctx<'_>, message: impl AsRef<str>) -> rquickjs::Error {
    Exception::throw_message(ctx, message.as_ref())
}

fn resolve_url(ctx: &Ctx<'_>, url: &str, base: Option<String>) -> Result<Url> {
    match base {
        Some(base) => Url::parse(&base).and_then(|base| base.join(url)),
        None => Url::parse(url),
    }
    .map_err(|err| error(ctx, format!("invalid URL '{url}': {err}")))
}

fn parse<'js>(ctx: Ctx<'js>, url: String, base: Opt<String>) -> Result<Object<'js>> {
    let url = resolve_url(&ctx, &url, base.0)?;

    let query = Object::new(ctx.clone())?;
    let params = Array::new(ctx.clone())?;

    for (index, (name, value)) in url.query_pairs().enumerate() {
        // The first value of a repeated name wins, as in `URLSearchParams.get`.
        if !query
            .keys::<String>()
            .any(|key| key.is_ok_and(|k| k == *name))
        {
            query.prop(
                &*name,
                rquickjs::object::Property::from(&*value).enumerable(),
            )?;
        }

        let pair = Array::new(ctx.clone())?;
        pair.set(0, &*name)?;
        pair.set(1, &*value)?;
        params.set(index, pair)?;
    }

    let host = url.host_str().unwrap_or_default();
    let port = url.port().map(|port| port.to_string()).unwrap_or_default();
    let prefixed = |prefix: &str, part: Option<&str>| match part {
        Some(part) if !part.is_empty() => format!("{prefix}{part}"),
        _ => String::new(),
    };

    let out = Object::new(ctx)?;
    out.set("href", url.as_str())?;
    out.set("origin", url.origin().ascii_serialization())?;
    out.set("protocol", format!("{}:", url.scheme()))?;
    out.set(
        "host",
        if port.is_empty() {
            host.to_string()
        } else {
            format!("{host}:{port}")
        },
    )?;
    out.set("hostname", host)?;
    out.set("port", port)?;
    out.set("pathname", url.path())?;
    out.set("search", prefixed("?", url.query()))?;
    out.set("hash", prefixed("#", url.fragment()))?;
    out.set("query", query)?;
    out.set("params", params)?;

    Ok(out)
}

fn resolve<'js>(ctx: Ctx<'js>, url: String, base: String) -> Result<String> {
    Ok(resolve_url(&ctx, &url, Some(base))?.into())
}

fn scalar(ctx: &Ctx<'_>, value: &Value<'_>) -> Result<String> {
    if let Some(text) = value.as_string() {
        return text.to_string();
    }

    match value.as_number() {
        Some(number) if number.is_finite() => Ok(number.to_string()),
        _ => Err(error(ctx, "query values must be strings or finite numbers")),
    }
}

/// Each name in `params` replaces that name in the URL. An array repeats it,
/// `null` or `undefined` removes it.
fn with_query<'js>(ctx: Ctx<'js>, url: String, params: Object<'js>) -> Result<String> {
    let mut url = resolve_url(&ctx, &url, None)?;

    let mut pairs: Vec<(String, String)> = url.query_pairs().into_owned().collect();

    for entry in params.props::<String, Value>() {
        let (name, value) = entry?;
        pairs.retain(|(existing, _)| *existing != name);

        if let Some(values) = value.as_array() {
            for value in values.iter::<Value>() {
                pairs.push((name.clone(), scalar(&ctx, &value?)?));
            }
        } else if !value.is_null() && !value.is_undefined() {
            pairs.push((name, scalar(&ctx, &value)?));
        }
    }

    if pairs.is_empty() {
        url.set_query(None);
    } else {
        url.query_pairs_mut().clear().extend_pairs(&pairs);
    }

    Ok(url.into())
}

/// Install `Url` on the global object.
pub(crate) fn define(ctx: &Ctx<'_>) -> Result<()> {
    let object = Object::new(ctx.clone())?;

    object.set("parse", Function::new(ctx.clone(), parse)?)?;
    object.set("resolve", Function::new(ctx.clone(), resolve)?)?;
    object.set("withQuery", Function::new(ctx.clone(), with_query)?)?;

    ctx.globals().set("Url", object)
}
