// corpus: accept/a590-nested-nullable-suspension
// purpose: Check nullable alias results across suspension (§433).
// exercises: async, generator, nullable
// questions: compiler.md §433
// tsc: accepts; js-comparable: yes
type A="x"|"y"; type W=CEnum<{x:3;y:0}>;
async function a(value:boolean):Promise<A|null>{return value?"x":null;}
async function w(value:boolean):Promise<W|null>{return value?"x":null;}
function* g():Generator<A|null>{yield null;yield "x";}
function* h():Generator<W|null>{yield null;yield "x";}
async function consume():Promise<void>{print(`${await a(false)===null} ${await a(true)===null}`);print(`${await w(false)===null} ${await w(true)===null}`);}
export async function main():Promise<void> {await consume();for(const x of g())print(`${x===null}`);for(const x of h())print(`${x===null}`);}
