//! The phase 4 acceptance test for the page cache: after every kind of
//! change to a site, a build that uses the cache gives exactly what a clean
//! build gives — every output byte, every error and every warning.
//!
//! And its phase 11 twin (11.3) for `typeset dev`: builds that keep the
//! renders in memory ([`Reuse`]) and make the search index later, as
//! `typeset dev` does, serve exactly what a clean build gives.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use typeset_site::build::Build;
use typeset_site::output::OutputFile;
use typeset_site::reuse::Reuse;
use typeset_site::search::is_search_file;
use typeset_site::site::{SearchIndex, SiteAsset};
use typeset_site::{LoadOptions, Site, SiteOptions};

/// 2027-01-01: after every date in the blog.
const NOW: i64 = 1_798_761_600;

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// The options of `typeset build` (`dev` false) or `typeset dev`.
fn options(cache: bool, dev: bool) -> SiteOptions {
    SiteOptions {
        config: LoadOptions {
            default_profile: if dev { "development" } else { "production" }.into(),
            ..LoadOptions::default()
        },
        // Only to download TypeScript the first time.
        offline: false,
        now: Some(NOW),
        cache,
        dev,
        hooks: true,
        ..SiteOptions::default()
    }
}

fn load(root: &Path, options: &SiteOptions) -> Site {
    Site::load(root, options).unwrap_or_else(|err| panic!("{err}"))
}

fn build(root: &Path, cache: bool) -> Build {
    load(root, &options(cache, false)).build()
}

/// Every output file's bytes.
fn bytes(files: &BTreeMap<String, OutputFile>) -> BTreeMap<String, Vec<u8>> {
    files
        .iter()
        .map(|(path, file)| {
            let bytes = match file {
                OutputFile::Page { html, .. } => html.as_bytes().to_vec(),
                OutputFile::Data(data) => data.to_vec(),
                OutputFile::Copy(source) => fs::read(source).unwrap(),
            };
            (path.clone(), bytes)
        })
        .collect()
}

fn messages(diags: &[typeset_typst::Diagnostic]) -> Vec<String> {
    diags.iter().map(|d| format!("{d:?}")).collect()
}

/// Everything a build produced: every output file's bytes, the errors and
/// the warnings.
fn everything(build: &Build) -> (BTreeMap<String, Vec<u8>>, Vec<String>, Vec<String>) {
    let files = build
        .output
        .as_ref()
        .map(|output| bytes(&output.files))
        .unwrap_or_default();
    (files, messages(&build.errors), messages(&build.warnings))
}

/// Requires the same files, byte for byte.
fn same_files(step: &str, got: &BTreeMap<String, Vec<u8>>, clean: &BTreeMap<String, Vec<u8>>) {
    assert_eq!(
        got.keys().collect::<Vec<_>>(),
        clean.keys().collect::<Vec<_>>(),
        "{step}: different files"
    );
    for (path, bytes) in clean {
        assert!(
            got[path] == *bytes,
            "{step}: `{path}` differs\n--- got:\n{}\n--- clean:\n{}",
            String::from_utf8_lossy(&got[path]),
            String::from_utf8_lossy(bytes)
        );
    }
}

/// Builds with and without the cache and requires the same result; returns
/// how many pages came from the cache.
fn check(root: &Path, step: &str) -> u64 {
    let cached = build(root, true);
    let clean = build(root, false);
    let (cached_files, cached_errors, cached_warnings) = everything(&cached);
    let (clean_files, clean_errors, clean_warnings) = everything(&clean);
    same_files(step, &cached_files, &clean_files);
    assert_eq!(cached_errors, clean_errors, "{step}: errors");
    assert_eq!(cached_warnings, clean_warnings, "{step}: warnings");
    assert_eq!(clean.cached, 0);
    cached.cached
}

/// What `typeset dev` keeps between builds: the renders, and what it serves.
#[derive(Default)]
struct Dev {
    reuse: Reuse,
    served: BTreeMap<String, OutputFile>,
}

impl Dev {
    /// Builds as `typeset dev` does after a change and requires that what it
    /// then serves, once the search index is made, is what a clean build
    /// gives; a failed build must fail the same way. Returns how many
    /// pages were rendered from memory.
    fn check(&mut self, root: &Path, step: &str) -> usize {
        let site = load(root, &options(true, true));
        let previous: Vec<SiteAsset> = self
            .served
            .iter()
            .filter(|(path, _)| is_search_file(path))
            .filter_map(|(path, file)| match file {
                OutputFile::Data(data) => Some(SiteAsset {
                    url: format!("/{path}"),
                    data: data.clone(),
                }),
                _ => None,
            })
            .collect();
        let mut built = site.build_with(SearchIndex::Later(previous), Some(&self.reuse));
        let clean = load(root, &options(false, true)).build_with(SearchIndex::Now, None);
        assert_eq!(
            messages(&built.errors),
            messages(&clean.errors),
            "{step}: errors"
        );
        assert_eq!(
            messages(&built.warnings),
            messages(&clean.warnings),
            "{step}: warnings"
        );
        if !built.succeeded() {
            return self.reuse.reused();
        }
        let mut served = built.output.take().unwrap().files;
        // The index made later replaces the one served meanwhile.
        if let Some(pending) = built.pending_search.take() {
            let index = pending.run().unwrap();
            served.retain(|path, _| !is_search_file(path));
            for asset in index {
                served.insert(
                    asset.url.trim_start_matches('/').to_owned(),
                    OutputFile::Data(asset.data),
                );
            }
        }
        same_files(step, &bytes(&served), &everything(&clean).0);
        self.served = served;
        self.reuse.reused()
    }
}

/// A change to the site at a root.
type Change = Box<dyn Fn(&Path)>;

fn edit(root: &Path, path: &str, change: impl FnOnce(String) -> String) {
    let path = root.join(path);
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, change(text)).unwrap();
}

/// The blog test site in `dir`, with a page that reads the site settings,
/// a stylesheet and a script.
fn blog(dir: &Path) -> PathBuf {
    let root: PathBuf = dir.join("blog");
    copy(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/sites/blog"),
        &root,
    );
    // A page that reads the site settings and may be cached, so that a
    // change of the settings must invalidate it.
    fs::write(
        root.join("content/kunye.typ"),
        "#import \"@typeset/web:0.1.0\": site\n#metadata((title: \"Künye\"))<frontmatter>\n\
         #site.title — #site.extra.author",
    )
    .unwrap();
    fs::create_dir_all(root.join("assets/css")).unwrap();
    fs::write(root.join("assets/css/site.css"), "p { margin: 7px }\n").unwrap();
    fs::create_dir_all(root.join("assets/js")).unwrap();
    fs::write(
        root.join("assets/js/main.ts"),
        // A module: its `name` is its own, not the DOM's global `name`.
        "const name: string = \"blog\";\ndocument.title += name;\nexport {};\n",
    )
    .unwrap();
    // Build hooks: one makes a page from a file, one counts the pages.
    fs::create_dir_all(root.join("hooks")).unwrap();
    fs::write(root.join("hooks/gen.txt"), "Kancanın metni.\n").unwrap();
    script(
        &root.join("hooks/gen.sh"),
        "#!/bin/sh\nset -e\n\
         { echo '#metadata((title: \"Üretilen\"))<frontmatter>'; cat hooks/gen.txt; } \
         > content/uretilen.typ\n\
         echo '{\"from\": \"pre_build\"}' > \"$TYPESET_OUT/pre.json\"\n",
    );
    script(
        &root.join("hooks/stats.sh"),
        "#!/bin/sh\nset -e\n\
         find \"$TYPESET_DIST\" -name '*.html' | wc -l | tr -d ' ' > \"$TYPESET_OUT/pages.txt\"\n",
    );
    themes(&root);
    data(&root);
    relations(&root);
    edit(&root, "site.toml", |t| {
        t + "\n[hooks]\npre_build = [\"hooks/gen.sh\"]\npost_build = [\"hooks/stats.sh\"]\n"
    });
    root
}

/// Two themes: the site uses `soft`, which has settings, a template, a
/// stylesheet, a word and a Typst helper; a page reads a setting and the
/// helper. `bold` has the same names, with other contents.
fn themes(root: &Path) {
    for (name, accent) in [("soft", "#336699"), ("bold", "#990033")] {
        let dir = root.join("themes").join(name);
        for (path, text) in [
            (
                "theme.toml",
                format!(
                    "schema_version = 1\nname = \"{name}\"\nversion = \"1.0.0\"\n\
                     [options.accent]\ntype = \"color\"\ndefault = \"{accent}\"\n\
                     css = \"--accent\"\n\
                     [options.greeting]\ntype = \"string\"\ndefault = \"{name} greeting\"\n"
                ),
            ),
            (
                "templates/page.html",
                format!(
                    "{{% extends \"@typeset/page.html\" %}}{{% block head %}}{{{{ super() }}}}\
                     <link rel=\"stylesheet\" href=\"{{{{ asset('css/theme.css') }}}}\">\
                     {{% endblock %}}{{% block main %}}<div class=\"{name}\">\
                     {{{{ theme.options.greeting }}}} {{{{ t(\"theme.word\") }}}}</div>\
                     {{{{ super() }}}}{{% endblock %}}"
                ),
            ),
            (
                "assets/css/theme.css",
                format!(".{name} {{ color: var(--accent) }}\n"),
            ),
            ("i18n/tr.toml", format!("\"theme.word\" = \"{name} söz\"\n")),
            (
                "i18n/en.toml",
                format!("\"theme.word\" = \"{name} word\"\n"),
            ),
            ("typst/lib.typ", format!("#let badge = [{name} rozeti]\n")),
        ] {
            let path = dir.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
    }
    edit(root, "site.toml", |t| {
        t + "\n[theme]\nname = \"soft\"\n\n[theme.options]\ngreeting = \"Merhaba\"\n"
    });
    fs::write(
        root.join("content/tema.typ"),
        "#import \"@typeset/web:0.1.0\": site\n#import \"@typeset/theme:0.1.0\": badge\n\
         #metadata((title: \"Tema\"))<frontmatter>\n#badge, #site.theme.options.greeting",
    )
    .unwrap();
}

/// A data file of the site and one of its theme, read by a page, a template
/// and the script.
fn data(root: &Path) {
    for (path, text) in [
        ("data/ekip.toml", "[[uyeler]]\nad = \"Ayşe\"\n"),
        ("themes/soft/data/renk.json", "\"mavi\""),
        ("themes/bold/data/renk.json", "\"kırmızı\""),
        (
            "content/ekip.typ",
            "#import \"@typeset/web:0.1.0\": data-file\n\
             #metadata((title: \"Ekip\"))<frontmatter>\n\
             #data-file(\"ekip\").uyeler.map(u => u.ad).join(\", \"), #data-file(\"renk\")",
        ),
    ] {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    edit(root, "themes/soft/templates/page.html", |t| {
        t.replace(
            "{{ t(\"theme.word\") }}",
            "{{ t(\"theme.word\") }} {{ data.renk }}",
        )
    });
    edit(root, "assets/js/main.ts", |t| {
        "import ekip from \"typeset/data/ekip\";\n".to_owned()
            + &t.replace("+= name", "+= name + ekip.uyeler.length")
    });
}

/// Templates and a page that show the pages that belong with a page, what
/// queries give, and how long pages are.
fn relations(root: &Path) {
    let shown = "<p class=\"relations\">{{ page.word_count }} {{ page.reading_time }}\
         {% for p in page.related + page.backlinks %} {{ p.title }} {{ p.reading_time }}{% endfor %}\
         {% if page.previous %} < {{ page.previous.title }}{% endif %}\
         {% if page.next %} > {{ page.next.title }}{% endif %}\
         {% if page.series %} {{ page.series.name }} {{ page.series.position }}\
         {{ page.series.pages | map(attribute=\"title\") | join(\",\") }}{% endif %}\
         {% for item in site.menus.main %} {{ item.title }} {{ item.active }}\
         {% for child in item.children %} {{ child.title }} {{ child.current }}{% endfor %}{% endfor %}</p>";
    for path in [
        "templates/post.html",
        "themes/soft/templates/page.html",
        "themes/bold/templates/page.html",
    ] {
        edit(root, path, |t| {
            t.replace("{% block main %}", &format!("{{% block main %}}{shown}"))
        });
    }
    edit(root, "site.toml", |t| {
        t.replace("categories = {}", "categories = {}\nseries = {}")
    });
    fs::write(
        root.join("content/iliskiler.typ"),
        "#import \"@typeset/web:0.1.0\": page, pages, group-by, menu\n\
         #metadata((title: \"İlişkiler\"))<frontmatter>\n\
         #page().backlinks.map(p => p.title).join(\", \")\n\n\
         #group-by(pages(sort: (\"-date\", \"title\")), \"month\").map(g => \
         repr(g.name) + g.pages.map(p => p.title + repr(p.reading_time)).join(\" \")).join(\"; \")\n\n\
         #repr(menu(\"main\"))",
    )
    .unwrap();
}

/// Writes an executable script.
fn script(path: &Path, text: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// Every kind of change, in order.
fn steps() -> Vec<(&'static str, Change)> {
    vec![
        (
            "a page changes",
            Box::new(|root| edit(root, "content/hakkinda.typ", |t| t + "\nYeni paragraf.\n")),
        ),
        (
            "an imported helper changes",
            Box::new(|root| {
                edit(root, "content/_lib.typ", |t| {
                    t.replace("*Not:*", "*Dikkat:*")
                })
            }),
        ),
        (
            "an image changes",
            Box::new(|root| {
                edit(root, "content/haberler/logo.svg", |t| {
                    t.replace("2d6a4f", "b5179e")
                })
            }),
        ),
        (
            "a page is added",
            Box::new(|root| {
                fs::write(
                    root.join("content/haberler/yeni.typ"),
                    "#metadata((title: \"Yeni\", date: datetime(year: 2026, month: 12, day: 1), \
                     tags: \"Typst\"))<frontmatter>\nYeni haber.",
                )
                .unwrap();
            }),
        ),
        (
            "a page is removed",
            Box::new(|root| fs::remove_file(root.join("content/haberler/ucuncu.typ")).unwrap()),
        ),
        (
            "a page is renamed",
            Box::new(|root| {
                fs::rename(
                    root.join("content/haberler/kod.typ"),
                    root.join("content/haberler/kod-ornegi.typ"),
                )
                .unwrap();
            }),
        ),
        (
            "the site settings change",
            Box::new(|root| {
                edit(root, "site.toml", |t| {
                    t.replace("Deneme Blogu", "Yeni Ad")
                        .replace("Deneme Yazarı", "Yeni Yazar")
                })
            }),
        ),
        (
            "a template changes",
            Box::new(|root| {
                edit(root, "templates/post.html", |t| {
                    t.replace("class=\"meta\"", "class=\"info\"")
                })
            }),
        ),
        (
            "a collection's settings change",
            Box::new(|root| {
                edit(root, "content/haberler/_collection.toml", |t| {
                    t.replace("paginate = 2", "paginate = 1")
                })
            }),
        ),
        (
            "a page becomes a draft",
            Box::new(|root| {
                edit(root, "content/haberler/ilk-haber.typ", |t| {
                    t.replace(
                        "categories: \"genel\",",
                        "categories: \"genel\",\n  draft: true,",
                    )
                })
            }),
        ),
        (
            "a page breaks",
            Box::new(|root| edit(root, "content/hakkinda.typ", |t| t + "\n#let x =\n")),
        ),
        (
            "the page is fixed",
            Box::new(|root| {
                edit(root, "content/hakkinda.typ", |t| {
                    t.replace("\n#let x =\n", "\n")
                })
            }),
        ),
        (
            "an English page changes",
            Box::new(|root| {
                edit(root, "content/en/news/hello.typ", |t| {
                    t.replace("first", "very first")
                })
            }),
        ),
        (
            "what a pre_build hook reads changes",
            Box::new(|root| edit(root, "hooks/gen.txt", |t| t.replace("metni", "yeni metni"))),
        ),
        (
            "a post_build hook changes",
            Box::new(|root| {
                edit(root, "hooks/stats.sh", |t| {
                    t.replace("pages.txt", "sayfalar.txt")
                })
            }),
        ),
        (
            "a hook is taken out",
            Box::new(|root| {
                edit(root, "site.toml", |t| {
                    t.replace("post_build = [\"hooks/stats.sh\"]", "")
                })
            }),
        ),
        (
            "a stylesheet changes",
            Box::new(|root| edit(root, "assets/css/site.css", |t| t.replace("7px", "9px"))),
        ),
        (
            "a script changes",
            Box::new(|root| {
                edit(root, "assets/js/main.ts", |t| {
                    t.replace("\"blog\"", "\"blog!\"")
                })
            }),
        ),
        (
            "a script breaks",
            Box::new(|root| {
                edit(root, "assets/js/main.ts", |t| {
                    t + "\nconst n: number = \"x\";\n"
                })
            }),
        ),
        (
            "the script is fixed",
            Box::new(|root| {
                edit(root, "assets/js/main.ts", |t| {
                    t.replace("\nconst n: number = \"x\";\n", "")
                })
            }),
        ),
        (
            "a taxonomy gets a title",
            Box::new(|root| {
                edit(root, "site.toml", |t| {
                    t.replace(
                        "tags = { paginate = 2, feed = true }",
                        "tags = { paginate = 2, feed = true, title = { tr = \"Etiketler\", en = \"Tags\" } }",
                    )
                })
            }),
        ),
        (
            "a theme setting changes",
            Box::new(|root| edit(root, "site.toml", |t| t.replace("Merhaba", "Selam"))),
        ),
        (
            "a theme setting's default changes",
            Box::new(|root| {
                edit(root, "themes/soft/theme.toml", |t| {
                    t.replace("#336699", "#225588")
                })
            }),
        ),
        (
            "a theme's template changes",
            Box::new(|root| {
                edit(root, "themes/soft/templates/page.html", |t| {
                    t.replace("<div class=", "<div id=\"soft\" class=")
                })
            }),
        ),
        (
            "a theme's stylesheet changes",
            Box::new(|root| {
                edit(root, "themes/soft/assets/css/theme.css", |t| {
                    t.replace("color", "background")
                })
            }),
        ),
        (
            "a theme's word changes",
            Box::new(|root| {
                edit(root, "themes/soft/i18n/tr.toml", |t| {
                    t.replace("söz", "kelime")
                })
            }),
        ),
        (
            "a theme's Typst helper changes",
            Box::new(|root| {
                edit(root, "themes/soft/typst/lib.typ", |t| {
                    t.replace("rozeti", "nişanı")
                })
            }),
        ),
        (
            "a data file changes",
            Box::new(|root| edit(root, "data/ekip.toml", |t| t + "[[uyeler]]\nad = \"Ali\"\n")),
        ),
        (
            "a theme's data file changes",
            Box::new(|root| {
                edit(root, "themes/soft/data/renk.json", |t| {
                    t.replace("mavi", "yeşil")
                })
            }),
        ),
        (
            "a data file takes the place of the theme's",
            Box::new(|root| fs::write(root.join("data/renk.yaml"), "sarı").unwrap()),
        ),
        (
            "a data file is removed",
            Box::new(|root| fs::remove_file(root.join("data/renk.yaml")).unwrap()),
        ),
        (
            "a data file gets a schema, and pages use its defaults",
            Box::new(|root| {
                fs::write(
                    root.join("data/ekip.schema.toml"),
                    "[uyeler]\ntype = \"list\"\n[uyeler.items]\ntype = \"object\"\n\
                     [uyeler.items.fields]\nad = \"string\"\n\
                     gorev = { type = \"string\", default = \"yazar\" }\n",
                )
                .unwrap();
                fs::write(
                    root.join("content/gorevler.typ"),
                    "#import \"@typeset/web:0.1.0\": collection, data-file\n\
                     #data-file(\"ekip\").uyeler.map(u => u.at(\"gorev\", default: \"-\")).join()\n\
                     #collection(\"haberler\").map(p => \
                     repr(p.frontmatter.at(\"seviye\", default: \"-\"))).join()\n",
                )
                .unwrap();
            }),
        ),
        (
            "a data file's schema changes",
            Box::new(|root| {
                edit(root, "data/ekip.schema.toml", |t| {
                    t.replace("\"yazar\"", "\"çizer\"")
                })
            }),
        ),
        (
            "a collection gets a schema",
            Box::new(|root| {
                edit(root, "content/haberler/_collection.toml", |t| {
                    t + "\n[schema]\nseviye = { type = \"int\", default = 1 }\n\
                         yazan = { type = \"ref\", to = \"data:ekip.uyeler\", key = \"ad\" }\n"
                })
            }),
        ),
        (
            "the collection's schema changes",
            Box::new(|root| {
                edit(root, "content/haberler/_collection.toml", |t| {
                    t.replace("default = 1", "default = 2")
                })
            }),
        ),
        (
            "a page points to nothing",
            Box::new(|root| {
                edit(root, "content/haberler/ilk-haber.typ", |t| {
                    t.replace("#metadata((", "#metadata((\n  yazan: \"Veli\",")
                })
            }),
        ),
        (
            "what it points to is written",
            Box::new(|root| {
                edit(root, "data/ekip.toml", |t| {
                    t + "[[uyeler]]\nad = \"Veli\"\n"
                })
            }),
        ),
        (
            "pages are made from data",
            Box::new(|root| {
                let dir = root.join("content/haberler/kisiler");
                fs::create_dir_all(&dir).unwrap();
                fs::write(
                    dir.join("_from_data.toml"),
                    "data = \"ekip\"\nitems = \"uyeler\"\nslug = \"ad\"\n\
                     [fields]\ntitle = \"ad\"\ntags = \"gorev\"\n",
                )
                .unwrap();
                fs::write(
                    dir.join("_item.typ"),
                    "#import \"@typeset/web:0.1.0\": item, page\n#item().ad #page().url\n",
                )
                .unwrap();
            }),
        ),
        (
            "an item changes",
            Box::new(|root| {
                edit(root, "data/ekip.toml", |t| {
                    t + "gorev = \"Editör\"\n[[uyeler]]\nad = \"Can\"\n"
                })
            }),
        ),
        (
            "the pages of the items change",
            Box::new(|root| {
                edit(root, "content/haberler/kisiler/_item.typ", |t| {
                    t + "\n#item().at(\"gorev\", default: \"-\")"
                })
            }),
        ),
        (
            "an item is left out",
            Box::new(|root| {
                edit(root, "content/haberler/kisiler/_from_data.toml", |t| {
                    t.replace("[fields]", "[filter]\nad = [\"Ayşe\", \"Can\"]\n[fields]")
                })
            }),
        ),
        (
            "pages get a series",
            Box::new(|root| {
                for (path, order) in [("ilk-haber", 2), ("yeni", 1)] {
                    edit(root, &format!("content/haberler/{path}.typ"), |t| {
                        t.replacen(
                            "#metadata((",
                            &format!("#metadata((series: \"Dizi\", series_order: {order}, "),
                            1,
                        )
                    });
                }
            }),
        ),
        (
            "the order of the series changes",
            Box::new(|root| {
                edit(root, "content/haberler/yeni.typ", |t| {
                    t.replace("series_order: 1", "series_order: 3")
                })
            }),
        ),
        (
            "a page links to another",
            Box::new(|root| {
                edit(root, "content/hakkinda.typ", |t| {
                    t + "\n#link(\"/iliskiler/\")[İlişkiler], #link(\"/haberler/yeni/\")[Yeni]\n"
                })
            }),
        ),
        (
            "a page gets longer",
            Box::new(|root| {
                edit(root, "content/haberler/yeni.typ", |t| {
                    t + "\n" + &"sözcük ".repeat(450)
                })
            }),
        ),
        (
            "a page gets a few words longer",
            Box::new(|root| edit(root, "content/haberler/yeni.typ", |t| t + " ve birkaç daha")),
        ),
        (
            "the settings of relations change",
            Box::new(|root| {
                edit(root, "site.toml", |t| {
                    t + "\n[build]\nreading_speed = { tr = 90 }\nrelated = { by = [\"categories\"], limit = 1 }\n"
                })
            }),
        ),
        (
            "the menu gets a weight and items below another",
            Box::new(|root| {
                edit(root, "site.toml", |t| {
                    t.replace(
                        "url = \"/haberler/\" }",
                        "url = \"/haberler/\", weight = 5, \
                         children = [{ title = \"İlk\", url = \"/haberler/ilk-haber/\" }] }",
                    )
                })
            }),
        ),
        (
            "a page joins the menu",
            Box::new(|root| {
                edit(root, "content/haberler/yeni.typ", |t| {
                    t.replacen(
                        "#metadata((",
                        "#metadata((menu: (name: \"main\", parent: \"/haberler/\"), ",
                        1,
                    )
                })
            }),
        ),
        (
            "the page moves in the menu",
            Box::new(|root| {
                edit(root, "content/haberler/yeni.typ", |t| {
                    t.replace("parent: \"/haberler/\"", "weight: 9, title: \"Yepyeni\"")
                })
            }),
        ),
        (
            "a page violates the collection's schema",
            Box::new(|root| {
                edit(root, "content/haberler/ilk-haber.typ", |t| {
                    t.replace("#metadata((", "#metadata((\n  seviye: \"yanlis\",")
                })
            }),
        ),
        (
            "the page satisfies the collection's schema again",
            Box::new(|root| {
                edit(root, "content/haberler/ilk-haber.typ", |t| {
                    t.replace("seviye: \"yanlis\",", "seviye: 3,")
                })
            }),
        ),
        (
            "an island is added",
            Box::new(|root| {
                fs::create_dir_all(root.join("assets/islands")).unwrap();
                fs::write(
                    root.join("assets/islands/counter.ts"),
                    "import type { Island } from \"typeset\";\n\
                     const init: Island<{ start: number }> = (el, props) => {\n\
                       el.textContent = String(props.start);\n\
                     };\n\
                     export default init;\n",
                )
                .unwrap();
                edit(root, "content/hakkinda.typ", |t| {
                    format!(
                        "#import \"@typeset/web:0.1.0\": island\n{t}\n\
                         #island(\"islands/counter.ts\", props: (start: 2))[2]\n"
                    )
                });
            }),
        ),
        (
            "the island's props change",
            Box::new(|root| {
                edit(root, "content/hakkinda.typ", |t| {
                    t.replace("props: (start: 2)", "props: (start: 5)")
                })
            }),
        ),
        (
            "the island is removed",
            Box::new(|root| {
                edit(root, "content/hakkinda.typ", |t| {
                    t.replace("#import \"@typeset/web:0.1.0\": island\n", "")
                        .replace(
                            "#island(\"islands/counter.ts\", props: (start: 5))[2]\n",
                            "",
                        )
                });
                fs::remove_file(root.join("assets/islands/counter.ts")).unwrap();
            }),
        ),
        (
            "the theme is upgraded",
            Box::new(|root| {
                edit(root, "themes/soft/theme.toml", |t| {
                    t.replace("version = \"1.0.0\"", "version = \"1.1.0\"")
                });
                edit(root, "themes/soft/assets/css/theme.css", |t| {
                    t + "main { padding: 1px }\n"
                });
            }),
        ),
        (
            "the theme is switched",
            Box::new(|root| {
                edit(root, "site.toml", |t| {
                    t.replace("name = \"soft\"", "name = \"bold\"")
                })
            }),
        ),
    ]
}

#[test]
fn cached_builds_equal_clean_builds_after_every_change() {
    let dir = tempfile::tempdir().unwrap();
    let root = blog(dir.path());
    let root = root.as_path();

    // The first build fills the cache; the second uses it.
    assert_eq!(check(root, "first build"), 0);
    let all = check(root, "nothing changed");
    assert!(all >= 7, "the cache was not used: {all} pages");
    assert!(build(root, false).succeeded(), "the blog has errors");
    // The hooks ran: their files and the page one of them made are there.
    let files = everything(&build(root, true)).0;
    assert_eq!(files["pre.json"], b"{\"from\": \"pre_build\"}\n");
    assert!(files.contains_key("pages.txt"));
    assert!(
        files.contains_key("uretilen/index.html"),
        "{:?}",
        files.keys()
    );

    let themed = |word: &str| {
        let page = &everything(&build(root, true)).0["tema/index.html"];
        String::from_utf8_lossy(page).contains(word)
    };
    assert!(themed("soft rozeti") && themed("Merhaba soft söz"));

    for (step, change) in steps() {
        change(root);
        check(root, step);
        // And again, now that the cache has seen the change.
        let reused = check(root, &format!("{step} (again)"));
        assert!(reused > 0, "{step}: the cache was not used");
    }
    assert!(themed("bold rozeti") && themed("Selam bold söz"));
}

#[test]
fn dev_builds_equal_clean_builds_after_every_change() {
    let dir = tempfile::tempdir().unwrap();
    let root = blog(dir.path());
    let root = root.as_path();
    let mut dev = Dev::default();

    assert_eq!(dev.check(root, "first build"), 0);
    let all = dev.check(root, "nothing changed");
    assert!(all >= 7, "nothing was rendered from memory: {all} pages");

    for (step, change) in steps() {
        change(root);
        dev.check(root, step);
        let reused = dev.check(root, &format!("{step} (again)"));
        assert!(reused > 0, "{step}: nothing was rendered from memory");
    }
}
