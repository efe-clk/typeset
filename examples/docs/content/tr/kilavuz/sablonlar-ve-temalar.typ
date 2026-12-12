#metadata((
  title: "Şablonlar ve Temalar",
  summary: "Şablon arama sırası, hazır temalar, tema ayarları, kalıtım ve kilit dosyası.",
  weight: 30,
  translation_key: "templates-and-themes",
))<frontmatter>

#import "@typeset/theme:0.1.0": tip

= Şablon Arama Sırası

Şablonlar MiniJinja sözdizimini kullanır ve şu sırayla aranır:

+ Sitenin `templates/` klasörü
+ Etkin temanın `themes/<ad>/templates/` klasörü (`extends` varsa üst temalarla birlikte)
+ Typeset'in gömülü şablonları

Tema şablonunu kopyalamak yerine `@theme/` önekiyle genişletin; tema güncellemeleri değiştirmediginiz bloklara kendiliğinden yansır:

```jinja
{% extends "@theme/page.html" %}
{% block main %}
<p class="banner">Typeset 1.0 yayında!</p>
{{ super() }}
{% endblock %}
```

= Hazır Temalar

Typeset ağ gerektirmeden kurulabilen iki temayla gelir:

- `default`: blog ve rehber siteleri için ortalanmış okuma düzeni, seriler, ilgili sayfalar ve etiketler.
- `docs`: kenar menülü belge sitesi teması (bu sitede kullanılan), bölüm sıralaması, sağ içindekiler, arama, depo bağlantısı ve düzenleme bağlantısı.

```sh
typeset theme add docs
typeset theme info docs
typeset theme upgrade docs --dry-run
```

#tip(title: [Temanın Typst yardımcıları])[
  Temalar `typst/lib.typ` içinde yeniden kullanılabilir Typst yardımcıları sunabilir; sayfalar bunları `#import "@typeset/theme:0.1.0": note, tip, warning` ile kullanır.
]

= Tema Kilit Dosyası (`typeset.lock`)

Kurulan her tema kaynağı, sürümü, git commit özeti ve BLAKE3 özetiyle `typeset.lock` dosyasına yazılır. Hem `themes/` hem de `typeset.lock` git'e eklenir; bir dosyayı değiştirmek için tema klasörünü değil `typeset theme eject` komutunu kullanın.
