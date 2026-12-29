// Records each isolated stock TypeScript program for §441.3.
const fs = require('fs'), path = require('path');
const root = process.cwd(), ts = require(path.join(root, 'node_modules/typescript'));
const dir = process.argv[2];
if (!dir) throw new Error('Pass the directory from SUBSCRIPT_DESCRIPTOR_MATRIX_DUMP.');
const config = ts.readConfigFile(path.join(root, 'tsconfig.json'), ts.sys.readFile);
const options = ts.convertCompilerOptionsFromJson(config.config.compilerOptions, root).options;
const cache = new Map(), rows = [`# Stock tsc ${ts.version}; isolated programs; root tsconfig options and prelude/lang.d.ts.`];
for (const name of fs.readdirSync(dir).filter(x => x.endsWith('.ts')).sort()) {
 const file = path.join(dir, name), host = ts.createCompilerHost(options), get = host.getSourceFile;
 host.getSourceFile = (f, ...args) => { if (!cache.has(f)) cache.set(f, get(f, ...args)); return cache.get(f); };
 const program = ts.createProgram([path.join(root, 'prelude/lang.d.ts'), file], options, host);
 const codes = [...new Set(ts.getPreEmitDiagnostics(program).map(d => d.code))].sort((a,b)=>a-b);
 let hash = 0xcbf29ce484222325n;
 for (const b of fs.readFileSync(file)) hash = BigInt.asUintN(64, (hash ^ BigInt(b))*0x100000001b3n);
 rows.push(`${name.slice(0,-3)}\t${hash.toString(16).padStart(16,'0')}\t${codes.join(',') || 'ok'}`);
}
fs.writeFileSync(path.join(root,'compiler/tests/descriptor_read_matrix.tsv'), rows.join('\n')+'\n');
console.log(rows.length-1, 'isolated programs');
