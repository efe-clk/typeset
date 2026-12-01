# Yol Planı

Mimari ayrıntılar: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)

Her adım bitince: `cargo build`, `cargo test`, `cargo clippy -- -D warnings` temiz geçer ve küçük bir commit atılır.

## Aşama 0 — Araştırma ve mimari ✅

- [x] Typst 0.15.1 kaynak kodunun incelenmesi
- [x] Prototiple doğrulama (realize, introspection, frontmatter, SVG)
- [x] `docs/ARCHITECTURE.md`

## Aşama 1 — MVP

### 1.1 İskelet
- [ ] Cargo workspace: `crates/tfw-core`, `crates/tfw-site`, `crates/tfw-cli`
- [ ] Typst crate'leri `=0.15.1` ile sabitlenir
- [ ] Boş `tfw` komutu çalışır (`tfw --help`)

### 1.2 Derleme çekirdeği (`tfw-core`)
- [ ] `TfwWorld`: dosya, gömülü fontlar, tarih
- [ ] Kendi `Routines` + `Output` + derleme döngüsü
- [ ] Hata mesajlarının dosya/satır bilgisiyle gösterilmesi

### 1.3 Content → HTML
- [ ] Temel: `heading`, `par`, `text`, `strong`, `emph`, `linebreak`, `smartquote`
- [ ] Listeler: `list`, `enum`, `terms`
- [ ] `link`, `ref`, etiketler → `id`
- [ ] `raw` (inline ve blok)
- [ ] `table`, `figure`, `image`, `quote`
- [ ] `footnote`, `outline`
- [ ] Her eleman için `insta` snapshot testi

### 1.4 SVG yedeği
- [ ] `math.equation` → inline SVG
- [ ] Desteklenmeyen elemanlar → SVG + uyarı

### 1.5 Frontmatter
- [ ] `#metadata(...)<frontmatter>` okunur, JSON'a çevrilir

### 1.6 Syntax highlighting
- [ ] Typst kodu ve diğer diller için CSS sınıflı çıktı
- [ ] Örnek tema CSS dosyası

### 1.7 Site (`tfw-site`)
- [ ] `site.toml` okuma
- [ ] `content/` taraması, klasör yapısı = URL yapısı
- [ ] minijinja şablonları
- [ ] `static/` kopyalama, `dist/` yazımı
- [ ] Koleksiyonlar: tarihe göre sıralı liste sayfası

### 1.8 Paketler
- [ ] `#import "@preview/..."` Typst Universe'ten indirilir ve önbelleğe alınır

### 1.9 CLI
- [ ] `tfw build`
- [ ] `tfw new <isim>`
- [ ] `tfw dev`: yerel sunucu, dosya izleme, live reload

### 1.10 Örnek site ve dağıtım
- [ ] `examples/romlab/`: ana sayfa, haberler koleksiyonu, hakkında
- [ ] `Dockerfile`: örnek siteyi derler, Caddy ile sunar
- [ ] README: kurulum, komutlar, site yapısı, yeni sayfa ekleme

## Aşama 2 — MVP sonrası

- [ ] sitemap.xml
- [ ] RSS
- [ ] Open Graph etiketleri
- [ ] 404 sayfası
- [ ] Tema desteği
- [ ] Artımlı (incremental) derleme
