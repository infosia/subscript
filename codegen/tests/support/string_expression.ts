// Shared count fixture. Global input blocks exist before each baseline.
// Results are not retained. Collection off keeps each result block live.
 const i:i32=0; const name:string="Joe"; const x:f64=1.25; const a="aa";const b="bb";const c="cc";const d="dd";const e="ee";
export function form0(): void {const result=`a${i}`;}
export function form1(): void {const result=`a${i}-${name}:${x}!`;}
export function form2(): void {const result=`a${i}b${i}c${i}d${i}`;}
export function form3(): void {const result=a+b+c;}
export function form4(): void {const result=a+b+c+d+e;}
export function form5(): void {const result="n" + `${i}`;}
export function form6(): void {const aa=`a${i}`;const bb=`b${i}`;const result=aa+bb;}
export function form7(): void {const result=`${name}`;}
export function main():void {}

type Al = "p" | "q"; const al:Al="p";
export function form8():void {const result=al + ":" + `${i}`;}
