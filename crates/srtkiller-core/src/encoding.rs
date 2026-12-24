//! 编码检测与读写（对应原版 detectEncodingEx / readFileText / writeFileText / writeWithTarget）
use encoding_rs::{GBK, UTF_16BE, UTF_16LE, UTF_8};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EncInfo {
    pub encoding: String,
    pub confidence: f64,
}

/// 检测顺序与置信度语义保持原版口径：
/// 1. BOM → 1.0；2. 无 BOM 严格 UTF-8 → 0.9；3. chardetng 判为 GB 系 → 0.6；4. ANSI 兜底 → 0.3
pub fn detect_encoding(bytes: &[u8]) -> EncInfo {
    if bytes.len() >= 2 {
        if bytes[0] == 0xFF && bytes[1] == 0xFE {
            return EncInfo {
                encoding: "UTF-16LE".into(),
                confidence: 1.0,
            };
        }
        if bytes[0] == 0xFE && bytes[1] == 0xFF {
            return EncInfo {
                encoding: "UTF-16BE".into(),
                confidence: 1.0,
            };
        }
        if bytes.len() >= 3 && bytes[0] == 0xEF && bytes[1] == 0xBB && bytes[2] == 0xBF {
            return EncInfo {
                encoding: "UTF-8-BOM".into(),
                confidence: 1.0,
            };
        }
    }
    if std::str::from_utf8(bytes).is_ok() {
        return EncInfo {
            encoding: "UTF-8".into(),
            confidence: 0.9,
        };
    }
    let mut det = chardetng::EncodingDetector::new();
    det.feed(bytes, true);
    let guessed = det.guess(None, true);
    let name = guessed.name();
    if guessed == GBK || name.starts_with("GB") {
        return EncInfo {
            encoding: "GB18030".into(),
            confidence: 0.6,
        };
    }
    EncInfo {
        encoding: "ANSI".into(),
        confidence: 0.3,
    }
}

/// 按指定编码解码为 String，剥离开头 BOM(U+FEFF)
pub fn decode_bytes(bytes: &[u8], encoding: &str) -> String {
    let decoded = match encoding {
        "UTF-16LE" => UTF_16LE.decode(bytes).0.into_owned(),
        "UTF-16BE" => UTF_16BE.decode(bytes).0.into_owned(),
        "GB18030" | "GB2312" => GBK.decode(bytes).0.into_owned(),
        "ANSI" => {
            #[cfg(windows)]
            {
                GBK.decode(bytes).0.into_owned()
            }
            #[cfg(not(windows))]
            {
                UTF_8.decode_without_bom_handling(bytes).0.into_owned()
            }
        }
        "UTF-8-BOM" | "UTF-8" => UTF_8.decode(bytes).0.into_owned(),
        _ => UTF_8.decode(bytes).0.into_owned(),
    };
    let mut s = decoded;
    if s.starts_with('\u{feff}') {
        s.remove(0);
    }
    s
}

/// 检测 + 解码一步完成
pub fn decode_with_detection(bytes: &[u8]) -> (String, EncInfo) {
    let info = detect_encoding(bytes);
    let text = decode_bytes(bytes, &info.encoding);
    (text, info)
}

pub struct EncodeOptions<'a> {
    pub target_encoding: &'a str,
    pub orig_encoding: &'a str,
    pub keep_bom: bool,
    pub force_utf8_no_bom: bool,
}

/// 写出编码决策优先级（复刻 writeWithTarget / writeFileText）：
/// 1. target_encoding（保持原编码 / UTF-8 无 BOM / UTF-8 带 BOM）——最高优先级
/// 2. force_utf8_no_bom = true → 一律 UTF-8 无 BOM
/// 3. keep_bom = false 且原编码为 UTF-8 系 → 无 BOM
/// 4. 否则按原编码写回（UTF-16 保持字节序并带 BOM）
pub fn encode_text(text: &str, opts: &EncodeOptions) -> (Vec<u8>, String) {
    let utf8_bom = || {
        let mut v = Vec::with_capacity(text.len() + 3);
        v.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
        v.extend_from_slice(text.as_bytes());
        v
    };
    let utf8_no_bom = || text.as_bytes().to_vec();

    match opts.target_encoding {
        "utf8nobom" => return (utf8_no_bom(), "UTF-8".into()),
        "utf8bom" => return (utf8_bom(), "UTF-8-BOM".into()),
        _ => {}
    }
    if opts.force_utf8_no_bom {
        return (utf8_no_bom(), "UTF-8".into());
    }
    if !opts.keep_bom && (opts.orig_encoding == "UTF-8-BOM" || opts.orig_encoding == "UTF-8") {
        return (utf8_no_bom(), "UTF-8".into());
    }
    match opts.orig_encoding {
        "UTF-8-BOM" => (utf8_bom(), "UTF-8-BOM".into()),
        "UTF-8" => (utf8_no_bom(), "UTF-8".into()),
        "UTF-16LE" => {
            let mut v = vec![0xFF, 0xFE];
            for u in text.encode_utf16() {
                v.extend_from_slice(&u.to_le_bytes());
            }
            (v, "UTF-16LE".into())
        }
        "UTF-16BE" => {
            let mut v = vec![0xFE, 0xFF];
            for u in text.encode_utf16() {
                v.extend_from_slice(&u.to_be_bytes());
            }
            (v, "UTF-16BE".into())
        }
        "GB18030" | "GB2312" => {
            let (cow, _, _) = GBK.encode(text);
            (cow.into_owned(), "GB18030".into())
        }
        "ANSI" => {
            #[cfg(windows)]
            {
                let (cow, _, _) = GBK.encode(text);
                (cow.into_owned(), "ANSI".into())
            }
            #[cfg(not(windows))]
            {
                (utf8_no_bom(), "UTF-8".into())
            }
        }
        _ => (utf8_no_bom(), "UTF-8".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_boms_and_utf8() {
        assert_eq!(detect_encoding(&[0xFF, 0xFE, b'a', 0]).encoding, "UTF-16LE");
        assert_eq!(detect_encoding(&[0xFE, 0xFF, 0, b'a']).encoding, "UTF-16BE");
        assert_eq!(
            detect_encoding(&[0xEF, 0xBB, 0xBF, b'a']).encoding,
            "UTF-8-BOM"
        );
        let info = detect_encoding("你好".as_bytes());
        assert_eq!(info.encoding, "UTF-8");
        assert_eq!(info.confidence, 0.9);
    }

    #[test]
    fn detects_gb18030() {
        let (bytes, _, _) = GBK.encode("你好世界字幕测试");
        let info = detect_encoding(&bytes);
        assert_eq!(info.encoding, "GB18030");
        assert_eq!(info.confidence, 0.6);
        let decoded = decode_bytes(&bytes, &info.encoding);
        assert_eq!(decoded, "你好世界字幕测试");
    }

    #[test]
    fn roundtrip_matrix() {
        let text = "第一行字幕\nSecond line\n";
        for orig in ["UTF-8", "UTF-8-BOM", "UTF-16LE", "UTF-16BE", "GB18030"] {
            let opts = EncodeOptions {
                target_encoding: "",
                orig_encoding: orig,
                keep_bom: true,
                force_utf8_no_bom: false,
            };
            let (bytes, out_enc) = encode_text(text, &opts);
            let back = decode_bytes(&bytes, &out_enc);
            assert_eq!(back, text, "roundtrip failed for {orig}");
        }
    }

    #[test]
    fn target_and_flags_priority() {
        let base = EncodeOptions {
            target_encoding: "",
            orig_encoding: "GB18030",
            keep_bom: true,
            force_utf8_no_bom: false,
        };
        let (_, enc) = encode_text("abc", &base);
        assert_eq!(enc, "GB18030");
        let force = EncodeOptions {
            force_utf8_no_bom: true,
            ..base
        };
        let (bytes, enc) = encode_text("abc", &force);
        assert_eq!(enc, "UTF-8");
        assert_eq!(bytes, b"abc");
        let target = EncodeOptions {
            target_encoding: "utf8bom",
            ..base
        };
        let (bytes, enc) = encode_text("abc", &target);
        assert_eq!(enc, "UTF-8-BOM");
        assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF]);
        let nobom = EncodeOptions {
            target_encoding: "",
            orig_encoding: "UTF-8-BOM",
            keep_bom: false,
            force_utf8_no_bom: false,
        };
        let (bytes, enc) = encode_text("abc", &nobom);
        assert_eq!(enc, "UTF-8");
        assert_eq!(bytes, b"abc");
    }
}

#[cfg(test)]
mod stage4_tests {
    use super::*;

    #[test]
    fn utf16_roundtrips_keep_byte_order_bom() {
        let text = "第一行\nSecond line";
        let opts_le = EncodeOptions {
            target_encoding: "",
            orig_encoding: "UTF-16LE",
            keep_bom: true,
            force_utf8_no_bom: false,
        };
        let (b, enc) = encode_text(text, &opts_le);
        assert_eq!(&b[..2], &[0xFF, 0xFE]);
        assert_eq!(enc, "UTF-16LE");
        assert_eq!(detect_encoding(&b).encoding, "UTF-16LE");
        assert_eq!(decode_bytes(&b, &enc), text);
        let opts_be = EncodeOptions {
            target_encoding: "",
            orig_encoding: "UTF-16BE",
            keep_bom: true,
            force_utf8_no_bom: false,
        };
        let (b2, enc2) = encode_text(text, &opts_be);
        assert_eq!(&b2[..2], &[0xFE, 0xFF]);
        assert_eq!(detect_encoding(&b2).encoding, "UTF-16BE");
        assert_eq!(decode_bytes(&b2, &enc2), text);
    }

    #[test]
    fn gbk_encoding_and_decode_with_detection() {
        let text = "字幕测试：你好世界！";
        let opts = EncodeOptions {
            target_encoding: "",
            orig_encoding: "GB18030",
            keep_bom: true,
            force_utf8_no_bom: false,
        };
        let (b, enc) = encode_text(text, &opts);
        assert_eq!(enc, "GB18030");
        assert_eq!(decode_bytes(&b, &enc), text);
        let (decoded, info) = decode_with_detection(&b);
        assert_eq!(decoded, text);
        assert_eq!(info.encoding, "GB18030");
        assert!(info.confidence < 0.9);
    }

    #[test]
    fn bom_stripped_on_decode_and_no_bom_output() {
        let with_bom = [0xEF, 0xBB, 0xBF, b'a', b'b'];
        assert_eq!(decode_bytes(&with_bom, "UTF-8-BOM"), "ab");
        let opts = EncodeOptions {
            target_encoding: "",
            orig_encoding: "UTF-8-BOM",
            keep_bom: false,
            force_utf8_no_bom: false,
        };
        let (b, enc) = encode_text("ab", &opts);
        assert_eq!(enc, "UTF-8");
        assert_eq!(b, b"ab");
        let opts_bom = EncodeOptions {
            target_encoding: "utf8bom",
            orig_encoding: "UTF-8",
            keep_bom: false,
            force_utf8_no_bom: true,
        };
        let (b2, enc2) = encode_text("ab", &opts_bom);
        assert_eq!(enc2, "UTF-8-BOM");
        assert_eq!(&b2[..3], &[0xEF, 0xBB, 0xBF]);
    }

    #[test]
    fn unknown_encoding_falls_back_to_utf8() {
        let opts = EncodeOptions {
            target_encoding: "",
            orig_encoding: "KOI8-R",
            keep_bom: true,
            force_utf8_no_bom: false,
        };
        let (b, enc) = encode_text("abc", &opts);
        assert_eq!(enc, "UTF-8");
        assert_eq!(b, b"abc");
        assert_eq!(decode_bytes(b"abc", "UTf-16LE?"), "abc");
    }
}
