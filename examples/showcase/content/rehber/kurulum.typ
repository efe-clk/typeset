#import "../_ortak.typ": komut, gosterir
#import "@local/guide-kit:0.1.0": callout, key

#metadata((
  title: "Kurulum",
  weight: 1,
  date: datetime(year: 2026, month: 12, day: 4),
  summary: "tfw'yi kurmak ve ilk siteyi açmak.",
  tags: ("kurulum", "komutlar"),
  categories: "başlangıç",
  series: "İlk adımlar",
  translation_key: "install",
))<frontmatter>

#gosterir[kod blokları][tanım listesi][sitenin paylaşılan `_ortak.typ` dosyası][çeviri bağlantısı]

= Hazır program

Linux ve macOS'ta:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/efe-clk/typst-for-web/releases/latest/download/tfw-cli-installer.sh | sh
```

Windows'ta (PowerShell):

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/efe-clk/typst-for-web/releases/latest/download/tfw-cli-installer.ps1 | iex"
```

Program `~/.tfw/bin` klasörüne kurulur. Docker kullanıyorsanız kurmanız gerekmez: `ghcr.io/efe-clk/tfw` imajı hazırdır (#link("/rehber/yayin/")[Yayına almak]).

= İlk site

/ #raw("tfw new sitem --lang tr"): Türkçe örnek metinlerle yeni bir site açar.
#komut("tfw dev")[Siteyi `http://localhost:1111` adresinde gösterir; dosyayı kaydettiğinizde sayfa yenilenir.]
#komut("tfw build")[Siteyi `dist/` klasörüne derler.]
#komut("tfw doctor")[Kurulumu ve siteyi denetler.]

#callout(title: "Kısayol")[`tfw dev` çalışırken durdurmak için #key[Ctrl] + #key[C].]
