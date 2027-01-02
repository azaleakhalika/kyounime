# API reference

An extension is an ES module. Export an object with one function per declared
capability, either as the default export or as named exports:

```js
export default {
  async search({ query, page }) {
    /* ... */
  },
};
// or
export async function search({ query, page }) {
  /* ... */
}
```

Functions may be `async`. Machine-readable versions of everything below are in
`types/extension.d.ts` (the contract) and `types/kyounime.d.ts` (the globals).

---

## 1. What you return

The core validates every result. A missing required field, or a field of the
wrong type, fails the call with an _invalid result_ error instead of showing
broken data. Unknown extra fields are ignored; optional fields may be omitted,
`undefined` or `null`. Results larger than 8 MiB are rejected.

**Ids** are opaque strings. A number is accepted and converted
(`id: 42` becomes `"42"`). Whatever you return as `id` is what the app later
passes back to `details` and `media`, so use something that lets
you rebuild the page (a slug or path).

### `Page<ContentSummary>` (ongoing, trending, search)

| Field      | Type               | Required | Notes                                       |
| ---------- | ------------------ | -------- | ------------------------------------------- |
| `items`    | `ContentSummary[]` | yes      |                                             |
| `has_next` | `boolean`          | no       | Whether `page + 1` exists. Default `false`. |

`ContentSummary`: `id` and `title` (required); `poster?` (portrait
artwork), `banner?` (landscape artwork), `cover?` (legacy alias for poster),
and `url?` (the title's page on the website). When `poster` is omitted,
the host falls back to `cover`. The legacy field remains available during
migration, but new extensions should return `poster` and optionally `banner`.

### `Genre` (genres)

A source may optionally export `genres({ content_kind })` to return its available categories for Anime or Manga:

```ts
[{ id: "1", name: "Action" }, { id: "slice-of-life", name: "Slice of Life" }]
```

Both fields are required. The id is opaque to KyouNime and is passed back
unchanged to `genre_search({ genre_id, content_kind, page })`. The app passes
`content_kind` as `"anime"` or `"manga"`, allowing a source that supports both
content types to return different genre lists and results. Numeric ids are accepted and
normalized to strings. Genre listing and genre search are optional capabilities
and are independent of keyword `search`; the app should expose genre controls
only when the source declares both `genres` and `genre_search`.

### `ContentDetails` (details)

One call returns the whole title: its metadata **and its episodes**, so the app
opens a title with a single call (and you with a single page fetch).

`id` and `title` (required); `poster?` (portrait artwork), `banner?`
(landscape artwork), `cover?` (legacy alias for poster), `description?`,
`status?` (free text such as "Ongoing"), `genres?: string[]`, `url?`, and
`episodes?: Episode[]` (default: none). When `poster` is omitted, the host
uses `cover` as its fallback. If no banner is available, the app uses
a blurred poster as the wide backdrop.

`Episode`: `id` (required); `title?`, `number?` (a number, may be fractional:
`10.5`), `date?` (shown as is). For manga these are chapters. The app shows
them **in the order returned**, so choose the order users expect (usually
oldest first).

If any episode has the wrong shape (for example a missing `id`), the whole
`details` result is rejected as _invalid result_.

### `MediaSource[]` (sources)

`url` (required); `label?` (for example `"720p"`), `headers?: Record<string,string>`
sent by the player or image loader (typically `referer`). For manga each item
is one page image, in reading order.

`format?` (`"hls"`, `"dash"`, `"mp4"` or `"webm"`): set it when `url` already is
the stream but its file extension does not say so, such as an HLS playlist
served as `master.txt`. The app then plays the URL as is. Without it, a URL
that does not end in `.m3u8`, `.mpd`, `.mp4`, `.m4v` or `.webm` is treated as an
embed page and needs a resolver. Any other value (including `"unknown"` or
different casing) makes the whole result an _invalid result_.

### Feeds

A feed declared in the manifest's `feeds` is a function of the script's `feeds`
object. It receives `{ page: number }` (from 1) and returns the same
`Page<ContentSummary>` as `ongoing`, with the same limits. A function that is
not declared is never called, and the id of the feed is only ever data to the
host. See [Manifest reference](manifest.md#feeds-and-layout).

### `resolve`

Turns an embed page your own `media()` returned into a stream. `source` is that
`MediaSource`, headers included. Return the stream as a `MediaSource` (set
`format` when the URL has no recognizable extension), or `null` to decline a
page you do not understand. Throw to report that it could not be resolved. The
result is validated: an http(s) URL of at most 8 KiB, at most 16 headers of at
most 4 KiB each, and none of the connection-level headers (`host`,
`content-length`, ...).

---

## 2. What you receive

| Capability                            | Argument                                   |
| ------------------------------------- | ------------------------------------------ |
| ongoing, complete, trending, upcoming | `{ page: number }`                         |
| search                                | `{ query: string, page: number }`          |
| genres                                | `{ content_kind: ContentKind }`              |
| genre_search                          | `{ genre_id: string, content_kind: ContentKind, page: number }` |
| details                               | `{ id: string }` (a `ContentSummary.id`)   |
| media                                 | `{ content_id: string, episode_id: string }` |
| resolve                               | `{ url: string, label?: string, headers: Record<string, string> }` (a `MediaSource`) |

---

## 3. Globals

Only `Http` and `Document` exist, plus standard ECMAScript built-ins
(`JSON`, `Promise`, `Map`, `RegExp`, …). There is **no**
`fetch`, `console`, `setTimeout`, `require`, `window` or `document`.

### `Http`

```js
const http = new Http("https://example.com", {
  headers: { "user-agent": "…" },
});
const response = await http.get("/search", { query: { q: "naruto", page: 2 } });
const posted = await http.post("/api", JSON.stringify({ a: 1 }));
const form = await http.postForm("/ajax", { form: { action: "x", id: 5 } });
```

| Member                                | Description                                                                                                                                                                                                    |
| ------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `new Http(baseUrl, { headers? })`     | `baseUrl` must be http(s), no credentials, and its origin must be in `allowed_origins`, otherwise **it throws**. A path in `baseUrl` becomes a prefix for all requests. `headers` are sent with every request. |
| `get(path, { query?, headers? })`     | `path` is relative to the base URL (a leading `/` is fine). `query` values may be strings or numbers and are URL-encoded for you. Per-request `headers` override client ones.                                  |
| `post(path, jsonBody, { headers? })`  | `jsonBody` is an **already serialized** JSON string (`JSON.stringify(...)`); invalid JSON throws. Sent as `application/json`.                                                                                  |
| `postForm(path, { form?, headers? })` | Sends `form` (string or number values) as `application/x-www-form-urlencoded`, like an HTML form or WordPress `admin-ajax.php`.                                                                                |

Both return `Promise<HttpResponse>`:

| Property     | Description                                                                                                |
| ------------ | ---------------------------------------------------------------------------------------------------------- |
| `statusCode` | Number, e.g. `200`.                                                                                        |
| `ok`         | `true` for 200–299. Non-2xx responses **do not throw**; check this.                                        |
| `text`       | Body decoded as UTF-8.                                                                                     |
| `headers`    | Object of **lowercase** header names. Invalid-text headers are omitted; a repeated header keeps one value. |

Behaviour to remember:

- **Redirects are not followed.** A 301/302 comes back as a normal response;
  read `headers["location"]` and request it yourself.
- Timeout 15 s per request; response body limit 2 MiB; UTF-8 text only.
- A path that resolves to a different origin is rejected.
- HTTPS is verified against bundled Mozilla root certificates.
- Network errors (DNS, TLS, timeout) reject the promise with a message.
- There is no cookie jar. Send cookies yourself through `headers` if needed.

### `Document` and `Element`

```js
const doc = new Document(html); // never fails on bad HTML
const links = doc.select("ul.list > li a"); // Element[]
const first = doc.selectFirst("h1"); // Element | undefined
```

Parsing is lenient (like a browser's) but this is **not a DOM**: no elements
are implied or moved, so `<tr>` is not wrapped in `<tbody>`. Limits: 4 MiB of
input, 200,000 elements, nesting depth 256 (exceeding one throws).

`Document`: `text`, `select(css)`, `selectFirst(css)`.

`Element` properties:

| Property                                   | Meaning                                                              |
| ------------------------------------------ | -------------------------------------------------------------------- |
| `tag`                                      | lowercase tag name                                                   |
| `id`, `className`                          | the attributes, `""` when absent                                     |
| `classList`                                | `string[]`                                                           |
| `text`                                     | descendant text, entities decoded, whitespace untouched              |
| `normalizedText`                           | `text` with whitespace collapsed and trimmed (what you usually want) |
| `attrs`                                    | all attributes by lowercase name                                     |
| `parent`, `nextSibling`, `previousSibling` | `Element \| undefined`                                               |
| `children`                                 | direct child elements (no text nodes)                                |

`Element` methods: `attr(name)` (→ `string | undefined`, case-insensitive),
`hasAttr(name)`, `hasClass(name)`, `select(css)`, `selectFirst(css)`,
`matches(css)`, `closest(css)`.

`element.select()` searches descendants only (not the element itself), but
the selector may mention ancestors outside it, like `querySelectorAll`.

Elements stay valid as long as you hold a reference.

#### Supported selectors

Tag, `*`, `#id`, `.class`; attributes `[a]`, `[a=v]`, `[a~=v]`, `[a|=v]`,
`[a^=v]`, `[a$=v]`, `[a*=v]` (optional ` i` flag for case-insensitive);
combinators ` `, `>`, `+`, `~`; lists `a, b`; pseudo-classes `:first-child`,
`:last-child`, `:only-child`, `:first-of-type`, `:last-of-type`,
`:only-of-type`, `:nth-child()`, `:nth-last-child()`, `:nth-of-type()`,
`:nth-last-of-type()`, `:root`, `:not()`.

**Not supported:** backslash escapes, `:has()`, `:is()`, pseudo-elements.
An invalid or unsupported selector throws.

---

### `Bytes` and `Crypto`

Binary data is always a `Uint8Array`.

| Global   | Functions                                                                                                  |
| -------- | ---------------------------------------------------------------------------------------------------------- |
| `Bytes`  | `fromHex`, `toHex`, `fromBase64`, `toBase64`, `fromUtf8`, `toUtf8`, `pkcs7Pad`, `pkcs7Unpad`               |
| `Crypto` | `aes128CbcEncrypt`, `aes128CbcDecrypt`, `md5`, `sha1`, `sha256`, `hmacSha256`                              |

```js
const key = Bytes.fromUtf8("0123456789abcdef");
const iv = Bytes.fromHex("000102030405060708090a0b0c0d0e0f");

const plain = Crypto.aes128CbcDecrypt(Bytes.fromBase64(payload), key, iv);
const data = JSON.parse(Bytes.toUtf8(plain));
```

AES always uses PKCS#7 padding, so do not pad or unpad around it. An app
older than these globals throws a `ReferenceError` when they are used.

### `Url`

`Url.parse(url, base?)`, `Url.resolve(url, base)` and
`Url.withQuery(url, params)`. This is not the browser `URL` class.

```js
const link = Url.resolve(element.attr("href"), "https://example.com/anime/");
const id = Url.parse(link).query.id;
const next = Url.withQuery(link, { page: 2, sort: null });
```

### Cookies and headers

`response.headers` holds one value per name. Use
`response.headerValues(name)` for repeated headers and `response.cookies` for
what `Set-Cookie` sent.

```js
const http = new Http("https://example.com", { cookies: true });
http.setCookie("age_verified=1; Path=/");
await http.get("/login"); // server cookies are kept and sent from now on
```

Each client has its own in-memory jar. It is lost when the app unloads the
extension, so be ready to log in again.

### `log`

`log(...values)` writes one line labelled with the extension id: to stderr
under `kyx` and on desktop, and to logcat on Android
(`adb logcat -s kyounime`). It is not shown in the Playground.

## 4. Errors

Throw an `Error` for anything that goes wrong; the message is shown to the
developer and logged. Rejected promises and thrown errors are equivalent.

How the host classifies failures:

| Kind          | When                                                                |
| ------------- | ------------------------------------------------------------------- |
| Script        | your code threw / rejected, hit a resource limit, or failed to load |
| InvalidResult | returned data of the wrong shape                                    |
| MissingExport | declared in the manifest, not exported                              |
| Timeout       | the call exceeded its deadline (30 s by default)                    |
| Unsupported   | the app called a capability the manifest does not declare           |

After a timeout the extension's runtime is discarded and recreated on the next
call, so module-level state does not survive it.

## 5. State between calls

Module-level variables persist between calls **while the runtime is alive**
(handy for caching a token or an id map), but the app may unload an idle
extension at any time and restarts it on demand. Treat module state as a cache,
never as storage.
