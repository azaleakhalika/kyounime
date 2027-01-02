use rust_lib_kyounime::extension::runtime::{JavascriptRuntime, RuntimeConfig};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

async fn run(config: RuntimeConfig, body: &str) {
    let script = format!(
        r#"(async () => {{
            const eq = (a, b) => {{
                const [x, y] = [JSON.stringify(a), JSON.stringify(b)];
                if (x !== y) throw new Error(x + " !== " + y);
            }};
            const throws = (f) => {{
                try {{ f(); }} catch {{ return; }}
                throw new Error("expected an error: " + f);
            }};
            {body}
        }})()"#
    );

    let runtime = JavascriptRuntime::with_config(config).await.unwrap();
    runtime.run_script(&script).await.unwrap();
}

#[tokio::test]
async fn urls() {
    run(
        RuntimeConfig::default(),
        r##"
        const u = Url.parse("https://a.test:8443/x/y?q=a+b&q=2&__proto__=1#top");
        eq([u.origin, u.protocol, u.host, u.hostname, u.port, u.pathname, u.hash],
           ["https://a.test:8443", "https:", "a.test:8443", "a.test", "8443", "/x/y", "#top"]);
        eq(u.query.q, "a b");
        eq(u.query.__proto__, "1");
        eq(u.params.length, 3);
        eq(Url.resolve("../c", "https://a.test/a/b/"), "https://a.test/a/c");
        eq(Url.parse("//cdn.test/v", "https://a.test").href, "https://cdn.test/v");
        eq(Url.withQuery("https://a.test/?a=1&b=2", { a: [3, "x y"], b: null }),
           "https://a.test/?a=3&a=x+y");
        eq(Url.withQuery("https://a.test/?a=1", { a: undefined }), "https://a.test/");
        throws(() => Url.parse("/relative"));
        throws(() => Url.withQuery("https://a.test", { a: {} }));
    "##,
    )
    .await;
}

#[tokio::test]
async fn logging_never_throws() {
    run(
        RuntimeConfig::default(),
        r#"
        const cycle = {}; cycle.self = cycle;
        log("text", 1, null, undefined, { a: [1] }, new Error("boom"), cycle, 1n);
        log("é".repeat(5000));
        log();
        eq(1, 1);
    "#,
    )
    .await;
}

/// Answers each request with two cookies and echoes the `Cookie` header it got.
async fn cookie_server() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());

    tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();

            tokio::spawn(async move {
                let mut buffer = [0u8; 4096];
                let read = socket.read(&mut buffer).await.unwrap_or(0);
                let request = String::from_utf8_lossy(&buffer[..read]);
                let sent = request
                    .lines()
                    .find_map(|line| line.strip_prefix("cookie: "))
                    .unwrap_or("");
                let response = format!(
                    "HTTP/1.1 200 OK\r\nset-cookie: a=1; Path=/\r\nset-cookie: b=2; HttpOnly\r\n\
                     content-length: {}\r\nconnection: close\r\n\r\n{sent}",
                    sent.len()
                );
                let _ = socket.write_all(response.as_bytes()).await;
                let _ = socket.shutdown().await;
            });
        }
    });

    origin
}

#[tokio::test]
async fn cookies_and_repeated_headers() {
    let origin = cookie_server().await;
    let config = RuntimeConfig {
        allowed_origins: vec![origin.clone()],
        ..RuntimeConfig::default()
    };

    run(
        config,
        &format!(
            r#"
        const http = new Http("{origin}", {{ cookies: true }});
        http.setCookie("c=3; Path=/");
        const first = await http.get("/");
        eq(first.text, "c=3");
        eq(first.headerValues("Set-Cookie"), ["a=1; Path=/", "b=2; HttpOnly"]);
        eq(first.cookies, {{ a: "1", b: "2" }});
        eq(Object.keys(http.cookies()).sort(), ["a", "b", "c"]);
        const second = await http.get("/");
        eq(second.text.split("; ").sort(), ["a=1", "b=2", "c=3"]);

        const plain = new Http("{origin}");
        await plain.get("/");
        eq((await plain.get("/")).text, "");
        throws(() => plain.cookies());
        throws(() => plain.setCookie("x=1"));
    "#
        ),
    )
    .await;
}
