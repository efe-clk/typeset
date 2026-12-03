#metadata((
  title: "Kod renklendirme",
  date: datetime(year: 2026, month: 11, day: 14),
  summary: "Bloklar ve satır içi kod, açık ve koyu temayla renklendirilir.",
  tags: ("kod", "Typst"),
  categories: "rehber",
  series: "Temeller",
))<frontmatter>

#set text(lang: "tr")

Satır içi kod: `tfw build --strict`. Dili belirtilmiş satır içi kod da renklenir: ```rust let x = 5;```.

```rust
/// Bir sayfanın adresi.
fn url(dirs: &[&str], name: &str) -> String {
    let mut url = String::from("/");
    for dir in dirs {
        url.push_str(dir);
        url.push('/');
    }
    format!("{url}{name}/")
}
```

```python
def selamla(ad: str) -> str:
    # Bir yorum satırı
    return f"Merhaba, {ad}!"
```

```typ
#let selam(ad) = [Merhaba, #ad!]
#selam("dünya")
```

```html
<a href="/yazilar/" aria-current="page">Yazılar</a>
```

Renkler temanın `_code.css` dosyasındadır; `tfw highlight-css` ile üretilir.
