//! Loading and validating `site.toml`.

use typeset_site::config::{Build, Config, ConfigError, LoadOptions, Override};

const MINIMAL: &str = r#"
schema_version = 1
title = "Showcase"
base_url = "https://example.com"
"#;

const FULL: &str = r#"
schema_version = 1
title = "Showcase"
base_url = "https://example.com/blog"
default_lang = "tr"
languages = ["tr", "en"]
theme = "default"

[menu]
main = [
  { title = "News", url = "/news/" },
  { title = "Code", url = "https://example.org/code" },
]

[taxonomies]
tags = { feed = true }
series = {}

[build]
pdf = true

[extra]
author = "Someone"
links = { mastodon = "https://example.social/@someone" }

[env.development]
base_url = "http://localhost:1111"
build = { minify = false, drafts = true }

[env.staging]
base_url = "https://staging.example.com"
"#;

fn options(profile: &str) -> LoadOptions {
    LoadOptions {
        default_profile: profile.into(),
        ..LoadOptions::default()
    }
}

fn parse(text: &str) -> Result<Config, ConfigError> {
    Config::parse(text, &options("production"))
}

/// The error message, as shown to the user.
fn error(text: &str, options: &LoadOptions) -> String {
    Config::parse(text, options).unwrap_err().to_string()
}

#[test]
fn minimal_config_uses_defaults() {
    let config = parse(MINIMAL).unwrap();
    assert_eq!(config.profile, "production");
    assert_eq!(config.base_url.as_str(), "https://example.com/");
    assert_eq!(config.default_lang, "en");
    assert_eq!(config.languages, ["en"]);
    assert_eq!(config.theme, None);
    assert!(config.menus.is_empty());
    assert_eq!(
        config.taxonomies.keys().collect::<Vec<_>>(),
        ["categories", "tags"]
    );
    assert_eq!(config.build, Build::default());
    assert!(config.extra.is_empty());
}

#[test]
fn full_config() {
    let config = parse(FULL).unwrap();
    assert_eq!(config.base_url.as_str(), "https://example.com/blog/");
    assert_eq!(config.languages, ["tr", "en"]);
    assert_eq!(config.theme.as_deref(), Some("default"));
    assert_eq!(config.menus["main"][1].url, "https://example.org/code");
    assert!(config.taxonomies["tags"].feed);
    assert!(!config.taxonomies["series"].feed);
    assert!(!config.taxonomies.contains_key("categories"));
    assert!(config.build.pdf && config.build.minify);
    assert_eq!(
        config.extra["links"]["mastodon"],
        "https://example.social/@someone"
    );
}

#[test]
fn profile_overrides_the_file() {
    let config = Config::parse(FULL, &options("development")).unwrap();
    assert_eq!(config.profile, "development");
    assert_eq!(config.base_url.as_str(), "http://localhost:1111/");
    // Tables merge key by key: `pdf` from `[build]` stays.
    assert!(!config.build.minify && config.build.drafts && config.build.pdf);
}

#[test]
fn missing_default_profile_is_fine() {
    let config = Config::parse(MINIMAL, &options("development")).unwrap();
    assert_eq!(config.profile, "development");
}

#[test]
fn precedence_option_over_variable_over_profile() {
    let mut options = options("production");
    options.vars = vec![
        ("TYPESET_ENV".into(), "staging".into()),
        ("TYPESET_TITLE".into(), "From variable".into()),
        ("TYPESET_BUILD__SEARCH".into(), "false".into()),
        ("TYPESET_BASE_URL".into(), "https://var.example.com".into()),
        ("HOME".into(), "/home/x".into()),
    ];
    options.overrides = vec![Override {
        option: "--base-url".into(),
        key: "base_url".into(),
        value: "https://cli.example.com".into(),
    }];
    let config = Config::parse(FULL, &options).unwrap();
    assert_eq!(config.profile, "staging");
    assert_eq!(config.title, "From variable");
    assert!(!config.build.search);
    assert_eq!(config.base_url.as_str(), "https://cli.example.com/");

    // An explicit profile beats TYPESET_ENV.
    options.profile = Some("development".into());
    options.overrides.clear();
    options.vars.retain(|(key, _)| key != "TYPESET_BASE_URL");
    let config = Config::parse(FULL, &options).unwrap();
    assert_eq!(config.profile, "development");
    assert_eq!(config.base_url.as_str(), "http://localhost:1111/");
}

/// An error in a variable names the variable.
#[test]
fn variable_errors_name_the_variable() {
    let mut options = options("production");
    options.vars = vec![("TYPESET_BUILD__MINFY".into(), "true".into())];
    let message = error(MINIMAL, &options);
    assert!(
        message.starts_with("environment variable TYPESET_BUILD__MINFY: unknown field `minfy`"),
        "{message}"
    );
}

#[test]
fn unknown_key_is_an_error_with_position() {
    let text = format!("{MINIMAL}\n[build]\nminfy = false\n");
    let message = error(&text, &options("production"));
    assert!(
        message.starts_with("site.toml:7:1: unknown field `minfy`"),
        "{message}"
    );
}

#[test]
fn syntax_error_has_a_position() {
    let message = error("schema_version = 1\ntitle = \n", &options("production"));
    assert!(message.starts_with("site.toml:2:"), "{message}");
}

#[test]
fn errors_name_the_profile() {
    let text = format!("{MINIMAL}\n[env.staging]\nbase_url = \"ftp://x\"\n");
    let message = error(&text, &options("production"));
    assert!(
        message
            .starts_with("[env.staging] in site.toml: `base_url` must be an absolute http(s) URL"),
        "{message}"
    );
}

#[test]
fn errors_name_the_variable_and_option() {
    let mut options = options("production");
    options.vars = vec![("TYPESET_BUILD__MINFY".into(), "true".into())];
    let message = error(MINIMAL, &options);
    assert!(
        message.starts_with("environment variable TYPESET_BUILD__MINFY: unknown field `minfy`"),
        "{message}"
    );

    options.vars.clear();
    options.overrides = vec![Override {
        option: "--base-url".into(),
        key: "base_url".into(),
        value: "not a url".into(),
    }];
    let message = error(MINIMAL, &options);
    assert!(
        message.starts_with("option --base-url: `base_url` is not a valid URL"),
        "{message}"
    );
}

#[test]
fn unknown_explicit_profile_is_an_error() {
    let mut options = options("production");
    options.profile = Some("stagng".into());
    let message = error(FULL, &options);
    assert!(
        message.starts_with("option --env: there is no profile `[env.stagng]`"),
        "{message}"
    );
}

#[test]
fn built_in_profiles_need_no_table() {
    for profile in ["production", "development"] {
        let mut options = options("production");
        options.profile = Some(profile.into());
        let config = Config::parse(MINIMAL, &options).unwrap();
        assert_eq!(config.profile, profile);
    }
}

#[test]
fn schema_version_is_required_and_checked() {
    let message = error("title = \"x\"\nbase_url = \"https://a.b\"\n", &options("p"));
    assert!(message.contains("`schema_version` is missing"), "{message}");
    let message = error(&MINIMAL.replace("= 1", "= 2"), &options("p"));
    assert!(message.contains("is for a newer typeset"), "{message}");
}

#[test]
fn validation() {
    let title = "title = \"Showcase\"";
    let cases = [
        (title, "title = \" \"", "`title` must not be empty"),
        (
            "base_url = \"https://example.com\"",
            "base_url = \"https://example.com/?a=1\"",
            "must not have a query",
        ),
        (
            title,
            "title = \"Showcase\"\ndefault_lang = \"Turkish\"",
            "is not a language code",
        ),
        (
            title,
            "title = \"Showcase\"\nlanguages = [\"de\"]",
            "must include `default_lang`",
        ),
        (
            title,
            "title = \"Showcase\"\ntheme = \"../x\"",
            "`theme` must be a folder name",
        ),
        (
            title,
            "title = \"Showcase\"\ntheme = { options = {} }",
            "`[theme]` needs `name`",
        ),
        (
            title,
            "title = \"Showcase\"\ntheme = { name = \"x\", colour = 1 }",
            "`theme.colour` is not a setting",
        ),
        (
            title,
            "title = \"Showcase\"\ntheme = 3",
            "`theme` must be a theme's name",
        ),
        (
            title,
            "title = \"Showcase\"\nmenu = { main = [{ title = \"A\", url = \"news\" }] }",
            "must start with `/`",
        ),
        (
            title,
            "title = \"Showcase\"\nmenu = { main = [{ title = \"A\", url = \"/\", children = [{ title = \"B\", url = \"b\" }] }] }",
            "`b` must start with `/`",
        ),
        (
            title,
            "title = \"Showcase\"\ntaxonomies = { \"a b\" = {} }",
            "taxonomy `a b`",
        ),
        (
            title,
            "title = \"Showcase\"\nlang = { fr = { title = \"Vitrine\" } }",
            "`[lang.fr]`: `fr` is not one of `languages` (en)",
        ),
        (
            title,
            "title = \"Showcase\"\nlang = { en = { title = \" \" } }",
            "`[lang.en]`: `title` must not be empty",
        ),
        (
            title,
            "title = \"Showcase\"\nlang = { en = { menu = { main = [{ title = \"A\", url = \"a\" }] } } }",
            "`[lang.en]` menu `main`: `a` must start with `/`",
        ),
        (
            title,
            "title = \"Showcase\"\nlang = { en = { titel = \"A\" } }",
            "unknown field `titel`",
        ),
        (
            title,
            "title = \"Showcase\"\nenv = { dev = { schema_version = 1 } }",
            "cannot set `schema_version`",
        ),
    ];
    for (from, to, expected) in cases {
        let message = error(&MINIMAL.replace(from, to), &options("production"));
        assert!(message.contains(expected), "{to}: {message}");
    }
}

#[test]
fn load_reads_the_file() {
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(
        Config::load(dir.path(), &options("production")),
        Err(ConfigError::Read { .. })
    ));
    std::fs::write(dir.path().join("site.toml"), MINIMAL).unwrap();
    assert_eq!(
        Config::load(dir.path(), &options("production"))
            .unwrap()
            .title,
        "Showcase"
    );
}

#[test]
fn languages_have_their_own_title_and_menus() {
    let config = parse(&format!(
        "{FULL}\n[lang.en]\ntitle = \"Showroom\"\nmenu.main = [{{ title = \"Posts\", url = \"/en/posts/\" }}]\n"
    ))
    .unwrap();
    assert_eq!(config.title("tr"), "Showcase");
    assert_eq!(config.title("en"), "Showroom");
    assert_eq!(config.menus("tr")["main"][0].title, "News");
    assert_eq!(config.menus("en")["main"][0].title, "Posts");
    assert_eq!(config.menus("en")["main"].len(), 1);
}

#[test]
fn scripts_settings_and_their_profiles() {
    let text = format!(
        "{MINIMAL}\n[scripts]\nminify = false\nenv = {{ API_URL = \"https://api.example.com\", RETRIES = 3, BETA = true }}\n\n\
         [env.development.scripts.env]\nAPI_URL = \"http://localhost:8080\"\n"
    );
    let config = parse(&text).unwrap();
    assert_eq!(config.scripts.minify, Some(false));
    assert_eq!(config.scripts.env["API_URL"], "https://api.example.com");
    assert_eq!(config.scripts.env["RETRIES"], 3);
    assert_eq!(config.scripts.env["BETA"], true);
    let development = Config::parse(&text, &options("development")).unwrap();
    assert_eq!(development.scripts.env["API_URL"], "http://localhost:8080");
    assert_eq!(development.scripts.env["RETRIES"], 3);
    assert_eq!(parse(MINIMAL).unwrap().scripts.minify, None);
}

#[test]
fn scripts_env_names_and_values_are_checked() {
    let production = options("production");
    for (env, wanted) in [
        ("{ \"api-url\" = \"x\" }", "must be a name like `API_URL`"),
        ("{ DEV = true }", "`DEV` is set by typeset"),
        (
            "{ LIST = [1, 2] }",
            "must be a string, a number or true/false",
        ),
    ] {
        let message = error(&format!("{MINIMAL}\n[scripts]\nenv = {env}\n"), &production);
        assert!(message.contains(wanted), "{env}: {message}");
    }
}

#[test]
fn theme_as_a_table_with_options() {
    let config = parse(&format!(
        "{MINIMAL}\n[theme]\nname = \"docs\"\n\n[theme.options]\naccent = \"#000\"\n"
    ))
    .unwrap();
    assert_eq!(config.theme.as_deref(), Some("docs"));
    assert_eq!(config.theme_options["accent"].as_str(), Some("#000"));
}

#[test]
fn a_profile_changes_one_theme_setting() {
    let text = format!(
        "{MINIMAL}\n[theme]\nname = \"docs\"\n\n[theme.options]\naccent = \"#000\"\nside = \"left\"\n\n\
         [env.development.theme.options]\naccent = \"#fff\"\n"
    );
    let config = Config::parse(&text, &options("development")).unwrap();
    assert_eq!(config.theme.as_deref(), Some("docs"));
    assert_eq!(config.theme_options["accent"].as_str(), Some("#fff"));
    assert_eq!(config.theme_options["side"].as_str(), Some("left"));
}
