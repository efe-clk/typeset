# typst-for-web

Typst (`.typ`) dosyalarından statik web sitesi üreten, Rust ile yazılmış bir araç.

> **Durum:** Geliştirme aşamasında. Henüz kullanılabilir bir sürüm yok.
> İlerleme için [PLAN.md](PLAN.md), mimari için [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Ne yapar?

- `.typ` sayfalarını sade ve semantik HTML'e çevirir.
- Matematik ve çizimleri SVG olarak sayfaya gömer.
- Koleksiyonları (ör. haberler) tarihe göre sıralar ve liste sayfası üretir.
- Typst Universe paketlerini (`#import "@preview/..."`) destekler.

## Komutlar (planlanan)

| Komut | Ne yapar |
|---|---|
| `tfw new <isim>` | Örnek bir site iskeleti oluşturur |
| `tfw build` | Siteyi `dist/` klasörüne üretir |
| `tfw dev` | Yerel sunucu açar; dosya değişince yeniden derler ve tarayıcıyı yeniler |

## Site yapısı (planlanan)

```
site.toml            # site adı, adres, dil, menü
content/             # .typ sayfalar; klasör yapısı = adres yapısı
content/haberler/    # koleksiyon örneği (liste sayfası otomatik)
templates/           # sayfa iskeleti (üst ve alt kısım)
static/              # css, resim, favicon (olduğu gibi kopyalanır)
```

Kurulum ve yeni sayfa ekleme adımları, ilk çalışan sürümle birlikte buraya eklenecek.
