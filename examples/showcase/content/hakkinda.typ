#import "@typeset/web:0.1.0": site, page-link

#metadata((
  title: "Hakkında",
  summary: "Bu rehber neden var ve nasıl yapıldı.",
  translation_key: "about",
))<frontmatter>

#site.title, tfw'nin kullanım rehberi ve aynı zamanda örnek sitesidir. tfw'ye eklenen her özellik burada bir sayfada kullanılır; derleme testleri de bu siteyi `--strict` ile derler, yani burada uyarı veren bir şey yayına giremez.

= Kim yazdı?

Siteyi #site.author yazdı. Kaynak kodu #link(site.extra.repository)[GitHub'da].

= Bu sitede ne nerede?

/ Rehber: Ağırlığa (`weight`) göre sıralı bir koleksiyon: #page-link("rehber/index.typ")[rehber].
/ Haberler: Tarihe göre sıralı, sayfalanan ve beslemesi olan bir koleksiyon: #page-link("haberler/index.typ")[haberler].
/ İngilizce: `content/en/` altındaki sayfalar, çevirileriyle bağlı.
/ Tema: Depodaki `default` teması; site yalnızca alt bilgiyi ve birkaç CSS kuralını değiştirir.
