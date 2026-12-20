//! Minimal RFC 5322 / MIME writer.

/// Base64 with 76-character lines (MIME).
fn b64_lines(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(T[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out.as_bytes()
        .chunks(76)
        .map(|l| String::from_utf8_lossy(l).into_owned())
        .collect::<Vec<_>>()
        .join("\r\n")
}

/// Strip CR/LF so header injection is impossible.
fn header(v: &str) -> String {
    v.replace(['\r', '\n'], " ")
}

/// RFC 2047 encoded-word when the subject is not plain ASCII.
fn encoded(v: &str) -> String {
    let v = header(v);
    if v.is_ascii() {
        v
    } else {
        format!(
            "=?UTF-8?B?{}?=",
            b64_lines(v.as_bytes()).replace("\r\n", "")
        )
    }
}

fn mime_for(name: &str) -> &'static str {
    match name
        .rsplit('.')
        .next()
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("svg") => "image/svg+xml",
        Some("pdf") => "application/pdf",
        Some("txt") => "text/plain",
        _ => "application/octet-stream",
    }
}

/// Build the message. `attachments` are (file name, bytes).
pub fn build_eml(to: &str, subject: &str, body: &str, attachments: &[(String, Vec<u8>)]) -> String {
    let boundary = format!("{}-boundary-7f3a", cc_core::app::name());
    let mut s = format!(
        "X-Unsent: 1\r\nTo: {}\r\nSubject: {}\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=\"{boundary}\"\r\n\r\n",
        header(to),
        encoded(subject)
    );
    s.push_str(&format!("--{boundary}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n", b64_lines(body.as_bytes())));
    for (name, data) in attachments {
        let name = header(name).replace('"', "");
        s.push_str(&format!(
            "--{boundary}\r\nContent-Type: {}; name=\"{name}\"\r\nContent-Disposition: attachment; filename=\"{name}\"\r\nContent-Transfer-Encoding: base64\r\n\r\n{}\r\n",
            mime_for(&name),
            b64_lines(data)
        ));
    }
    s.push_str(&format!("--{boundary}--\r\n"));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_message() {
        let m = build_eml(
            "a@b.c\r\nBcc: evil@x",
            "Chart ✓",
            "Hi",
            &[("c.png".into(), vec![1, 2, 3])],
        );
        assert!(m.starts_with("X-Unsent: 1\r\n"));
        assert!(m.contains("To: a@b.c  Bcc: evil@x\r\n"));
        assert!(m.contains("Subject: =?UTF-8?B?"));
        assert!(m.contains("Content-Type: image/png; name=\"c.png\""));
        assert!(m.contains("AQID"));
        assert_eq!(b64_lines(b"hello"), "aGVsbG8=");
    }
}
