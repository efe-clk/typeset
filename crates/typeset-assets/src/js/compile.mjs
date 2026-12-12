// Compiles the components browsers cannot read (`.vue`, `.svelte`, Solid's
// JSX) with the framework's own compiler, from the site's npm packages.
// typeset runs it as a separate process: one JSON request a line on standard
// input, one JSON answer a line on standard output.
import { existsSync, readFileSync, realpathSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname } from "node:path";
import { createInterface } from "node:readline";
import { pathToFileURL } from "node:url";

// Standard output is for the answers.
console.log = console.info = console.debug = console.error;

const require = createRequire(import.meta.url);

class Problem extends Error {
  constructor(message, line, column) {
    super(message);
    this.place = { line, column };
  }
}

function sass(source, lang, filename) {
  let compiler;
  try {
    compiler = require("sass");
  } catch {
    throw new Problem(`\`<style lang="${lang}">\` needs the npm package \`sass\`; add it with \`typeset add -D sass\``);
  }
  return compiler.compileString(source, {
    syntax: lang === "sass" ? "indented" : "scss",
    url: pathToFileURL(filename),
    loadPaths: [dirname(filename)],
  }).css;
}

const compilers = {
  async vue({ source, filename, id, dev }) {
    const sfc = require("vue/compiler-sfc");
    // For types a component imports from packages, with a TypeScript that
    // can be used as a library (before version 7).
    try {
      const typescript = require("typescript");
      if (typescript.sys) sfc.registerTS(() => typescript);
    } catch {}
    const { descriptor, errors } = sfc.parse(source, { filename });
    if (errors.length > 0) throw errors[0];
    const { script, scriptSetup, template, styles } = descriptor;
    for (const block of [script, scriptSetup, template, ...styles]) {
      if (block?.src) {
        throw new Problem(`\`<${block.type} src="…">\` is not supported; write it in the file or import it`, block.loc.start.line);
      }
    }
    const lang = (scriptSetup ?? script)?.lang ?? "js";
    if (lang !== "js" && lang !== "ts") {
      throw new Problem(`\`<script lang="${lang}">\` is not supported; use "ts"`, (scriptSetup ?? script).loc.start.line);
    }
    const scoped = styles.some((style) => style.scoped);
    // A template in another language is compiled on its own.
    const inline = Boolean(scriptSetup) && !template?.lang;
    const options = {
      id,
      scoped,
      slotted: descriptor.slotted,
      isProd: !dev,
      // URLs in templates stay as written, as in every other script.
      transformAssetUrls: false,
    };
    let code = "const __component = {};\n";
    let map;
    let bindings;
    if (script || scriptSetup) {
      const result = sfc.compileScript(descriptor, {
        id,
        isProd: !dev,
        inlineTemplate: inline,
        genDefaultAs: "__component",
        templateOptions: options,
        fs: {
          fileExists: existsSync,
          readFile: (file) => (existsSync(file) ? readFileSync(file, "utf8") : undefined),
          realpath: realpathSync,
        },
      });
      ({ content: code, map, bindings } = result);
    }
    if (template && !inline) {
      const result = sfc.compileTemplate({
        ...options,
        source: template.content,
        ast: template.lang ? undefined : template.ast,
        filename,
        preprocessLang: template.lang,
        compilerOptions: { bindingMetadata: bindings, expressionPlugins: lang === "ts" ? ["typescript"] : [] },
      });
      if (result.errors.length > 0) throw result.errors[0];
      code += `\n${result.code}\n__component.render = render;`;
    }
    if (scoped) code += `\n__component.__scopeId = "data-v-${id}";`;
    let css = "";
    const modules = {};
    for (const style of styles) {
      const indented = style.lang === "scss" || style.lang === "sass";
      const result = await sfc.compileStyleAsync({
        source: indented ? sass(style.content, style.lang, filename) : style.content,
        filename,
        id,
        scoped: Boolean(style.scoped),
        modules: Boolean(style.module),
        modulesOptions: { generateScopedName: `[local]_${id}` },
        preprocessLang: indented || style.lang === "css" ? undefined : style.lang,
        isProd: !dev,
      });
      if (result.errors.length > 0) throw result.errors[0];
      css += `${result.code}\n`;
      if (style.module) {
        const name = style.module === true ? "$style" : style.module;
        modules[name] = { ...modules[name], ...result.modules };
      }
    }
    if (Object.keys(modules).length > 0) {
      code += `\n__component.__cssModules = ${JSON.stringify(modules)};`;
    }
    code += "\nexport default __component;\n";
    return { code, map, css, typescript: lang === "ts" };
  },

  async svelte({ source, filename, id, dev }) {
    const svelte = require("svelte/compiler");
    const styled = /<style\b[^>]*\blang\s*=/.test(source)
      ? await svelte.preprocess(
          source,
          {
            style({ content, attributes }) {
              const { lang } = attributes;
              if (lang === undefined || lang === "css") return undefined;
              if (lang !== "scss" && lang !== "sass") {
                throw new Problem(`\`<style lang="${lang}">\` is not supported; use CSS, "scss" or "sass"`);
              }
              return { code: sass(content, lang, filename) };
            },
          },
          { filename },
        )
      : { code: source };
    const result = svelte.compile(styled.code, {
      filename,
      dev,
      generate: "client",
      css: "external",
      cssHash: () => `svelte-${id}`,
    });
    return { code: result.js.code, map: result.js.map, css: result.css?.code ?? "", warnings: result.warnings.map(problem) };
  },

  // `.svelte.js`: runes outside of components.
  "svelte-module"({ source, filename, dev }) {
    const result = require("svelte/compiler").compileModule(source, { filename, dev, generate: "client" });
    return { code: result.js.code, map: result.js.map, warnings: result.warnings.map(problem) };
  },

  solid({ source, filename, dev }) {
    const result = require("@solidjs/compiler").transform(source, { filename, dev, sourceMap: true });
    return { code: result.code, map: result.map && JSON.parse(result.map), typescript: true };
  },

  // Solid 1.
  "solid-babel"({ source, filename }) {
    const result = require("@babel/core").transformSync(source, {
      filename,
      babelrc: false,
      configFile: false,
      sourceMaps: true,
      parserOpts: { plugins: ["jsx", "typescript"] },
      presets: [require("babel-preset-solid")],
    });
    return { code: result.code, map: result.map, typescript: true };
  },
};

/** An error of any of the compilers, with its place (from 1) if it says one. */
function problem(error) {
  let message = String(error?.message ?? error);
  let { line, column } = error.place ?? error.start ?? error.loc?.start ?? error.loc ?? {};
  // Vue counts columns from 1; Svelte and Babel from 0.
  if (column !== undefined && !error.place && !error.loc?.start) column += 1;
  // Vue shows some places only as an excerpt of the file.
  const frame = /^(\d+) +\| .*\n +\| ( *)\^/m.exec(message);
  if (line === undefined && frame) {
    line = Number(frame[1]);
    column = Math.max(1, frame[2].length);
  }
  message = message
    .replace(/^\[@?vue\/compiler-sfc\] /, "")
    .split(/\n\n|\nhttps:\/\/svelte\.dev\//)[0]
    .replace(/ \(\d+:\d+\)$/, "");
  return { message, line, column };
}

for await (const line of createInterface({ input: process.stdin })) {
  const request = JSON.parse(line);
  let answer;
  try {
    answer = await compilers[request.kind](request);
  } catch (error) {
    answer = { error: problem(error) };
  }
  process.stdout.write(`${JSON.stringify(answer)}\n`);
}
