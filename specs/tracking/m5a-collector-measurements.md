# M5a: Collector measurements

Commit: `9001b8171082068253bbc41e2feb9ef23865fbec`.
Host: Darwin arm64, macOS 27.3.1, build 26C91.
C compiler: Apple clang 21.0.0, target arm64-apple-darwin27.3.0.
Build: release CLI and rebuilt release runtime archive, ship C tier, host C with `-O2`.
The runtime archive was rebuilt for the measurements. The CLI used the existing release build.
The build used the release runtime archive and `runtime/include` through the two runtime environment variables.

The probes, hosts, harness, and build outputs used a work directory outside the tree.
Each host used `alarm(60)`. Runs were serial. Each run printed fewer than 200 lines.
Host loops checked reserved bytes against 1 GiB. No measured run reached that limit.
Parts A, B, and C have one sample per condition. Part D has three samples per condition.
A temporary prototype added a payload-address visitor and cumulative pause, start, and end-try counters.

## A. Memory before a collection

Each fresh Context ran `step(250000)` four times. The host bracketed initialization and each export with script enter and exit.
Automatic used the default settings. Host-timed used mode 0 and one final explicit collection.
Manual used mode 0 and no collection. Automatic also had one final explicit collection.

The string body made `a${i}`, `b${i}`, and their concatenation. It read the concatenation length into a local sum.
The counter restarted at each call. The sum had no external sink.
The closure body captured a new local counter in each iteration.
A global object stored the lambda in a function field and replaced it next iteration. Each iteration called the field once.
The regex body made `new RegExp("x")` and called `test("x")` once.
The class body made `G { a: i32 = 0; b: i32 = 0; }` and wrote the counter into `a`.
The array body made `[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]` and wrote the counter into element zero.
The free controls added `Context.free(g)` after that use.
All probes exported an empty `main` for CLI acceptance.

The table uses bytes at the fourth boundary divided by 1,000,000 iterations.
This is retained memory per iteration at that boundary, not allocation cost or a slope for automatic mode.
The fixed live values remain in the numerator. The next table supplies exact counts.

| Kind | Level | Retained bytes / iteration | Bytes reclaimed by final collection | Bytes after final collection |
|---|---|---:|---:|---:|
| strings | automatic | 4.933184 | 4933152 | 32 |
| strings | host-timed | 111.872032 | 111872000 | 32 |
| strings | manual | 111.872032 | not run | not run |
| closure | automatic | 16.000016 | 15999984 | 32 |
| closure | host-timed | 16.000016 | 15999984 | 32 |
| closure | manual | 16.000016 | not run | not run |
| regex | automatic | 7.028528 | 7028496 | 32 |
| regex | host-timed | 48.000032 | 48000000 | 32 |
| regex | manual | 48.000032 | not run | not run |
| class | automatic | 16.000000 | 16000000 | 0 |
| class | host-timed | 16.000000 | 16000000 | 0 |
| class | manual | 16.000000 | not run | not run |
| array | automatic | 21.031040 | 21031040 | 0 |
| array | host-timed | 160.000000 | 160000000 | 0 |
| array | manual | 160.000000 | not run | not run |
| classfree | automatic | 0.000000 | 0 | 0 |
| classfree | host-timed | 0.000000 | 0 | 0 |
| classfree | manual | 0.000000 | not run | not run |
| arrayfree | automatic | 0.000000 | 0 | 0 |
| arrayfree | host-timed | 0.000000 | 0 | 0 |
| arrayfree | manual | 0.000000 | not run | not run |

Without collection, the repeated workload adds 111.872 bytes per iteration for strings, 16 for closures, and 48 for regex values.
The class adds 16 bytes. The array adds 160 bytes, across its header and buffer.
The string and regex probes also retain two fixed string blocks, with 32 bytes in total.
The closure probe retains the global holder and its last environment, with 32 bytes in total after collection.
Automatic mode does not imply a collection within each call: the class and closure probes stay below the default allocation trigger.

Only the free controls reach zero live allocations without a collection. Both do so at all four boundaries in all levels.
The decision is in `runtime/src/context/lifecycle.rs`: `free_value` at line 1659 calls `release_payload` at line 1609.
The ship path uses `arena_free` at line 1408. `free_array_buffer` at line 1667 releases the array buffer first.
The no-free class and array controls reach zero after a collection. Strings, closures, and regex values retain the fixed blocks described above.
Reserved memory does not fall after the final collection in these samples. Freed arena slots remain available for reuse.

Exact boundary records follow. Each tuple is `(live bytes, live allocations, reserved bytes)`.
Boundary zero follows initialization. Boundaries 1 to 4 follow the calls. Boundary 5 follows the final collection.

| Kind | Level | 0 | 1 | 2 | 3 | 4 | 5 |
|---|---|---|---|---|---|---|---|
| strings | automatic | 0, 0, 0 | 3578544, 159757, 45025280 | 10087088, 450317, 45025280 | 16547024, 738707, 45025280 | 4933184, 220564, 45025280 | 32, 2, 45025280 |
| strings | host-timed | 0, 0, 0 | 27968032, 1250002, 50540544 | 55936032, 2500002, 101013504 | 83904032, 3750002, 151486464 | 111872032, 5000002, 201959424 | 32, 2, 201959424 |
| strings | manual | 0, 0, 0 | 27968032, 1250002, 50540544 | 55936032, 2500002, 101013504 | 83904032, 3750002, 151486464 | 111872032, 5000002, 201959424 | not run |
| closure | automatic | 16, 1, 69632 | 4000016, 250001, 8564736 | 8000016, 500001, 17059840 | 12000016, 750001, 25554944 | 16000016, 1000001, 34050048 | 32, 2, 34050048 |
| closure | host-timed | 16, 1, 69632 | 4000016, 250001, 8564736 | 8000016, 500001, 17059840 | 12000016, 750001, 25554944 | 16000016, 1000001, 34050048 | 32, 2, 34050048 |
| closure | manual | 16, 1, 69632 | 4000016, 250001, 8564736 | 8000016, 500001, 17059840 | 12000016, 750001, 25554944 | 16000016, 1000001, 34050048 | not run |
| regex | automatic | 0, 0, 0 | 12000032, 750002, 25554944 | 24000032, 1500002, 51040256 | 11596832, 724802, 52711424 | 7028528, 439283, 52711424 | 32, 2, 52711424 |
| regex | host-timed | 0, 0, 0 | 12000032, 750002, 25554944 | 24000032, 1500002, 51040256 | 36000032, 2250002, 76525568 | 48000032, 3000002, 102010880 | 32, 2, 102010880 |
| regex | manual | 0, 0, 0 | 12000032, 750002, 25554944 | 24000032, 1500002, 51040256 | 36000032, 2250002, 76525568 | 48000032, 3000002, 102010880 | not run |
| class | automatic | 0, 0, 0 | 4000000, 250000, 8564736 | 8000000, 500000, 17059840 | 12000000, 750000, 25554944 | 16000000, 1000000, 34050048 | 0, 0, 34050048 |
| class | host-timed | 0, 0, 0 | 4000000, 250000, 8564736 | 8000000, 500000, 17059840 | 12000000, 750000, 25554944 | 16000000, 1000000, 34050048 | 0, 0, 34050048 |
| class | manual | 0, 0, 0 | 4000000, 250000, 8564736 | 8000000, 500000, 17059840 | 12000000, 750000, 25554944 | 16000000, 1000000, 34050048 | not run |
| array | automatic | 0, 0, 0 | 14188800, 177360, 33520640 | 8955840, 111948, 33520640 | 3672640, 45908, 33520640 | 21031040, 262888, 33520640 | 0, 0, 33520640 |
| array | host-timed | 0, 0, 0 | 40000000, 500000, 49175552 | 80000000, 1000000, 98147328 | 120000000, 1500000, 147119104 | 160000000, 2000000, 196157440 | 0, 0, 196157440 |
| array | manual | 0, 0, 0 | 40000000, 500000, 49175552 | 80000000, 1000000, 98147328 | 120000000, 1500000, 147119104 | 160000000, 2000000, 196157440 | not run |
| classfree | automatic | 0, 0, 0 | 0, 0, 69632 | 0, 0, 69632 | 0, 0, 69632 | 0, 0, 69632 | 0, 0, 69632 |
| classfree | host-timed | 0, 0, 0 | 0, 0, 69632 | 0, 0, 69632 | 0, 0, 69632 | 0, 0, 69632 | 0, 0, 69632 |
| classfree | manual | 0, 0, 0 | 0, 0, 69632 | 0, 0, 69632 | 0, 0, 69632 | 0, 0, 69632 | not run |
| arrayfree | automatic | 0, 0, 0 | 0, 0, 203776 | 0, 0, 203776 | 0, 0, 203776 | 0, 0, 203776 | 0, 0, 203776 |
| arrayfree | host-timed | 0, 0, 0 | 0, 0, 203776 | 0, 0, 203776 | 0, 0, 203776 | 0, 0, 203776 | 0, 0, 203776 |
| arrayfree | manual | 0, 0, 0 | 0, 0, 203776 | 0, 0, 203776 | 0, 0, 203776 | 0, 0, 203776 | not run |

Not measured: process memory, Rust regex-cache memory, other string lengths, other closure sizes, or another execution tier.

## B. Conservative scan

Source evidence: `runtime/src/context/memory.rs`, `scan_payload`, lines 415 to 446.
It reads `size / 8` consecutive words with `read_unaligned`, at offsets 0, 8, 16, and so on.
It does not read a final partial word. It does not inspect the declared type of each field.
The small-block scan includes zeroed size-class padding. A large-block scan uses the recorded payload size.

| Block | Candidate words |
|---|---|
| Class instance | Every complete payload word, including adjacent scalar fields |
| Scalar-array data buffer | None; `CLASS_ARRAY_DATA_NO_HANDLE` suppresses the scan |
| Reference-array data buffer | Every complete word of buffer capacity |
| Map storage | Every complete payload word, including scalar keys, values, and metadata |
| String | None; `CLASS_STRING` suppresses the scan |
| Closure environment | Every complete payload word |
| Async frame | Every complete payload word; task completion roots also apply |
| Native frame roots | Every registered root or shadow slot; no arbitrary native stack scan |

The array header still gets a scan, even when its data holds no handles.
`runtime/src/context.rs`, `class_holds_no_handle`, lines 423 to 425, excludes only strings and scalar-array data.
`memory.rs`, `push_roots`, lines 488 to 527, reads each registered root and shadow slot as an eight-byte word.
Native boundary borrows contribute their recorded values at lines 506 to 515.

A candidate must equal an exact live payload address. An interior address does not qualify.
`runtime/src/context/lifecycle.rs`, `arena_lookup_slot`, lines 1302 to 1327, checks page membership, header offset, block alignment, and bump index.
`memory.rs`, `arena_mark`, lines 824 to 849, checks live or grey header state, or exact large-record membership.
`runtime/src/context/mark_cycle.rs`, `mark_one`, lines 843 to 862, applies the corresponding test for a step.
Thus two adjacent `i32` fields can form one candidate word on this host.
Scalar arrays cannot retain an object through such a word. A scalar field inside a class can.

The host records G payload addresses before it calls `plant(lo: i32, hi: i32)` for each address.
Each condition starts with 100,000 G objects. The script retains the holders, drops its G array, and returns.
The host then collects and counts live blocks with the G class ID.
P stores the two halves. Q, Map, and the closure store their combined i64 word.
F stores the address multiplied by the smallest positive f64 value. These addresses give exact subnormal bit patterns.

| Holder | Live G after collection | Retained G payload bytes |
|---|---:|---:|
| P | 100000 | 1600000 |
| Q | 100000 | 1600000 |
| F | 100000 | 1600000 |
| i64 array | 0 | 0 |
| Paired i32 array | 0 | 0 |
| u8 array | 0 | 0 |
| Map value | 100000 | 1600000 |
| Captured i64 local | 100000 | 1600000 |
| Q, address plus 4 | 0 | 0 |
| Q, address plus 8 | 0 | 0 |
| String bytes | 0 | 0 |

The string host interns each address from a distinct stable eight-byte cell that outlives the Context.
It stages the resulting string in the module global slot before each `plant(lo, hi)` call.
The slot follows the generated C layout: Context offset 16 points to globals; globals offset 16 holds the staged string.
The script pushes that staged string into its live string array and clears the staging slot.
No generated code changes. The string run reserves 8335344 bytes and ends with trap kind 0.

For ordinary values, each run retains 1,000,000 holders and initially retains 1,000,000 G objects.
The host supplies values, drops the G array through the script, collects, and counts G blocks.
The seed is `0x123456789abcdef`. The generator uses xor shifts left 13, right 7, and left 17.
Each holder consumes two low 32-bit generator outputs.
Counter values start at zero. Full-range pairs and i64 values use the two outputs as one 64-bit word.
The two distributions therefore test the same bits with different declared interpretations.
Random f64 values use a uniform 32-bit fraction, scaled by 1 or 1e6.
For every holder shape, the host transfers the resulting word without a numeric conversion.
The small-high pair uses a high half from 0 through 8 and a random low half.
The address-high pair uses the high half of the lowest block address after G setup, before holder allocation.

The 64 MiB target requires 81.32 MiB for P, Q, and F, 88.91 MiB for Map, and 89.32 MiB for closures.
The specified object counts therefore do not fit the 64 MiB target in this allocation sequence.
The 512 MiB target adds a rooted scalar-data block. It reserves 536870928 bytes in each run.
This block changes reserved bytes and the address span; it does not add candidate references.
The tables report the actual reserved size before the final collection.
Each G block has 16 payload bytes and a 16-byte header. Retained-byte totals below exclude the header.

For counters, both full-range integer distributions, both f64 distributions, and small-high pairs, every run retained zero G objects: zero G bytes.
This is the result for the tested typical-program values. It is not a bound for other seeds or address layouts.

Each address range below includes every live block before the final collection, including array buffers and the padding block.
The range size is highest minus lowest, in bytes. Holes in the range contain no candidate G addresses.
Distribution IDs are C: counter; I: paired i32; L: i64; F1: f64 below 1; F6: f64 below 1e6; H: small high half.

| Holder | Target MiB | Distribution | Reserved bytes | Lowest address | Highest address | Range bytes | Live G |
|---|---:|---|---:|---|---|---:|---:|
| P | 64 | C | 85270528 | `0x7508800010` | `0x7bb3c10010` | 28642967552 | 0 |
| P | 64 | I | 85270528 | `0x720100c010` | `0x76aebfbff0` | 20094844896 | 0 |
| P | 64 | L | 85270528 | `0x762b00c010` | `0x7b04bfbff0` | 20833042400 | 0 |
| P | 64 | F1 | 85270528 | `0x771a800010` | `0x7ab3c10010` | 15456075776 | 0 |
| P | 64 | F6 | 85270528 | `0x74a6800010` | `0x7a7dc10010` | 25086197760 | 0 |
| P | 64 | H | 85270528 | `0x753500c010` | `0x7cbcbfbff0` | 32342212576 | 0 |
| P | 512 | C | 536870928 | `0x76ef00c010` | `0x7be0bfbff0` | 21235695584 | 0 |
| P | 512 | I | 536870928 | `0x72e100c010` | `0x7c90bfbff0` | 41603235808 | 0 |
| P | 512 | L | 536870928 | `0x74b700c010` | `0x7876bfbff0` | 16101867488 | 0 |
| P | 512 | F1 | 536870928 | `0x723700c010` | `0x7836bfbff0` | 25765543904 | 0 |
| P | 512 | F6 | 536870928 | `0x730f00c010` | `0x7704bfbff0` | 17007837152 | 0 |
| P | 512 | H | 536870928 | `0x7610800010` | `0x79f8814010` | 16777297920 | 0 |
| Q | 64 | C | 85270528 | `0x7576800010` | `0x7af1c10010` | 23542693888 | 0 |
| Q | 64 | I | 85270528 | `0x73c100c010` | `0x797ebfbff0` | 24658247648 | 0 |
| Q | 64 | L | 85270528 | `0x763cc00010` | `0x79dfc10010` | 15619653632 | 0 |
| Q | 64 | F1 | 85270528 | `0x739100c010` | `0x7776bfbff0` | 16739401696 | 0 |
| Q | 64 | F6 | 85270528 | `0x763d00c010` | `0x7cd0bfbff0` | 28248571872 | 0 |
| Q | 64 | H | 85270528 | `0x719300c010` | `0x7642bfbff0` | 20128399328 | 0 |
| Q | 512 | C | 536870928 | `0x743900c010` | `0x7814bfbff0` | 16571629536 | 0 |
| Q | 512 | I | 536870928 | `0x724500c010` | `0x7580bfbff0` | 13887274976 | 0 |
| Q | 512 | L | 536870928 | `0x719300c010` | `0x7686bfbff0` | 21269250016 | 0 |
| Q | 512 | F1 | 536870928 | `0x722900c010` | `0x79b6bfbff0` | 32442875872 | 0 |
| Q | 512 | F6 | 536870928 | `0x752d00c010` | `0x7cf4bfbff0` | 33415954400 | 0 |
| Q | 512 | H | 536870928 | `0x744d00c010` | `0x7b9abfbff0` | 31369134048 | 0 |
| F | 64 | C | 85270528 | `0x75c700c010` | `0x79dd9d8ff0` | 17559244768 | 0 |
| F | 64 | I | 85270528 | `0x7837400010` | `0x7b5dc10010` | 13530890240 | 0 |
| F | 64 | L | 85270528 | `0x720500c010` | `0x7b7d1d8ff0` | 40669859808 | 0 |
| F | 64 | F1 | 85270528 | `0x74ff400010` | `0x79f7c10010` | 21349072896 | 0 |
| F | 64 | F6 | 85270528 | `0x74f300c010` | `0x78571d8ff0` | 14564511712 | 0 |
| F | 64 | H | 85270528 | `0x775d400010` | `0x7a75c10010` | 13296009216 | 0 |
| F | 512 | C | 536870928 | `0x76f900c010` | `0x7b5b5d8ff0` | 18830118880 | 0 |
| F | 512 | I | 536870928 | `0x760300c010` | `0x7cc91d8ff0` | 29093580768 | 0 |
| F | 512 | L | 536870928 | `0x749700c010` | `0x7a851d8ff0` | 25469702112 | 0 |
| F | 512 | F1 | 536870928 | `0x73f300c010` | `0x7aeb5d8ff0` | 29936635872 | 0 |
| F | 512 | F6 | 536870928 | `0x74d3400010` | `0x7892814010` | 16093626368 | 0 |
| F | 512 | H | 536870928 | `0x71a900c010` | `0x7ad11d8ff0` | 39327682528 | 0 |
| Map | 64 | C | 93233168 | `0x7554c00010` | `0x7cbbc18010` | 31792922624 | 0 |
| Map | 64 | I | 93233168 | `0x76d0c00010` | `0x7c0bc18010` | 22464790528 | 0 |
| Map | 64 | L | 93233168 | `0x74ab00c010` | `0x77b8bfbff0` | 13115523040 | 0 |
| Map | 64 | F1 | 93233168 | `0x77d8c00010` | `0x7c4bc18010` | 19109347328 | 0 |
| Map | 64 | F6 | 93233168 | `0x777300c010` | `0x7b96bfbff0` | 17779589088 | 0 |
| Map | 64 | H | 93233168 | `0x755ec00010` | `0x7d77c18010` | 34779267072 | 0 |
| Map | 512 | C | 536870928 | `0x765300c010` | `0x7c4ebfbff0` | 25698435040 | 0 |
| Map | 512 | I | 536870928 | `0x772ac00010` | `0x7aa001c010` | 14852145152 | 0 |
| Map | 512 | L | 536870928 | `0x739100c010` | `0x7c10bfbff0` | 36502962144 | 0 |
| Map | 512 | F1 | 536870928 | `0x740300c010` | `0x7ca2bfbff0` | 37039833056 | 0 |
| Map | 512 | F6 | 536870928 | `0x741500c010` | `0x77c2bfbff0` | 15799877600 | 0 |
| Map | 512 | H | 536870928 | `0x7534c00010` | `0x7a5601c010` | 22032793600 | 0 |
| closure | 64 | C | 93659136 | `0x79a7000010` | `0x7cca814010` | 13480574976 | 0 |
| closure | 64 | I | 93659136 | `0x75b700c010` | `0x7bff5c8ff0` | 26983780320 | 0 |
| closure | 64 | L | 93659136 | `0x77b9000010` | `0x7c00814010` | 18379522048 | 0 |
| closure | 64 | F1 | 93659136 | `0x71dd00c010` | `0x79475d8ff0` | 31849238496 | 0 |
| closure | 64 | F6 | 93659136 | `0x74a3000010` | `0x7af4814010` | 27137228800 | 0 |
| closure | 64 | H | 93659136 | `0x752b000010` | `0x78fa814010` | 16366256128 | 0 |
| closure | 512 | C | 536870928 | `0x758d000010` | `0x7d0dc18010` | 32224935936 | 0 |
| closure | 512 | I | 536870928 | `0x759b00c010` | `0x7b011d8ff0` | 23188000736 | 0 |
| closure | 512 | L | 536870928 | `0x76a900c010` | `0x7c9d5d8ff0` | 25574559712 | 0 |
| closure | 512 | F1 | 536870928 | `0x734900c010` | `0x7b1f1d8ff0` | 33656983520 | 0 |
| closure | 512 | F6 | 536870928 | `0x729500c010` | `0x77d91d8ff0` | 22617575392 | 0 |
| closure | 512 | H | 536870928 | `0x769b000010` | `0x7afdc18010` | 18836717568 | 0 |

For the address-high condition, the predicted fraction uses exact G addresses with that high half, divided by 2^32.
The predicted retained count is 1000000 times that fraction.
This estimate ignores duplicate matches and indirect retention through other holders.
The range fraction uses the intersection of the complete address span with that 4 GiB high-half interval.
The exact-address test makes the G fraction much smaller than the range fraction.
A high half from a separate large-buffer region can predict zero G matches.

| Holder | Target MiB | Reserved bytes | Lowest address | Highest address | Range bytes | Selected high half | Range fraction | G fraction | Predicted count | Live G | G payload bytes |
|---|---:|---:|---|---|---:|---|---:|---:|---:|---:|---:|
| P | 64 | 85270528 | `0x738f00c010` | `0x77d5928ff0` | 18363830240 | `0x73` | 0.441394802 | 0.000000000 | 0.000 | 0 | 0 |
| P | 512 | 536870928 | `0x737300c010` | `0x7ae91d8ff0` | 32046370784 | `0x73` | 0.550769802 | 0.000000000 | 0.000 | 0 | 0 |
| Q | 64 | 85270528 | `0x725b00c010` | `0x7ae4bfbff0` | 36670734304 | `0x72` | 0.644519802 | 0.000000000 | 0.000 | 0 | 0 |
| Q | 512 | 536870928 | `0x71fb00c010` | `0x7c08bfbff0` | 43180294112 | `0x71` | 0.019519802 | 0.000000000 | 0.000 | 0 | 0 |
| F | 64 | 85270528 | `0x722700c010` | `0x795b8a8ff0` | 30946217952 | `0x72` | 0.847644802 | 0.000000000 | 0.000 | 0 | 0 |
| F | 512 | 536870928 | `0x71f700c010` | `0x75991d8ff0` | 15604699104 | `0x71` | 0.035144802 | 0.000000000 | 0.000 | 0 | 0 |
| Map | 64 | 93233168 | `0x7923400010` | `0x7ce1c18010` | 16081059840 | `0x79` | 0.862304684 | 0.000232831 | 232.831 | 241 | 3856 |
| Map | 512 | 536870928 | `0x7529400010` | `0x7d5001c010` | 35009970176 | `0x75` | 0.838867184 | 0.000232831 | 232.831 | 233 | 3728 |
| closure | 64 | 93659136 | `0x74d8800010` | `0x7d52814010` | 36406640640 | `0x74` | 0.154296871 | 0.000232831 | 232.831 | 244 | 3904 |
| closure | 512 | 536870928 | `0x769300c010` | `0x7a9cffbff0` | 17347575776 | `0x76` | 0.425769802 | 0.000000000 | 0.000 | 0 | 0 |

All planted and ordinary-value hosts completed with trap kind 0.
Not measured: a true 64 MiB reserved size at the fixed counts, other seeds, or another execution tier.

## C. Unfinished tasks

The CLI accepted and built this cycle form:

```ts
async function none(): Promise<void> {}
class W { a: Promise<void>; b: Promise<void>;
constructor() { this.a=none(); this.b=none(); }
async first(): Promise<void> { await Context.suspend(); await this.b; }
async second(): Promise<void> { await Context.suspend(); await this.a; }
start(): void { this.a=this.first(); this.b=this.second(); }
}
export function step(n: i32): void { for(let i: i32=0;i<n;i+=1) { const w: W=new W(); w.start(); } }
export function main(): void {}

```

A fresh host used mode 0, initialized the module, called `step(10000)`, and ran one scheduler step.
The scheduler resumed both methods of each object. Each awaited the other method's handle.
The host then collected. The completed control removed both `await this.a` and `await this.b` statements.
Both forms kept the initial suspension. No external root held the objects after `step` returned.

| Form | Live bytes after collection | Live allocations | Bytes / pair | Allocations / pair | Unfinished tasks | Pending work |
|---|---:|---:|---:|---:|---:|---:|
| Mutual await, 10,000 pairs | 1,120,000 | 30,000 | 112 | 3 | 20,000 | 0 |
| Complete, 10,000 pairs | 0 | 0 | 0 | 0 | 0 | 0 |

Each run reserved 1,699,840 bytes and had trap kind 0.
`memory.rs`, `push_roots`, lines 580 to 592, keeps registered unfinished frames as roots.
The two frames retain their receiver. A collection therefore cannot reclaim this cycle.

For host completion, the probe enabled `node:fs/promises` and used this body:

```ts
import { readFile } from "node:fs/promises"; async function work(): Promise<void> { const s: string=await readFile("x", "utf8"); } class H { task: Promise<void>; constructor(){this.task=work();} } export function step(n: i32): void { for(let i: i32=0;i<n;i+=1) { const h: H=new H(); } } export function main(): void {}
```

A C file provider retained 10,000 completion endpoints and left each read pending.
The host used mode 0, called `step(10000)`, and collected after the holders left the export.
It then completed all endpoints with empty strings, ran one scheduler step, and collected again.
All 10,000 completions returned OK. No file operation reached the operating system.

| State | Live bytes | Live allocations | Unfinished tasks | Reserved bytes |
|---|---:|---:|---:|---:|
| Before host completion, after collection | 640,016 | 20,001 | 20,000 | 1,372,160 |
| After host completion, step, and collection | 16 | 1 | 0 | 1,372,160 |

The pending work retains 64 bytes and two allocations per request, beyond one fixed 16-byte string block.
Completion and a scheduler drain release all 640,000 request bytes. Both observations have trap kind 0.
Not measured: failure completion, cancellation, another result type, or automatic-mode task costs.

## D. Pauses inside a host frame

The probe reconstructs the game form from `automatic-collection.md`, G16 to G19, with strings and arrays as required here.
It uses the default headroom, rather than the 1 MiB headroom in the earlier game measurements.
The live set contains N objects. Each frame updates and replaces 2,000 positions, then makes short-lived strings and scalar arrays.
This is the complete program:

```ts
class G { a: i32 = 0; b: i32 = 0; }
const live: G[] = []; let frame: i32 = 0;
export function setup(n: i32): void { for(let i: i32=0;i<n;i+=1) { live.push(new G()); } }
export function tick(): void { for(let i: i32=0;i<2000;i+=1) { const k: i32=(frame*2000+i)%live.length; live[k].a+=1; live[k]=new G(); const s: string=`frame${frame}item${i}`; const a: i32[]=[frame,i,s.length,live[k].a]; live[k].b=a[2]; } frame+=1; }
export function main(): void {}

```

For each N, a fresh Context ran setup and then 3,000 host calls to `tick`.
The host bracketed each export with script enter and exit. It reset statistics after setup, before the first frame.
It read the record before and after each call. `CLOCK_MONOTONIC` measured the bracketed call time.
The host used budgets of 25,000, 50,000, and 100,000 words. The default is 50,000.
The pause sum for a frame is the difference in `total_ns`.
The largest single pause is `max_ns` after all frames, with setup excluded.
The median is sorted index 1,500; p99 is sorted index 2,970. Each sample has 3,000 values, including zero-pause frames.

The record fields are `automatic_collections`, `explicit_collections`, `total_ns`, `max_ns`, `last_ns`,
`last_words_read`, `max_words_read`, `last_live_bytes_after`, `mark_steps`, `forced_ends`, `max_pause_words_read`,
`sweep_steps`, `max_pause_slots_swept`, and `late_sweeps`.
Source: `runtime/include/subscript_runtime.h`, lines 269 to 344.
`runtime/src/context/collection_stats.rs`, `add_pause`, lines 215 to 220, adds each pause time to `total_ns`.

| N | Budget | Pause sum median / p99 / max, ms | Frame median / p99 / max, ms | Largest single pause, ms | Final reserved bytes |
|---:|---:|---|---|---:|---:|
| 20000 | 50000 | 0.000000 / 0.379167 / 1.089208 | 0.261000 / 0.728000 / 1.681000 | 0.560250 | 46563312 |
| 20000 | 25000 | 0.000000 / 0.397124 / 0.504458 | 0.260000 / 0.691000 / 0.884000 | 0.197667 | 45948912 |
| 20000 | 100000 | 0.000000 / 0.468583 / 0.540125 | 0.259000 / 0.742000 / 0.877000 | 0.540125 | 47931376 |
| 200000 | 50000 | 0.000000 / 2.503792 / 4.206249 | 0.266000 / 2.866000 / 4.510000 | 0.632458 | 57198576 |
| 200000 | 25000 | 0.000000 / 2.328248 / 3.966630 | 0.264000 / 2.690000 / 4.319000 | 0.312667 | 56854512 |
| 200000 | 100000 | 0.000000 / 2.602874 / 4.239625 | 0.264000 / 2.952000 / 4.571000 | 1.027833 | 57677808 |

The following bins count every pause, including each start, mark step, end try, and sweep step.
All three samples give identical bins and maximum counts for each condition.

| N | Budget | 0 | 1 | 2 | 3 to 5 | 6 to 10 | More than 10 | Maximum pauses per frame |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 20000 | 25000 | 2556 | 297 | 81 | 16 | 50 | 0 | 7 |
| 20000 | 50000 | 2687 | 246 | 14 | 53 | 0 | 0 | 4 |
| 20000 | 100000 | 2806 | 134 | 14 | 46 | 0 | 0 | 3 |
| 200000 | 25000 | 2482 | 184 | 180 | 16 | 29 | 109 | 24 |
| 200000 | 50000 | 2549 | 295 | 14 | 30 | 72 | 40 | 13 |
| 200000 | 100000 | 2672 | 185 | 22 | 87 | 34 | 0 | 7 |

Each range below gives the smallest and largest result across three samples. Times are milliseconds.

| N | Budget | Median pause sum range | p99 pause sum range | Maximum pause sum range | Largest single pause range |
|---:|---:|---|---|---|---|
| 20000 | 25000 | 0.000000–0.000000 | 0.343831–0.355501 | 0.491917–0.935792 | 0.157084–0.307958 |
| 20000 | 50000 | 0.000000–0.000000 | 0.340251–0.361626 | 0.474250–0.501208 | 0.278667–0.282625 |
| 20000 | 100000 | 0.000000–0.000000 | 0.479000–0.481166 | 0.542959–0.546917 | 0.542959–0.546917 |
| 200000 | 25000 | 0.000000–0.000000 | 2.347496–2.685082 | 4.111580–4.576537 | 0.277667–0.304959 |
| 200000 | 50000 | 0.000000–0.000000 | 2.373207–2.439335 | 4.217416–4.397041 | 0.534750–0.622916 |
| 200000 | 100000 | 0.000000–0.000000 | 2.496083–2.616125 | 3.950708–5.232209 | 1.133708–1.286334 |

The frame with the largest pause sum has the following count and sum in each sample.

| N | Budget | Sample 1: count / ms | Sample 2: count / ms | Sample 3: count / ms |
|---:|---:|---|---|---|
| 20000 | 25000 | 6 / 0.935792 | 6 / 0.495750 | 6 / 0.491917 |
| 20000 | 50000 | 4 / 0.498333 | 4 / 0.474250 | 4 / 0.501208 |
| 20000 | 100000 | 1 / 0.546917 | 1 / 0.542959 | 1 / 0.543958 |
| 200000 | 25000 | 20 / 4.576537 | 20 / 4.111580 | 20 / 4.511875 |
| 200000 | 50000 | 11 / 4.238086 | 11 / 4.217416 | 10 / 4.397041 |
| 200000 | 100000 | 5 / 4.380623 | 5 / 5.232209 | 5 / 3.950708 |

At N = 200000 and budget 50000, 142 frames contain more than two pauses in each sample.
Those frames contain 46 starts, 1088 mark steps, 50 end tries, and zero sweep steps: 1184 pauses in total.
An end try that leaves mark work counts as an end try here, although the public `mark_steps` field includes it.
These category totals are identical across all three samples.

`codegen/src/lir/collection_poll.rs` inserts a poll on the backedge of an allocation-capable loop.
`codegen/src/cemit/graph.rs`, `emit_collection_poll`, reads the pending flag and calls `subscript_rt_collect_poll` when it is nonzero.
`runtime/src/context/collection.rs`, `collect_poll`, runs automatic collection when the flag is nonzero and no trap exists.
`note_allocation` sets that flag when requested bytes exceed `pending_at`.
`runtime/src/context/mark_cycle.rs`, `place_next_pause`, leaves the flag set for an end try or a late mark step.
Otherwise it schedules the next mark pause after another allocation-byte interval.
The next loop-backedge poll can therefore run another pause inside the same `tick` call.
The outermost host exit can also run a pause. One `tick` call does not impose one-pause semantics.

All 18 samples complete 3000 frames with trap kind 0. Reserved bytes remain below 58 million.
The default-budget maximum frame pause sum ranges from 4.217416 to 4.397041 ms at N = 200000.
The largest single pause ranges from 0.534750 to 0.622916 ms.
Not measured: real application frame deadlines, other programs, or the development tier.

## E. The host-timed level with one step for each frame

The program and the frame loop of part D, at `9001b817`, ship tier.
The host sets mode 0. After each call of `tick`, outside the script
bracket, it calls `subscript_rt_ctx_collect_step` one time if a cycle
is in progress, or if the live bytes grew by more than the headroom
since the end of the last cycle. The host reads the clock around the
step. One sample for each row; the row of the default budget has two.

| N | Budget, words | Headroom, MiB | Frames with a pause | Cycles | Largest pause, ms | Frame median / p99 / max, ms | Largest reserved, MiB |
|---:|---:|---:|---:|---:|---:|---|---:|
| 20,000 | 50,000 | 16 | 575 | 72 | 0.55 | 0.26 / 0.62 / 1.09 | 39.3 |
| 200,000 | 50,000 | 16 | 1,353 | 48 | 0.65 to 0.73 | 0.36 / 0.88 / 1.15 to 1.17 | 77.5 |
| 200,000 | 25,000 | 16 | 1,889 | 32 | 0.48 | 0.38 / 0.77 / 1.08 | 118.7 |
| 200,000 | 50,000 | 4 | 2,263 | 88 | 0.78 | 0.48 / 0.94 / 1.16 | 54.7 |
| 200,000 | 200,000 | 16 | 629 | 70 | 1.85 | 0.27 / 1.73 / 2.12 | 50.3 |

Each frame has at most one pause. At N = 200,000 and the default
budget the largest frame is 1.15 to 1.17 ms, against 4.3 to 4.6 ms in
the automatic level (part D). The reserved bytes are larger with the
same headroom (77.5 against 54.5 MiB), because one step for each
frame makes a cycle 28 frames long. A headroom of 4 MiB gives the
reserved bytes of the automatic level. Half the budget makes the
cycle longer and the reserved bytes larger.

The record counts a cycle that the host steps in
`automatic_collections`.

Not measured: a host that runs more than one step in a frame with
time left, and the development tier.

