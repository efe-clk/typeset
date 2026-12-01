# typst-for-web — Mimari

> Durum: Aşama 0 (araştırma) tamamlandı. Typst sürümü: **0.15.1** (crates.io'daki en güncel kararlı sürüm, 2026-07-17).
> Bu belgedeki kritik varsayımlar küçük bir prototiple doğrulandı (bkz. [Doğrulama](#doğrulama)).

## 1. Amaç

`.typ` dosyalarından **semantik, temiz HTML** üreten statik site aracı (`tfw`).
Typst'in deneysel HTML çıktısı (`typst-html`) **kullanılmaz**; HTML'i biz üretiriz.
HTML'de ifade edilemeyen parçalar (matematik, çizim) Typst'in normal layout'uyla
SVG'ye çevrilip gömülür.

## 2. Bileşenler

| Crate | Sorumluluk |
|---|---|
| `tfw-core` | `World` implementasyonu, kendi derleme döngümüz, realize edilmiş Content → HTML, SVG yedeği, syntax highlighting, frontmatter okuma |
| `tfw-site` | `site.toml`, `content/` taraması, URL üretimi, koleksiyonlar, minijinja şablonları, `static/` kopyalama, `dist/` yazımı |
| `tfw-cli` | `tfw new`, `tfw build`, `tfw dev` (dosya izleme + yerel sunucu + live reload) |

Kullanılan Typst crate'leri (hepsi `=0.15.1` ile sabit):

| Crate | Neden |
|---|---|
| `typst-library` | `World`, `Content`, elemanlar, `Engine`, `Routines`, introspection |
| `typst-syntax` | Kaynak dosyaları, `FileId`, syntax highlighting (`highlight`) |
| `typst-eval` | `.typ` → `Module` (değerlendirme) |
| `typst-realize` | Show/set kurallarını uygulama (realization) |
| `typst-layout` | Yalnızca SVG yedeği için layout |
| `typst-svg` | Frame → SVG |
| `typst-kit` | Dosya, font (gömülü + sistem), Typst Universe paket indirme, dosya izleyici |

`typst` (ön yüz crate'i) ve `typst-html` **bağımlılık ağacında yer almaz.**

## 3. Veri akışı

```mermaid
flowchart TD
    A[content/**/*.typ] --> W[TfwWorld<br/>dosya · font · paket]
    W --> E[typst-eval<br/>eval → Content]
    E --> L{Derleme döngüsü<br/>en fazla 5 tur}
    L --> R[realize<br/>Target::Html, kendi Routines'imiz]
    R --> C[Converter<br/>eleman → HTML düğümü]
    C -->|TagElem| I[ElementIntrospector]
    I -->|sayaçlar, query, frontmatter| L
    C -->|desteklenmeyen eleman| S[layout_frame → typst-svg]
    S --> C
    C --> P[PageOutput<br/>body HTML + frontmatter]
    P --> T[tfw-site<br/>koleksiyonlar · minijinja şablonu]
    T --> D[dist/]
    ST[static/] --> D
```

## 4. Teknik bulgular (Aşama 0 soruları)

### 4.1 `World` nasıl yazılır?
`typst_library::World` trait'i 7 metot ister: `library`, `book`, `main`, `source`, `file`, `font`, `today`.
- **Dosyalar:** `typst-kit::files` (`FileStore`, `FsRoot`) proje köküne göre dosya okur ve önbelleğe alır.
- **Fontlar:** `typst-kit::fonts::FontStore` + `embedded()` (Libertinus, New Computer Modern, DejaVu Sans Mono) ve isteğe bağlı `scan()` ile `fonts/` klasörü. Fontlar yalnızca SVG yedeği için gerekir.
- **Paketler:** `typst-kit::packages::UniversePackages` `@preview/...` paketlerini indirir ve yerel önbelleğe koyar (`universe-packages` + `system-downloader` özellikleri).
- **Tarih:** `typst-kit::datetime` (`datetime` özelliği).

Tek bir `World` tüm site için ömür boyu tutulur, her sayfa için yalnızca `main` değiştirilir; fontlar ve paketler sayfalar arasında paylaşılır.

### 4.2 typst-html olmadan realize edilmiş Content'e nasıl ulaşılır?
Anahtar bulgu: Typst'in derleme hattı tamamen açık arayüzlerle kurulu.

1. **Kendi `Output` tipimiz:** `typst_library::foundations::Output` trait'i (`target`, `create`, `introspector`) dışarıdan implement edilebilir. `target()` = `Target::Html` (böylece `#context target()` "html" döner ve sayfa kuralları yok sayılır).
2. **Kendi `Routines` tablomuz:** `LibraryBuilder::from_routines(&ROUTINES)` ile kütüphaneyi kendi fonksiyon tablomuzla kurarız. Bu tabloda **typst-html'in native show kuralları yoktur**; yalnızca `typst_layout::register` (Paged hedefi, SVG yedeği için) vardır.
3. `realize` bir eleman için kullanıcı show kuralı da native kural da bulamazsa elemanı **olduğu gibi bırakır**. Sonuç: kullanıcının `show`/`set` kuralları uygulanmış, ama `HeadingElem`, `ListElem`, `RawElem`… gibi semantik elemanları korunmuş düz bir `(Content, StyleChain)` listesi.
4. Elemanın gövdesi (`body`) için `realize` tekrar çağrılır: blok için `RealizationKind::Fragment`, paragraf içi için `RealizationKind::Par`.
5. **Derleme döngüsü:** `typst::compile`'daki ~60 satırlık döngüyü kendimiz yazarız: `eval` → `create` → introspector stabilize olana kadar (en fazla 5 tur) tekrar.
6. **Introspector:** `ElementIntrospectorBuilder` herkese açık. Gezinti sırasında karşılaşılan her `TagElem` builder'a verilir; `finalize()` sorgu, sayaç, etiket desteği olan hazır bir introspector döndürür.

### 4.3 `#metadata(...)<frontmatter>` nasıl okunur?
Derleme bitince introspector'dan `query_label(Label::new("frontmatter"))` → `MetadataElem` → `value` alanı (`Value::Dict`). Bu `serde_json::Value`'ya çevrilip şablonlara verilir. Typst `datetime` değerleri ISO tarih string'ine dönüştürülür.

### 4.4 Tek bir eleman SVG yedeği için nasıl render edilir?
`engine.library.routines.layout_frame` çağrılır: style zincirine `TargetElem::target = Paged` eklenir, bölge sonsuz boyutludur (`Region::new(Size::splat(Abs::inf()), …)`). Çıkan `Frame` bir `Page`'e sarılıp `typst_svg::svg` ile SVG string'ine çevrilir. (typst-html'in `html.frame` için yaptığı şeyin aynısı.)

## 5. Eleman → HTML eşleme tablosu

| Typst elemanı | HTML | Not |
|---|---|---|
| `heading` | `<h1>`–`<h6>` | Seviye 1 → `<h1>`… 6'dan derinse `<h6>`. Etiket varsa `id` |
| `par` | `<p>` | |
| `strong` | `<strong>` | |
| `emph` | `<em>` | |
| `text`, `space`, `linebreak` | metin, boşluk, `<br>` | Metin HTML-escape edilir |
| `smartquote` | `“ ” ‘ ’` | Dile göre |
| `list` / `list.item` | `<ul><li>` | |
| `enum` / `enum.item` | `<ol><li>` | `start` ve özel numara desteklenir |
| `terms` | `<dl><dt><dd>` | |
| `link` | `<a href>` | İç bağlantılar (`<etiket>`) → `#id` |
| `ref` | `<a href="#id">` | Metin Typst'in ürettiği (ör. "Şekil 1") |
| `raw` (inline) | `<code>` | |
| `raw` (blok) | `<pre><code class="language-x">` | Highlighting: `<span class="typ-…">`, renk CSS'ten |
| `table` | `<table><thead><tbody><tr><th/td>` | `colspan`/`rowspan`; `table.header` → `<thead>` |
| `figure` | `<figure>` + `<figcaption>` | |
| `image` | `<img src alt>` | Dosya `dist/`'e kopyalanır; SVG/PNG/JPG/GIF/WebP |
| `quote` | `<blockquote>` / `<q>` | `block: true` → blockquote, atıf → `<cite>` |
| `footnote` | `<sup><a>` + sayfa sonunda `<section class="footnotes"><ol>` | |
| `outline` | `<nav class="toc"><ol>` | Başlıklardan iç içe liste |
| `line` (yatay) | `<hr>` | Yalnızca tam genişlikte yatay çizgi |
| `box`, `block`, `align`, `pad`… | gövdesi işlenir, sarmalayıcı yok | Görsel stil kaybolur (bilinçli) |
| `math.equation` | `<span class="math">` / `<div class="math">` + **SVG** | Yedek plan |
| `rect`, `circle`, `curve`, `grid`, `place`, `stack`, `rotate`… | **SVG** | Yedek plan |
| bilinmeyen eleman | **SVG** + uyarı | |
| `metadata`, `counter.update`, `state.update` | hiçbir şey | Yalnızca introspection |
| `pagebreak`, `colbreak`, `page` set kuralı | yok sayılır | Uyarı verilir |

## 6. Kararlar (ADR)

### ADR-1: typst-html yerine kendi HTML katmanımız
- **Bağlam:** `typst-html` deneysel; çıktısı her sürümde değişebilir.
- **Karar:** Kendi `Output` + `Routines` + converter'ımızı yazarız. `typst-html` bağımlılık ağacında yoktur.
- **Sonuç:** HTML çıktısını tamamen biz kontrol ederiz. Bedel: ~1500 satırlık converter'ı biz yazarız ve bakımını yaparız.

### ADR-2: Typst sürümü tam sabitlenir (`=0.15.1`)
- **Bağlam:** Kullandığımız arayüzler (`Routines`, `Engine`, `realize`, `ElementIntrospectorBuilder`) **public ama kararlılık garantisi yok**; ara sürümlerde değişebilirler.
- **Karar:** Tüm `typst-*` crate'leri `=0.15.1`. Typst'e dokunan kod tek modülde toplanır (`tfw-core::engine`). Güncelleme ayrı, bilinçli bir iş olarak yapılır; snapshot testleri neyin değiştiğini gösterir.

### ADR-3: Hedef `Target::Html`
- **Karar:** Realization `Target::Html` ile yapılır. Böylece paketler ve kullanıcı kodu `target()` ile HTML'e özel davranabilir; `page` ayarları uyarıyla yok sayılır.
- **Sonuç:** Typst'in `html` modülü (`html.elem`, `html.frame`) **kullanılamaz** (o modül typst-html'den gelir). İhtiyaç olursa ileride kendi `tfw` modülümüzü sunarız (ör. ham HTML).

### ADR-4: Semantik önce, görsel stil CSS'ten
- **Karar:** `set text(fill: red)`, `set text(size: …)` gibi görsel ayarlar HTML'e taşınmaz; görünüm tamamen sitenin CSS'inden gelir. Inline `style=` üretilmez.
- **Sonuç:** Temiz HTML. Typst'teki görsel düzenin birebir korunması gereken yerler SVG yedeğiyle çözülür.

### ADR-5: SVG yedeği gömülü (inline) SVG
- **Karar:** Matematik ve desteklenmeyen elemanlar inline `<svg>` olarak gömülür; boyutu `em` cinsinden verilir ki metinle ölçeklensin. Matematik için `aria-label` olarak kaynak Typst kodu eklenir.
- **Alternatif:** Ayrı `.svg` dosyası + `<img>`. Daha az sayfa boyutu ama renk/erişilebilirlik daha zor. İleride seçenek olabilir.

### ADR-6: Syntax highlighting `typst-syntax` yerine `syntect`
- **Karar:** Typst kodu için `typst_syntax::highlight`, diğer diller için `syntect` (CSS sınıflı çıktı, `ClassStyle::SpacedPrefixed`). Renkler tema CSS dosyasında.

### ADR-7: Şablon motoru minijinja
- **Karar:** `minijinja` (Jinja2 sözdizimi, saf Rust, hızlı). Şablona `site`, `page` (frontmatter + `content` HTML), `collections` verilir.

### ADR-8: `tfw dev` için dosya izleme + küçük HTTP sunucusu
- **Karar:** Dosya izleme `notify` (typst-kit `watcher` da olabilir), sunucu `tiny_http`/`axum`; live reload için sayfaya küçük bir script enjekte edilir (Server-Sent Events). Yalnızca `dev` modunda.

## 7. Riskler

| Risk | Etki | Önlem |
|---|---|---|
| Typst iç API'leri yeni sürümde değişir | Güncellemede derleme kırılır | ADR-2: tam sürüm sabitleme, tek modülde izolasyon, snapshot testleri |
| Bazı paketler typst-html'e özel (`html.*`) kullanır | O paket çalışmaz | Hata mesajı net olur; çoğu paket (ör. matematik, tablo yardımcıları) etkilenmez |
| Görsel stil kaybı (renk, boyut) | Yazar beklediğini görmeyebilir | Belgelenir; SVG yedeği veya CSS sınıfı (ileride `tfw.class`) ile çözülür |
| Derleme bellek kullanımı | Küçük sunucuda Docker build zorlanabilir | Çok aşamalı Dockerfile; build aşamasında `-j` sınırı |

## 8. Doğrulama

Aşama 0'da küçük bir prototip (`typst-*` 0.15.1, typst-html olmadan) şunları doğruladı:

- `= Başlık` → realize sonrası `HeadingElem` olarak kaldı (native kural yok, semantik korundu).
- `#show heading.where(level: 2): set text(fill: red)` → kullanıcı kuralı uygulandı (stil zincirinde renk görüldü).
- `#context counter(heading).final()` → doğru değer (`1`), döngü 3 turda stabilize oldu. Yani introspection çalışıyor.
- `$e^(i pi) + 1 = 0$` → `layout_frame` + `typst_svg::svg` ile geçerli SVG üretildi.
- `#metadata((title: …, date: datetime(…)))<frontmatter>` → `query_label` ile sözlük olarak okundu.
