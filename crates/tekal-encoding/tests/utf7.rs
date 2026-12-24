//! UTF-7 编解码测试。
//!
//! UTF-7 的参考行为见 RFC 2152；本文件用确定性伪随机数做属性测试，
//! 不引入额外依赖。

use tekal_encoding::{decode, encode, Encoding};

/// 确定性伪随机数发生器（xorshift64*）。
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn next_below(&mut self, bound: u32) -> u32 {
        (self.next_u64() % u64::from(bound)) as u32
    }
}

/// 随机生成一个 Unicode 标量值字符串。
fn random_string(rng: &mut Rng, len: usize) -> String {
    let mut text = String::with_capacity(len);
    for _ in 0..len {
        let mut code = (rng.next_u64() as u32) & 0x0010_FFFF;
        while (0xD800..=0xDFFF).contains(&code) {
            code = (rng.next_u64() as u32) & 0x0010_FFFF;
        }
        // 标量值一定可以转成 char（已排除代理区且不超过 U+10FFFF）
        text.push(char::from_u32(code).expect("非法的 Unicode 标量值"));
    }
    text
}

#[test]
fn utf7_round_trip_property() {
    let mut rng = Rng::new(0x2545_F491_4F6C_DD1D);
    for _ in 0..2000 {
        let len = rng.next_below(24) as usize;
        let text = random_string(&mut rng, len);
        let bytes = encode(&text, Encoding::Utf7).expect("UTF-7 编码失败");
        let decoded = decode(&bytes, Encoding::Utf7).expect("UTF-7 解码失败");
        assert_eq!(decoded, text, "UTF-7 往返失败: {:?}", text);
    }
}

#[test]
fn utf7_classic_vector() {
    // 经典示例：紧跟 Base64 段的字面 '-' 必须写成 '--'
    let bytes = encode("Hi Mom -☺-", Encoding::Utf7).unwrap();
    assert_eq!(bytes, b"Hi Mom -+Jjo--");
    assert_eq!(
        decode(b"Hi Mom -+Jjo--", Encoding::Utf7).unwrap(),
        "Hi Mom -☺-"
    );
}

#[test]
fn utf7_plus_is_escaped() {
    assert_eq!(encode("+", Encoding::Utf7).unwrap(), b"+-");
    assert_eq!(decode(b"+-", Encoding::Utf7).unwrap(), "+");
    assert_eq!(encode("a+b", Encoding::Utf7).unwrap(), b"a+-b");
    assert_eq!(decode(b"a+-b", Encoding::Utf7).unwrap(), "a+b");
}

#[test]
fn utf7_ascii_passes_through() {
    assert_eq!(
        encode("Hello, world!\n", Encoding::Utf7).unwrap(),
        b"Hello, world!\n"
    );
    assert_eq!(
        decode(b"Hello, world!\n", Encoding::Utf7).unwrap(),
        "Hello, world!\n"
    );
}

#[test]
fn utf7_non_ascii_uses_base64_block() {
    let bytes = encode("日本語", Encoding::Utf7).unwrap();
    assert!(bytes.starts_with(b"+"));
    assert!(bytes.ends_with(b"-"));
    assert!(bytes.iter().all(|byte| {
        byte.is_ascii_alphanumeric() || *byte == b'+' || *byte == b'/' || *byte == b'-'
    }));
    assert_eq!(decode(&bytes, Encoding::Utf7).unwrap(), "日本語");
}

#[test]
fn utf7_long_base64_run_does_not_overflow() {
    // 单个 Base64 段包含数万个 UTF-16 码元，覆盖累加器需要反复提取码元的路径。
    let text = "日😀".repeat(16_384);
    let bytes = encode(&text, Encoding::Utf7).unwrap();
    assert!(bytes.len() > 100_000);
    assert_eq!(decode(&bytes, Encoding::Utf7).unwrap(), text);
}

#[test]
fn utf7_invalid_input_is_an_error() {
    // '+' 之后没有 Base64 字符
    assert!(decode(b"+", Encoding::Utf7).is_err());
    // 非 ASCII 的直接字节
    assert!(decode(&[0x2B, 0x80], Encoding::Utf7).is_err());
}
