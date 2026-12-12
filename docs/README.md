# Typeset kullanım kılavuzu

*[English documentation →](en/README.md)*

`typeset`, Typst ile yazdığınız sayfalardan statik bir web sitesi üretir. Bu kılavuz siteyi kuran ve içeriğini yazan kişi içindir; programlama bilgisi gerekmez, Typst'i biraz bilmek yeter.

1. [Başlarken](getting-started.md): kurulum, ilk site, `typeset dev` ile çalışmak, siteyi derlemek.
2. [İçerik yazmak](content.md): sayfalar ve adresler, frontmatter, koleksiyonlar, etiketler ve kategoriler, taslaklar, görseller, matematik, kod, paketler, `@typeset/web`, çok dilli siteler.
3. [Yapılandırma](configuration.md): `site.toml`'un her ayarı, profiller ve ortam değişkenleri.
4. [Şablonlar ve temalar](templates.md): sayfa iskeleti, `default` teması, CSS, şablonlarda kullanılabilen veriler.
   [Temalar](themes.md): tema paketi (`theme.toml`), temaları kullanmak ve yazmak.
5. [TypeScript betikleri](scripts.md): tema ve sayfa betikleri, Typst'ten betiğe veri, npm paketleri, tür denetimi.
6. [Etkileşimli parçalar](islands.md): sayfaya yerleşen bileşenler (`island()`; TypeScript, Preact, React, Solid, Vue, Svelte, Web Components), ne zaman yüklenecekleri.
7. [Yayına almak](deploy.md): `dist/` klasörü, Docker ve Caddy, Coolify, ağsız derleme.
8. [Komutlar](commands.md): her komut ve seçenekleri.
9. [Typeset'i genişletmek](extending.md): derleme kancaları (kabuk betiği ya da TypeScript), şablonları genişletmek, hangi ihtiyaca hangi yol.
10. [Açık yüzey](reference/surface.md): sitelerin ve temaların güvenebileceği her şeyin listesi (kararlı / iç).
11. [Uyumluluk politikası](compatibility.md): 1.0+ SemVer sözü, Typst yükseltmeleri ve desteklenen platformlar.

Örnek olarak [`examples/showcase/`](../examples/showcase/) sitesine (hangi özelliğin nerede olduğu [README'sinde](../examples/showcase/README.md) yazılıdır) ve Typeset'in hazır `docs` temasıyla üretilmiş iki dilli belge sitesi [`examples/docs/`](../examples/docs/) örneğine bakın.

Tasarım kararları ve iç yapı için [ARCHITECTURE.md](ARCHITECTURE.md)'ye bakın.
