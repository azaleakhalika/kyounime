//! The `Bytes` and `Crypto` host globals.
//!
//! Binary data is always a `Uint8Array`; text, hex and base64 are converted
//! explicitly, so a key can never be read with the wrong encoding by accident.

use aes::Aes128;
use base64::{
    Engine, alphabet,
    engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig, general_purpose::STANDARD},
};
use cbc::cipher::{BlockModeDecrypt, BlockModeEncrypt, KeyIvInit, block_padding::Pkcs7};
use hmac::{Hmac, KeyInit, Mac};
use md5::Md5;
use rquickjs::{Ctx, Exception, Function, Object, Result, TypedArray, function::Opt};
use sha1::Sha1;
use sha2::{Digest, Sha256};

const AES_BLOCK: usize = 16;

const LENIENT: GeneralPurposeConfig =
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent);

type Array<'js> = TypedArray<'js, u8>;

fn error(ctx: &Ctx<'_>, message: &str) -> rquickjs::Error {
    Exception::throw_message(ctx, message)
}

/// A copy of the array's contents, so nothing borrows from the JavaScript heap.
fn bytes(ctx: &Ctx<'_>, array: &Array<'_>) -> Result<Vec<u8>> {
    // SAFETY: the slice is copied immediately; no JavaScript runs while it is
    // borrowed, so the buffer cannot be detached, resized or written to.
    unsafe { array.as_bytes() }
        .map(<[u8]>::to_vec)
        .ok_or_else(|| error(ctx, "the Uint8Array is detached"))
}

fn array<'js>(ctx: Ctx<'js>, data: impl Into<Vec<u8>>) -> Result<Array<'js>> {
    TypedArray::new(ctx, data.into())
}

fn from_hex<'js>(ctx: Ctx<'js>, text: String) -> Result<Array<'js>> {
    let digit = |byte: u8| (byte as char).to_digit(16);

    if !text.len().is_multiple_of(2) {
        return Err(error(&ctx, "hex text must have an even length"));
    }

    let data = text
        .as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| Some((digit(pair[0])? << 4 | digit(pair[1])?) as u8))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| error(&ctx, "invalid hex digit"))?;

    array(ctx, data)
}

fn hex(data: &[u8]) -> String {
    data.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn to_hex<'js>(ctx: Ctx<'js>, data: Array<'js>) -> Result<String> {
    Ok(hex(&bytes(&ctx, &data)?))
}

/// Accepts the standard and URL-safe alphabets, padded or not, and ignores
/// ASCII whitespace: sites are not consistent about any of these.
fn from_base64<'js>(ctx: Ctx<'js>, text: String) -> Result<Array<'js>> {
    let text: String = text
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .map(|c| match c {
            '-' => '+',
            '_' => '/',
            other => other,
        })
        .collect();

    let data = GeneralPurpose::new(&alphabet::STANDARD, LENIENT)
        .decode(text)
        .map_err(|_| error(&ctx, "invalid base64"))?;

    array(ctx, data)
}

fn to_base64<'js>(ctx: Ctx<'js>, data: Array<'js>) -> Result<String> {
    Ok(STANDARD.encode(bytes(&ctx, &data)?))
}

fn from_utf8<'js>(ctx: Ctx<'js>, text: String) -> Result<Array<'js>> {
    array(ctx, text.into_bytes())
}

fn to_utf8<'js>(ctx: Ctx<'js>, data: Array<'js>) -> Result<String> {
    String::from_utf8(bytes(&ctx, &data)?).map_err(|_| error(&ctx, "invalid UTF-8"))
}

fn block_size(ctx: &Ctx<'_>, size: Opt<u32>) -> Result<usize> {
    match size.0.unwrap_or(AES_BLOCK as u32) {
        size @ 1..=255 => Ok(size as usize),
        _ => Err(error(ctx, "block size must be between 1 and 255")),
    }
}

fn pkcs7_pad<'js>(ctx: Ctx<'js>, data: Array<'js>, size: Opt<u32>) -> Result<Array<'js>> {
    let size = block_size(&ctx, size)?;
    let mut out = bytes(&ctx, &data)?;
    let pad = size - out.len() % size;
    out.resize(out.len() + pad, pad as u8);

    array(ctx, out)
}

fn pkcs7_unpad<'js>(ctx: Ctx<'js>, data: Array<'js>, size: Opt<u32>) -> Result<Array<'js>> {
    let size = block_size(&ctx, size)?;
    let data = bytes(&ctx, &data)?;

    let pad = data
        .last()
        .map(|&pad| pad as usize)
        .filter(|&pad| data.len().is_multiple_of(size) && (1..=size).contains(&pad))
        .filter(|&pad| data[data.len() - pad..].iter().all(|&b| b as usize == pad))
        .ok_or_else(|| error(&ctx, "invalid PKCS#7 padding"))?;

    array(ctx, &data[..data.len() - pad])
}

const KEY_IV: &str = "AES-128-CBC needs a 16 byte key and a 16 byte IV";

fn aes_encrypt<'js>(
    ctx: Ctx<'js>,
    data: Array<'js>,
    key: Array<'js>,
    iv: Array<'js>,
) -> Result<Array<'js>> {
    let out = cbc::Encryptor::<Aes128>::new_from_slices(&bytes(&ctx, &key)?, &bytes(&ctx, &iv)?)
        .map_err(|_| error(&ctx, KEY_IV))?
        .encrypt_padded_vec::<Pkcs7>(&bytes(&ctx, &data)?);

    array(ctx, out)
}

fn aes_decrypt<'js>(
    ctx: Ctx<'js>,
    data: Array<'js>,
    key: Array<'js>,
    iv: Array<'js>,
) -> Result<Array<'js>> {
    let out = cbc::Decryptor::<Aes128>::new_from_slices(&bytes(&ctx, &key)?, &bytes(&ctx, &iv)?)
        .map_err(|_| error(&ctx, KEY_IV))?
        .decrypt_padded_vec::<Pkcs7>(&bytes(&ctx, &data)?)
        .map_err(|_| error(&ctx, "AES decryption failed: wrong key, IV or data"))?;

    array(ctx, out)
}

fn md5<'js>(ctx: Ctx<'js>, data: Array<'js>) -> Result<Array<'js>> {
    let digest = Md5::digest(bytes(&ctx, &data)?);
    array(ctx, digest.to_vec())
}

fn sha1<'js>(ctx: Ctx<'js>, data: Array<'js>) -> Result<Array<'js>> {
    let digest = Sha1::digest(bytes(&ctx, &data)?);
    array(ctx, digest.to_vec())
}

fn sha256<'js>(ctx: Ctx<'js>, data: Array<'js>) -> Result<Array<'js>> {
    let digest = Sha256::digest(bytes(&ctx, &data)?);
    array(ctx, digest.to_vec())
}

fn hmac_sha256<'js>(ctx: Ctx<'js>, data: Array<'js>, key: Array<'js>) -> Result<Array<'js>> {
    let mut mac = Hmac::<Sha256>::new_from_slice(&bytes(&ctx, &key)?)
        .map_err(|_| error(&ctx, "invalid HMAC key"))?;
    mac.update(&bytes(&ctx, &data)?);

    let digest = mac.finalize().into_bytes();
    array(ctx, digest.to_vec())
}

/// Install `Bytes` and `Crypto` on the global object.
pub(crate) fn define(ctx: &Ctx<'_>) -> Result<()> {
    macro_rules! namespace {
        ($name:literal, { $($js:literal => $function:ident),+ $(,)? }) => {{
            let object = Object::new(ctx.clone())?;
            $(object.set($js, Function::new(ctx.clone(), $function)?.with_name($js)?)?;)+
            ctx.globals().set($name, object)?;
        }};
    }

    namespace!("Bytes", {
        "fromHex" => from_hex,
        "toHex" => to_hex,
        "fromBase64" => from_base64,
        "toBase64" => to_base64,
        "fromUtf8" => from_utf8,
        "toUtf8" => to_utf8,
        "pkcs7Pad" => pkcs7_pad,
        "pkcs7Unpad" => pkcs7_unpad,
    });

    namespace!("Crypto", {
        "aes128CbcEncrypt" => aes_encrypt,
        "aes128CbcDecrypt" => aes_decrypt,
        "md5" => md5,
        "sha1" => sha1,
        "sha256" => sha256,
        "hmacSha256" => hmac_sha256,
    });

    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::extension::runtime::JavascriptRuntime;

    async fn runtime() -> JavascriptRuntime {
        JavascriptRuntime::new().await.unwrap()
    }

    async fn run(js: &JavascriptRuntime, script: &str) {
        js.run_script(&format!("(async () => {{ {script} }})()"))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn hex_conversion() {
        let js = runtime().await;

        run(
            &js,
            r#"
                const bytes = Bytes.fromHex("48656c6c6f20576f726c6421");

                if (!(bytes instanceof Uint8Array))
                    throw new Error("fromHex should return Uint8Array");

                if (Bytes.toHex(bytes) !== "48656c6c6f20576f726c6421")
                    throw new Error("toHex returned incorrect result");

                if (Bytes.toHex(Bytes.fromHex("")) !== "")
                    throw new Error("empty hex should be supported");

                if (Bytes.toHex(Bytes.fromHex("00ffAB")) !== "00ffab")
                    throw new Error("hex should be case insensitive");

                let oddLength = false;
                try {
                    Bytes.fromHex("abc");
                } catch (e) {
                    oddLength = e.message.includes("even length");
                }

                if (!oddLength)
                    throw new Error("odd-length hex should be rejected");

                let invalidDigit = false;
                try {
                    Bytes.fromHex("zz");
                } catch (e) {
                    invalidDigit = e.message.includes("invalid hex digit");
                }

                if (!invalidDigit)
                    throw new Error("invalid hex digits should be rejected");
            "#,
        )
        .await;
    }

    #[tokio::test]
    async fn base64_conversion() {
        let js = runtime().await;

        run(
            &js,
            r#"
                const input = "Hello, World!";
                const bytes = Bytes.fromUtf8(input);

                const encoded = Bytes.toBase64(bytes);

                if (encoded !== "SGVsbG8sIFdvcmxkIQ==")
                    throw new Error("incorrect base64 encoding");

                if (Bytes.toUtf8(Bytes.fromBase64(encoded)) !== input)
                    throw new Error("base64 roundtrip failed");

                // Unpadded base64.
                if (Bytes.toUtf8(Bytes.fromBase64("SGVsbG8")) !== "Hello")
                    throw new Error("unpadded base64 should be supported");

                // URL-safe alphabet.
                const urlSafe = Bytes.fromBase64("-_8");

                if (Bytes.toHex(urlSafe) !== "fbff")
                    throw new Error("URL-safe base64 decoding failed");

                // Whitespace should be ignored.
                const whitespace = Bytes.fromBase64("SGVs \n bG8=");

                if (Bytes.toUtf8(whitespace) !== "Hello")
                    throw new Error("base64 whitespace handling failed");

                if (Bytes.toBase64(Bytes.fromBase64("")) !== "")
                    throw new Error("empty base64 should be supported");

                let invalid = false;
                try {
                    Bytes.fromBase64("%%%invalid%%%");
                } catch (e) {
                    invalid = e.message.includes("invalid base64");
                }

                if (!invalid)
                    throw new Error("invalid base64 should be rejected");
            "#,
        )
        .await;
    }

    #[tokio::test]
    async fn utf8_conversion() {
        let js = runtime().await;

        run(
            &js,
            r#"
                const input = "Hello, 世界! 👋";

                const bytes = Bytes.fromUtf8(input);

                if (!(bytes instanceof Uint8Array))
                    throw new Error("fromUtf8 should return Uint8Array");

                if (Bytes.toUtf8(bytes) !== input)
                    throw new Error("UTF-8 roundtrip failed");

                if (Bytes.toUtf8(Bytes.fromUtf8("")) !== "")
                    throw new Error("empty UTF-8 should be supported");

                let invalid = false;
                try {
                    Bytes.toUtf8(new Uint8Array([0xff, 0xfe]));
                } catch (e) {
                    invalid = e.message.includes("invalid UTF-8");
                }

                if (!invalid)
                    throw new Error("invalid UTF-8 should be rejected");
            "#,
        )
        .await;
    }

    #[tokio::test]
    async fn pkcs7_padding() {
        let js = runtime().await;

        run(
            &js,
            r#"
                const input = Bytes.fromUtf8("Hello");

                const padded = Bytes.pkcs7Pad(input);

                if (padded.length !== 16)
                    throw new Error("default block size should be 16");

                if (Bytes.toHex(padded) !== "48656c6c6f0b0b0b0b0b0b0b0b0b0b0b")
                    throw new Error("incorrect PKCS#7 padding");

                if (Bytes.toUtf8(Bytes.pkcs7Unpad(padded)) !== "Hello")
                    throw new Error("PKCS#7 roundtrip failed");

                // Custom block size.
                const custom = Bytes.pkcs7Pad(input, 8);

                if (custom.length !== 8)
                    throw new Error("custom block size failed");

                if (Bytes.toUtf8(Bytes.pkcs7Unpad(custom, 8)) !== "Hello")
                    throw new Error("custom block size roundtrip failed");

                // Empty input must receive a full padding block.
                const empty = Bytes.pkcs7Pad(new Uint8Array());

                if (empty.length !== 16 || empty.some(b => b !== 16))
                    throw new Error("empty input padding failed");

                // Already aligned input must receive another block.
                const aligned = Bytes.pkcs7Pad(new Uint8Array(16));

                if (aligned.length !== 32)
                    throw new Error("aligned input padding failed");

                if (Bytes.pkcs7Unpad(aligned).length !== 16)
                    throw new Error("aligned input unpadding failed");

                    // Invalid block sizes that reach block_size().
                    for (const size of [0, 256]) {
                        let invalid = false;

                        try {
                            Bytes.pkcs7Pad(input, size);
                        } catch (e) {
                            invalid = e.message.includes("block size");
                        }

                        if (!invalid)
                            throw new Error("invalid block size should be rejected: " + size);
                }

                // Invalid values rejected during argument conversion.
                for (const size of [-1, 1.5]) {
                    let invalid = false;

                    try {
                        Bytes.pkcs7Pad(input, size);
                    } catch (_) {
                        invalid = true;
                    }

                    if (!invalid)
                        throw new Error("invalid block size should be rejected: " + size);
                }

                // Invalid padding.
                for (const data of [
                    new Uint8Array(),
                    new Uint8Array([1, 2, 3]),
                    new Uint8Array([1, 2, 0]),
                    new Uint8Array([1, 2, 17]),
                    new Uint8Array([1, 2, 3, 2, 3]),
                ]) {
                    let invalid = false;

                    try {
                        Bytes.pkcs7Unpad(data);
                    } catch (e) {
                        invalid = e.message.includes("invalid PKCS#7 padding");
                    }

                    if (!invalid)
                        throw new Error("invalid padding should be rejected");
                }
            "#,
        )
        .await;
    }

    #[tokio::test]
    async fn aes128_cbc_encryption_and_decryption() {
        let js = runtime().await;

        run(
            &js,
            r#"
                const key = Bytes.fromHex("000102030405060708090a0b0c0d0e0f");
                const iv = Bytes.fromHex("101112131415161718191a1b1c1d1e1f");

                const plaintext = Bytes.fromUtf8("Hello, AES-128-CBC!");

                const encrypted = Crypto.aes128CbcEncrypt(
                    plaintext,
                    key,
                    iv
                );

                if (!(encrypted instanceof Uint8Array))
                    throw new Error("encryption should return Uint8Array");

                if (encrypted.length % 16 !== 0)
                    throw new Error("ciphertext should be block aligned");

                if (Bytes.toHex(encrypted) === Bytes.toHex(plaintext))
                    throw new Error("ciphertext should differ from plaintext");

                const decrypted = Crypto.aes128CbcDecrypt(
                    encrypted,
                    key,
                    iv
                );

                if (Bytes.toUtf8(decrypted) !== "Hello, AES-128-CBC!")
                    throw new Error("AES encryption/decryption roundtrip failed");

                // Empty plaintext must also be encrypted with PKCS#7 padding.
                const empty = Crypto.aes128CbcEncrypt(
                    new Uint8Array(),
                    key,
                    iv
                );

                if (empty.length !== 16)
                    throw new Error("empty plaintext should produce one block");

                if (Crypto.aes128CbcDecrypt(empty, key, iv).length !== 0)
                    throw new Error("empty plaintext roundtrip failed");

                // Invalid key length.
                let invalidKey = false;

                try {
                    Crypto.aes128CbcEncrypt(
                        plaintext,
                        new Uint8Array(15),
                        iv
                    );
                } catch (e) {
                    invalidKey = e.message.includes("16 byte key");
                }

                if (!invalidKey)
                    throw new Error("invalid AES key should be rejected");

                // Invalid IV length.
                let invalidIv = false;

                try {
                    Crypto.aes128CbcEncrypt(
                        plaintext,
                        key,
                        new Uint8Array(15)
                    );
                } catch (e) {
                    invalidIv = e.message.includes("16 byte IV");
                }

                if (!invalidIv)
                    throw new Error("invalid AES IV should be rejected");

                // Invalid ciphertext length.
                let invalidCiphertext = false;

                try {
                    Crypto.aes128CbcDecrypt(
                        new Uint8Array([1, 2, 3]),
                        key,
                        iv
                    );
                } catch (e) {
                    invalidCiphertext = e.message.includes("AES decryption failed");
                }

                if (!invalidCiphertext)
                    throw new Error("invalid ciphertext should be rejected");

                // Wrong key.
                let wrongKey = false;

                try {
                    Crypto.aes128CbcDecrypt(
                        encrypted,
                        new Uint8Array(16).fill(0xff),
                        iv
                    );
                } catch (e) {
                    wrongKey = e.message.includes("AES decryption failed");
                }

                if (!wrongKey)
                    throw new Error("wrong AES key should be rejected");
            "#,
        )
        .await;
    }

    #[tokio::test]
    async fn md5_hash() {
        let js = runtime().await;

        run(
            &js,
            r#"
                const hash = Crypto.md5(Bytes.fromUtf8("abc"));

                if (Bytes.toHex(hash) !== "900150983cd24fb0d6963f7d28e17f72")
                    throw new Error("incorrect MD5 hash");

                if (hash.length !== 16)
                    throw new Error("MD5 digest should be 16 bytes");

                if (Bytes.toHex(Crypto.md5(Bytes.fromUtf8(""))) !==
                    "d41d8cd98f00b204e9800998ecf8427e")
                    throw new Error("incorrect empty MD5 hash");
            "#,
        )
        .await;
    }

    #[tokio::test]
    async fn sha1_hash() {
        let js = runtime().await;

        run(
            &js,
            r#"
                const hash = Crypto.sha1(Bytes.fromUtf8("abc"));

                if (Bytes.toHex(hash) !==
                    "a9993e364706816aba3e25717850c26c9cd0d89d")
                    throw new Error("incorrect SHA-1 hash");

                if (hash.length !== 20)
                    throw new Error("SHA-1 digest should be 20 bytes");

                if (Bytes.toHex(Crypto.sha1(Bytes.fromUtf8(""))) !==
                    "da39a3ee5e6b4b0d3255bfef95601890afd80709")
                    throw new Error("incorrect empty SHA-1 hash");
            "#,
        )
        .await;
    }

    #[tokio::test]
    async fn sha256_hash() {
        let js = runtime().await;

        run(
            &js,
            r#"
                const hash = Crypto.sha256(Bytes.fromUtf8("abc"));

                if (Bytes.toHex(hash) !==
                    "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
                    throw new Error("incorrect SHA-256 hash");

                if (hash.length !== 32)
                    throw new Error("SHA-256 digest should be 32 bytes");

                if (Bytes.toHex(Crypto.sha256(Bytes.fromUtf8(""))) !==
                    "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855")
                    throw new Error("incorrect empty SHA-256 hash");
            "#,
        )
        .await;
    }

    #[tokio::test]
    async fn hmac_sha256() {
        let js = runtime().await;

        run(
            &js,
            r#"
                const key = Bytes.fromUtf8("key");
                const message = Bytes.fromUtf8(
                    "The quick brown fox jumps over the lazy dog"
                );

                const hash = Crypto.hmacSha256(message, key);

                if (Bytes.toHex(hash) !==
                    "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8")
                    throw new Error("incorrect HMAC-SHA256 hash");

                if (hash.length !== 32)
                    throw new Error("HMAC-SHA256 digest should be 32 bytes");

                // Empty message.
                const empty = Crypto.hmacSha256(
                    new Uint8Array(),
                    key
                );

                if (empty.length !== 32)
                    throw new Error("empty HMAC should return 32 bytes");

                // Empty key is valid for HMAC.
                const emptyKey = Crypto.hmacSha256(
                    message,
                    new Uint8Array()
                );

                if (emptyKey.length !== 32)
                    throw new Error("empty HMAC key should be supported");

                // Different keys must produce different digests.
                const other = Crypto.hmacSha256(
                    message,
                    Bytes.fromUtf8("another key")
                );

                if (Bytes.toHex(other) === Bytes.toHex(hash))
                    throw new Error("different keys should produce different HMACs");
            "#,
        )
        .await;
    }

    #[tokio::test]
    async fn bytes_and_crypto_are_available_as_global_namespaces() {
        let js = runtime().await;

        run(
            &js,
            r#"
                if (typeof Bytes !== "object")
                    throw new Error("Bytes namespace is not available");

                if (typeof Crypto !== "object")
                    throw new Error("Crypto namespace is not available");

                const byteFunctions = [
                    "fromHex",
                    "toHex",
                    "fromBase64",
                    "toBase64",
                    "fromUtf8",
                    "toUtf8",
                    "pkcs7Pad",
                    "pkcs7Unpad",
                ];

                const cryptoFunctions = [
                    "aes128CbcEncrypt",
                    "aes128CbcDecrypt",
                    "md5",
                    "sha1",
                    "sha256",
                    "hmacSha256",
                ];

                for (const name of byteFunctions) {
                    if (typeof Bytes[name] !== "function")
                        throw new Error("Missing Bytes." + name);
                }

                for (const name of cryptoFunctions) {
                    if (typeof Crypto[name] !== "function")
                        throw new Error("Missing Crypto." + name);
                }
            "#,
        )
        .await;
    }
}
