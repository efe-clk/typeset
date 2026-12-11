//! Slugs: URL-friendly names.

/// A URL-friendly name: lowercase, Turkish letters mapped to ASCII, other
/// letters and digits kept, everything else collapsed into `-`. Used for
/// heading ids and page URLs, so both follow the same rules. Empty if `text`
/// has no letters or digits.
pub fn slug(text: &str) -> String {
    let mut out = String::new();
    let mut pending_dash = false;
    for c in text.chars() {
        let mapped = match c {
            'ç' | 'Ç' => Some('c'),
            'ğ' | 'Ğ' => Some('g'),
            'ı' | 'I' | 'İ' => Some('i'),
            'ö' | 'Ö' => Some('o'),
            'ş' | 'Ş' => Some('s'),
            'ü' | 'Ü' => Some('u'),
            _ => None,
        };
        if let Some(m) = mapped {
            push_slug_char(&mut out, &mut pending_dash, m);
        } else if c.is_alphanumeric() {
            for lower in c.to_lowercase() {
                push_slug_char(&mut out, &mut pending_dash, lower);
            }
        } else {
            pending_dash = true;
        }
    }
    out
}

fn push_slug_char(out: &mut String, pending_dash: &mut bool, c: char) {
    if *pending_dash && !out.is_empty() {
        out.push('-');
    }
    *pending_dash = false;
    out.push(c);
}

#[cfg(test)]
mod tests {
    use super::slug;

    #[test]
    fn slugs() {
        assert_eq!(slug("Giriş Bölümü"), "giris-bolumu");
        assert_eq!(slug("İstanbul ve IĞDIR"), "istanbul-ve-igdir");
        assert_eq!(slug("  Hello, World!  "), "hello-world");
        assert_eq!(slug("Café 2.0"), "café-2-0");
        assert_eq!(slug("日本語"), "日本語");
        assert_eq!(slug("!!!"), "");
    }
}
