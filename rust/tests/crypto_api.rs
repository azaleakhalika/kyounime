use rust_lib_kyounime::extension::runtime::JavascriptRuntime;

async fn run(body: &str) {
    let script = format!(
        r#"(async () => {{
            const eq = (a, b) => {{ if (a !== b) throw new Error(a + " !== " + b); }};
            const throws = (f) => {{
                try {{ f(); }} catch {{ return; }}
                throw new Error("expected an error: " + f);
            }};
            {body}
        }})()"#
    );

    let runtime = JavascriptRuntime::new().await.unwrap();
    runtime.run_script(&script).await.unwrap();
}

#[tokio::test]
async fn conversions() {
    run(r#"
        eq(Bytes.toHex(Bytes.fromHex("00ffA0")), "00ffa0");
        eq(Bytes.toBase64(Bytes.fromUtf8("hello")), "aGVsbG8=");
        eq(Bytes.toUtf8(Bytes.fromBase64("aGVs\nbG8")), "hello");
        eq(Bytes.toHex(Bytes.fromBase64("-_8")), "fbff");
        eq(Bytes.toHex(Bytes.fromHex("aabbcc").subarray(1)), "bbcc");
        throws(() => Bytes.fromHex("abc"));
        throws(() => Bytes.fromHex("+f"));
        throws(() => Bytes.fromBase64("!!"));
        throws(() => Bytes.toUtf8(Bytes.fromHex("ff")));
        throws(() => Bytes.toHex("00"));
    "#)
    .await;
}

#[tokio::test]
async fn pkcs7() {
    run(r#"
        eq(Bytes.toHex(Bytes.pkcs7Pad(Bytes.fromHex("aa"), 4)), "aa030303");
        eq(Bytes.pkcs7Pad(new Uint8Array(16)).length, 32);
        eq(Bytes.toHex(Bytes.pkcs7Unpad(Bytes.fromHex("aa030303"), 4)), "aa");
        throws(() => Bytes.pkcs7Unpad(Bytes.fromHex("aa020303"), 4));
        throws(() => Bytes.pkcs7Unpad(Bytes.fromHex("aabbcc00"), 4));
        throws(() => Bytes.pkcs7Unpad(new Uint8Array(0)));
        throws(() => Bytes.pkcs7Pad(new Uint8Array(1), 0));
    "#)
    .await;
}

/// The first CBC-AES128 block from NIST SP 800-38A, F.2.1.
#[tokio::test]
async fn aes_128_cbc() {
    run(r#"
        const key = Bytes.fromHex("2b7e151628aed2a6abf7158809cf4f3c");
        const iv = Bytes.fromHex("000102030405060708090a0b0c0d0e0f");
        const plain = Bytes.fromHex("6bc1bee22e409f96e93d7e117393172a");
        const sealed = Crypto.aes128CbcEncrypt(plain, key, iv);
        eq(sealed.length, 32);
        eq(Bytes.toHex(sealed.subarray(0, 16)), "7649abac8119b246cee98e9b12e9197d");
        eq(Bytes.toHex(Crypto.aes128CbcDecrypt(sealed, key, iv)), Bytes.toHex(plain));
        throws(() => Crypto.aes128CbcDecrypt(sealed.subarray(0, 15), key, iv));
        throws(() => Crypto.aes128CbcEncrypt(plain, new Uint8Array(32), iv));
        throws(() => Crypto.aes128CbcEncrypt(plain, key, new Uint8Array(8)));
    "#)
    .await;
}

#[tokio::test]
async fn digests() {
    run(r#"
        const abc = Bytes.fromUtf8("abc");
        eq(Bytes.toHex(Crypto.md5(abc)), "900150983cd24fb0d6963f7d28e17f72");
        eq(Bytes.toHex(Crypto.sha1(abc)), "a9993e364706816aba3e25717850c26c9cd0d89d");
        eq(Bytes.toHex(Crypto.sha256(abc)),
           "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        eq(Bytes.toHex(Crypto.hmacSha256(
               Bytes.fromUtf8("what do ya want for nothing?"), Bytes.fromUtf8("Jefe"))),
           "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
    "#)
    .await;
}
