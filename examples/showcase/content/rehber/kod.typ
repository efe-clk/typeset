#metadata((
  title: "Kod",
  weight: 5,
  date: datetime(year: 2026, month: 11, day: 14),
  summary: "Kod blokları dile göre, açık ve koyu temaya uygun renklendirilir.",
  tags: ("kod", "Typst"),
  categories: "içerik",
))<frontmatter>

Satır içi kod: `typeset build --strict`. Dili belirtilmiş satır içi kod da renklenir: ```rust let x = 5;```.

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

```typ
#let selam(ad) = [Merhaba, #ad!]
#selam("dünya")
```

```toml
[build]
pdf = true
```

```html
<a href="/rehber/" aria-current="page">Rehber</a>
```

Renkler temanın `_code.css` dosyasındadır; başka bir renk şeması `typeset util highlight-css` ile üretilir.
