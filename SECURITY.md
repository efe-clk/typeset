# Güvenlik politikası

## Güvenlik açığı bildirimi

Bir güvenlik açığı bulursanız herkese açık bir issue **açmayın**. Bunun yerine GitHub üzerinden özel bildirim gönderin:

- Depodaki **Security → Advisories → Report a vulnerability** bağlantısını kullanın (<https://github.com/efe-clk/typeset/security/advisories/new>).

Bildiriminizde mümkünse şunları ekleyin:

- Etkilenen Typeset sürümü (`typeset info`)
- Sorunu yeniden üreten en küçük örnek (`.typ`, `site.toml`, tema veya arşiv)
- Beklenen ve gözlenen davranış ile olası etki

## Güven modeli

Typeset'in neyi güvendiği kod olarak gördüğü, neyi sınırlandırdığı:

- **Sitenin kendi kaynakları ve ayarları:** `site.toml`, şablonlar, TypeScript betikleri ve `[hooks]` altındaki derleme kancaları site sahibinin güvendiği koddur. Kancalar kabuk (`sh`) olmadan ayrı süreç olarak çalışır ve yalnızca `TYPESET_*` ortam değişkenleriyle konuşur, ama sitenin klasöründe kullanıcının yetkileriyle çalışır. Güvenmediğiniz bir kancayı veya şablonu çalıştırmayın.
- **Temalar ve npm paketleri:** Kurulan temalar şablon, CSS ve TypeScript taşır; tema kanca tanımlayamaz. `typeset theme add` arşivlerde yol kaçışını (`../`), mutlak yolları, sembolik bağlantıları ve boyut/dosya sayısı sınırlarını (50 MB, 10.000 dosya) reddeder. `typeset install` paketlerin bütünlüğünü (`sha512`/`sha1`) denetler ve npm kurulum betiklerini (`postinstall` vb.) **hiç çalıştırmaz**.
- **Typst dosya erişimi:** Derleyici yalnızca proje kökünün içindeki dosyaları okuyabilir; sembolik bağlantı yoluyla proje dışına kaçış engellenir.
- **Üretilen HTML ve çıktılar:** HTML serileştiricisi tüm metin ve öznitelikleri kaçışlar (`raw-html` ve `html.elem` bilerek ham HTML yazar). Hazır [`deploy/Caddyfile`](deploy/Caddyfile) katı bir `Content-Security-Policy` (yalnızca `'self'`, satır içi betik yok) uygular. `typeset build` çıktı klasörünün güvenli olduğunu denetler ve üst/kök klasörlerin üzerine yazmayı reddeder.

## Desteklenen sürümler

Güvenlik düzeltmeleri yalnızca güncel ana sürümün en son küçük sürümüne (1.x) verilir.
