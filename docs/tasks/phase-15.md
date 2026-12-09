# Faz 15 — Bileşen modeli: TypeScript island ergonomisi

Ortak kurallar: [README.md](README.md). Önkoşul: Faz 14.

## Bağlam ve sınır

TS/TSX, npm, `script()`, `data()`, kod bölme ve `modulepreload` Faz 9'da tamam. Eksik olan: etkileşimli bir bileşeni sayfadaki bir yere bağlamanın kısa, standart yolu. **SSR/hydration yok**: yer tutucunun ilk HTML'i Typst'ten gelir, bileşen tarayıcıda bağlanır. CSP kuralı korunur: çalıştırılan satır içi betik yok (Faz 9.9).

## Hedef kullanım

```typst
#import "@typeset/web": island

#island("islands/counter.tsx", props: (start: 3), load: "visible")[
  Sayaç yükleniyor…
]
```

```ts
// assets/islands/counter.tsx
export interface Props { start: number }
export default function init(el: HTMLElement, props: Props) { /* ... */ }
```

## Adımlar

### 15.1 `island()` işaretleyicisi

- [ ] `@typeset/web`'e `island(script, props: (:), load: "load", body)`
- [ ] Çıktı: `<div data-island="<n>" data-load="…">…body…</div>` + `<script type="application/json">` (mevcut `data()` kaçışlama kodu kullanılır)
- [ ] Betik Faz 9.8'deki gibi yalnızca o sayfaya eklenir; aynı betiği kullanan birden çok island tek kez yüklenir
- [ ] Konumlu hatalar: olmayan betik, geçersiz `load`, JSON'a çevrilemeyen props

### 15.2 Typeset runtime

- [ ] Küçük, gömülü TypeScript modülü (hedef: küçültülmüş < 1 KB, testle denetlenir): `[data-island]`'ları bulur, betiği dinamik `import()` ile yükler, `default` dışa aktarımı `init(el, props)` olarak çağırır
- [ ] Yalnızca island içeren sayfalara eklenir; diğer sayfalarda sıfır bayt
- [ ] `init` hatası yakalanır, `console.error`'a yazılır, diğer island'lar etkilenmez; `typeset dev`'de hata ekranına da gider

### 15.3 Yükleme stratejileri

- [ ] `load` (DOMContentLoaded), `visible` (IntersectionObserver), `idle` (`requestIdleCallback`, yoksa `setTimeout`), `media(<sorgu>)` (`matchMedia`)
- [ ] `visible` island'ları için `modulepreload` yazılmaz

### 15.4 Çerçeve yardımcıları (isteğe bağlı)

- [ ] Preact, React ve Solid için bileşeni alıp `init(el, props)` döndüren ince sarmalayıcılar; kullanıcının `node_modules`'undaki kütüphaneyi kullanır, Typeset bunları paketlemez
- [ ] Kullanmayan siteye maliyeti sıfır

### 15.5 Props tür denetimi

- [ ] `typeset check` (tür denetimi açıkken): betiğin dışa aktardığı `Props`'a karşı Typst'ten gelen props denetlenir. Önerilen yöntem: props'tan geçici bir `.ts` üretip Faz 9.6'daki `tsc` çağrısına eklemek; hata Typst dosyasının satırına eşlenir
- [ ] `Props` dışa aktarılmamışsa denetim atlanır

### 15.6 Belgeler ve testler

- [ ] `docs/scripts.md`'ye "Island'lar" bölümü; `docs/reference/surface.md` güncel
- [ ] Anlık görüntü testleri (`island()` HTML çıktısı)
- [ ] Showcase'te `visible` ile yüklenen bir Preact island'ı
- [ ] Chromium uçtan uca test: island bağlanıyor, `visible` kaydırmadan önce yüklenmiyor, CSP ihlali yok
- [ ] Tekrarlanabilirlik: island'lı sayfa üç derlemede bayt bayt aynı

## Çıkış kriteri

Birkaç satırla TS/TSX bileşeni island olarak bağlanıyor, seçilen stratejiyle yükleniyor, props türü `typeset check`'te denetleniyor.

## Kapsam dışı

SSR, sunucuda bileşen çalıştırma, kısmi hydration, island'lar arası paylaşılan durum kütüphanesi, Vue/Svelte yardımcıları.
