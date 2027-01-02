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
