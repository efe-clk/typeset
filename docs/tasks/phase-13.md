# Faz 13 — Genişletme noktaları: kararlı yüzey + derleme kancaları

Ortak kurallar: [README.md](README.md). Önkoşul: Faz 12.

## Bağlam ve sınır (KR-11'in yeni hali)

CLAUDE.md bugün "No plugin system … Never add loading of external code" diyor. `PLAN.md`'deki karar: **in-process eklenti yine yok** (Rust/WASM/dinamik kütüphane yüklenmez). Genişletilebilirlik iki yolla sağlanır:

1. Belgelenmiş, kararlı **public yüzey**
2. `site.toml` `[hooks]` ile **ayrı süreç** olarak çalışan derleme kancaları (Typeset'in belleğine kod yüklenmez)

Bu fazın ilk commit'i, CLAUDE.md'deki "No plugin system" paragrafını ve `docs/ARCHITECTURE.md`'deki KR-11'i bu ayrımı açıkça yazacak şekilde günceller. Bu, projenin temel bir kuralını değiştirdiği için metni commit'lemeden önce sahibine göster.

## Adımlar

### 13.1 Public yüzey envanteri

- [x] `docs/reference/surface.md` (Türkçe): her satırda ad, tür, açıklama, `kararlı` / `iç`
  - `@typeset/web` işlevleri
  - Şablon değişkenleri, minijinja filtre ve işlevleri
  - `site.toml` anahtarlarının tamamı (`crates/typeset-site/src/config.rs`), frontmatter alanları
  - Dizin düzeni, çıkış kodları, ortam değişkenleri, CLI komutları
- [x] Tutarlılık testi: `config.rs`'teki her anahtar belgede var mı (eksikse test kırılır). Tam üretim gerekmez. Yapılan: `typeset-site/tests/surface.rs`; adlar koddan (serde'nin bilinmeyen-alan mesajı, `frontmatter_fields()`, `lib.typ`) okunur; `_collection.toml` ve `@typeset/web` de denetlenir

### 13.2 Derleme kancaları

```toml
[hooks]
pre_build  = ["scripts/fetch-data.sh"]
post_build = [["scripts/stats.sh", "--json"]]
post_page  = []
timeout    = 60

[env.development.hooks]
post_build = []
```

- [ ] Şema `config.rs`'e; bilinmeyen anahtar = hata (mevcut kural)
- [ ] Çalıştırma: `std::process::Command`, çalışma dizini site kökü, **kabuk kullanılmaz**. Dize = tek program yolu; argüman gerekiyorsa dizi biçimi
- [ ] Bağlam ortam değişkenleri: `TYPESET_ROOT`, `TYPESET_OUT` (kancanın yazacağı ara klasör), `TYPESET_DIST` (yalnızca `post_build`: derlenmiş çıktının salt okunur kopyası), `TYPESET_BASE_URL`, `TYPESET_ENV`, `TYPESET_DEV` (`1`/`0`), `TYPESET_CHANGED` (değişen dosyaların listesini tutan dosyanın yolu; `typeset dev` dışında boş)
- [ ] Sıfırdan farklı çıkış kodu = derleme hatası (kanca adı, çıkış kodu, stderr'in son 20 satırı); `--format json`'da da
- [ ] Zaman aşımı: varsayılan 60 sn
- [ ] `--no-hooks` bayrağı `build`, `check`, `dev`'e
- [ ] `typeset dev`: `pre_build` her yeniden derlemede, `post_build` her başarılı derlemeden sonra; kanca hatası tarayıcıdaki hata ekranında

### 13.3 Kanca çıktıları

- [ ] `TYPESET_OUT`'a yazılan dosyalar çıktıya eklenir; çıktı-çakışma ve bağlantı denetiminden geçer (Typeset'in ürettiği dosyanın üstüne yazmak = hata)
- [ ] Kancalar tanım sırasıyla, sıralı çalışır → deterministik
- [ ] Kanca çökmesi ya da zaman aşımı o kancanın hatası olur; `typeset dev` durmaz

### 13.4 TypeScript kancaları

- [ ] Kanca yolu `.ts` ile bitiyorsa Faz 9'daki `tsc` + `rolldown` hattıyla tek dosyaya derlenir (`.typeset/cache/hooks/`)
- [ ] **Çalıştırma kararı önce araştırılır, sahibine sorulur, sonra KR olarak yazılır.** Seçenekler: (a) sistemdeki `node`/`bun`/`deno`, yoksa açık hata; (b) gömülü JS motoru. Sahibinin "gereksiz iş yükü yok" kuralı gereği (a) varsayılan öneridir. Dikkat: Faz 9'un "Node.js gerekmez" sözü site betikleri içindir; kancalar için ayrı yazılmalı
- [ ] Tür tanımları: `typeset/hooks.d.ts` (`TYPESET_*`), `typeset create` iskeletinin `tsconfig.json`'una eklenir

### 13.5 Şablon genişletme kuralları

- [ ] `docs/extending.md`: kancalar, kararlı filtre listesi, tema/site makro ve parçaları, gömülü parçaların (`typeset/head.html`) ezilme yolu, öncelik sırası; güven modeli (kanca = site sahibinin güvendiği kod)

### 13.6 Testler ve örnek

- [ ] `crates/typeset-site/tests/hooks.rs`: başarılı kanca, başarısız kanca, zaman aşımı, çıktı çakışması, `--no-hooks`, profil ezmesi, sıra
- [ ] `cached_equals_clean.rs`'e kancalı senaryo
- [ ] Tekrarlanabilirlik: deterministik kancayla üç derleme bayt bayt aynı
- [ ] `examples/showcase`: `post_build` kancası örneği (`dist/stats.json` üreten kabuk betiği)

## Çıkış kriteri

Çekirdeğe dokunmadan derleme hattına dış bir adım eklenebiliyor, çıktısı denetimlerden geçiyor; `docs/reference/surface.md` hazır ve testle koddan kopmuyor.

## Kapsam dışı

Rust/WASM/dinamik kütüphane eklentisi, eklenti kayıt defteri, kancalara iç veri yapılarını (IR) açmak.
