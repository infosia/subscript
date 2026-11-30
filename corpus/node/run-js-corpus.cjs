"use strict";

const fs = require("node:fs");
const Module = require("node:module");
const os = require("node:os");
const pathModule = require("node:path");
const ts = require("typescript");

const shimNames = [...require("./js-corpus-shim.cjs")];
// Mirror constants (`declare const X: T & V;`, compiler.md §364 and §368)
// supply the host values declared by the fixture. A float value is the
// number of its text, as `tsc` reads the literal type.
const mirror = fs.readFileSync(pathModule.join(__dirname, "../interop/interop.generated.d.ts"), "utf8");
for (const match of mirror.matchAll(/^declare const (\w+): \w+ & (-?\d+(?:\.\d+)?);$/gm)) {
  globalThis[match[1]] = Number(match[2]);
  shimNames.push(match[1]);
}

const scriptModules = new Set();
function compileSource(loaded, filename) {
  const source = fs.readFileSync(filename, "utf8");
  const javascript = ts.transpileModule(source, {
    compilerOptions: {
      module: ts.ModuleKind.CommonJS,
      target: ts.ScriptTarget.ES2022,
    },
    fileName: filename,
  }).outputText;
  scriptModules.add(filename);
  loaded._compile(javascript, filename);
}
Module._extensions[".ts"] = compileSource;
const write = process.stdout.write.bind(process.stdout);

function bytes(value, encoding) {
  if (Buffer.isBuffer(value)) {
    return value;
  }
  return Buffer.from(value, typeof encoding === "string" ? encoding : "utf8");
}

async function runEntry(path) {
  path = pathModule.resolve(path);
  const previousDirectory = process.cwd();
  let scratch;
  const chunks = [];
  process.stdout.write = (value, encoding, callback) => {
    chunks.push(bytes(value, encoding));
    if (typeof encoding === "function") {
      encoding();
    } else if (typeof callback === "function") {
      callback();
    }
    return true;
  };

  try {
    // compiler.md §340 rule 1: each file entry starts in an empty directory.
    if (fs.readFileSync(path, "utf8").split(/\r?\n/).some((line) => line === "// file-provider: scratch")) {
      scratch = fs.mkdtempSync(pathModule.join(os.tmpdir(), "subscript-node-"));
      process.chdir(scratch);
    }
    for (const filename of scriptModules) delete require.cache[filename];
    scriptModules.clear();
    path = pathModule.resolve(path);
    const loaded = new Module(path, module);
    loaded.filename = path;
    loaded.paths = Module._nodeModulePaths(pathModule.dirname(path));
    require.cache[path] = loaded;
    compileSource(loaded, path);
    const entry = loaded.exports;
    if (typeof entry.main !== "function") {
      throw new Error("the entry does not export main");
    }
    await entry.main();
    return ["ok", Buffer.concat(chunks), Buffer.alloc(0)];
  } catch (error) {
    const detail = error && error.stack ? error.stack : String(error);
    return ["error", Buffer.concat(chunks), Buffer.from(detail, "utf8")];
  } finally {
    process.stdout.write = write;
    process.chdir(previousDirectory);
    if (scratch !== undefined) fs.rmSync(scratch, { recursive: true, force: true });
  }
}

(async () => {
  write(`meta\t${process.version}\t${ts.version}\t${shimNames.join(",")}\n`);
  for (let index = 0; index < process.argv.length - 2; index += 1) {
    const [status, output, error] = await runEntry(process.argv[index + 2]);
    write(`${index}\t${status}\t${output.toString("hex")}\t${error.toString("hex")}\n`);
  }
})().catch((error) => {
  process.stderr.write(`${error && error.stack ? error.stack : error}\n`);
  process.exitCode = 1;
});
