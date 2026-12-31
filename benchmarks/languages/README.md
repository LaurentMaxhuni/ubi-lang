# Ubi compared with other languages

The same small programs in Ubi, Rust, Go, JavaScript, Blood and Rattle, run in one Linux container.
Rerun them after a change to see whether it helped.

## Run it

You need Docker on an x86-64 computer with AVX2. The first image build downloads about 1 GB.

```sh
docker build -t ubi-bench benchmarks/languages
docker run --rm --network none -v "$PWD/benchmarks/languages:/bench:ro" ubi-bench \
  python3 /bench/run.py > report.json
python3 benchmarks/languages/report.py report.json
```

Add `--only speed`, `--only small` or `--only builds` for one part, and `--langs "Ubi native,Rust"` for some languages.
To test another Ubi, mount a Linux `ubi` over the one in the image with `-v /path/to/ubi:/opt/ubi/ubi:ro`.

## Programs

| Name | What it does |
| --- | --- |
| calls | Recursive Fibonacci of 42 |
| floats | Mandelbrot set, 1,000 by 1,000 points |
| lists | Fill, filter, map and add up a list of 1,000,000 numbers, 20 times |
| words | Join 200,000 words, split them and count each one in a map |
| records | Move 1,000 records 5,000 times, making a new list each time |

The small size uses a fraction of that data. There, starting the program takes up much of the time for fast languages.

## How it is measured

- Every language must print the same answer.
- Each time is the median of seven runs. The languages take turns. It includes starting the program.
- A program that needs more than 20 seconds is stopped.
- Build times come from generated programs of 100 to 200 lines and 14,000 to 17,000 lines. An edit changes one number. The median is of five edits.
- Ubi, Blood and Rattle stop on integer overflow. A normal Rust release build, Go and JavaScript don't, so there is also a Rust build with that check.
- Blood targets newer processors (x86-64-v3) by default, and Rattle needs one. Rust, Go and Ubi target any x86-64 processor.
- Rattle runs the Rust source in its Rust dialect, without proofs. It is an unofficial build, checked against the hash that independent builds report.

These are small programs on one computer. They don't show how a full app performs. JSON and servers aren't covered yet.

## Ubi on `dev` after 0.5.0

These use the full-size programs on Windows 11, on the same PC as the results below but outside the container.
Compare the rows here with each other, not with the tables below. The other languages have not been measured again.
Times are medians and include starting the program: five runs for native, three for JavaScript. The two versions took turns.

| | calls | floats | lists | words | records |
| --- | ---: | ---: | ---: | ---: | ---: |
| Ubi 0.5.0 native | 1.32 s | 141 ms | over 20 s | over 20 s | 94 ms |
| Ubi `dev` native | 1.32 s | 140 ms | 93 ms | 59 ms | 19 ms |
| Ubi 0.5.0 JavaScript | over 20 s | 3.23 s | over 20 s | over 20 s | 4.69 s |
| Ubi `dev` JavaScript | 6.48 s | 839 ms | 1.30 s | 221 ms | 4.59 s |

Lists and maps now change in place when nothing else shares them, large maps find keys by hash, and JavaScript integers no longer use `BigInt`.
Recursive calls and records are still slow in the JavaScript output. Measured at commit 54b6c54.

## Results for Ubi 0.5.0

Measured on AMD Ryzen 7 7800X3D 8-Core Processor, Docker on Windows. Raw data: [0.5.0.json](results/0.5.0.json).

Ubi 0.5.0; Rust 1.97.1; Go 1.27.5; Node v22.23.4; Blood 0.0.28; Rattle 3237c1496.

### Full size, time

| | calls | floats | lists | words | records |
| --- | ---: | ---: | ---: | ---: | ---: |
| Ubi native | 1.42 s | 125.6 ms | over 20 s | over 20 s | 46.8 ms |
| Ubi JavaScript | over 20 s | 2.19 s | over 20 s | over 20 s | 3.71 s |
| Rust | 471.9 ms | 114.5 ms | 114.9 ms | 24.9 ms | 7.8 ms |
| Rust, overflow checks | 844.1 ms | 127.7 ms | 115.3 ms | 24.6 ms | 10 ms |
| Go | 945.8 ms | 111.5 ms | 252.1 ms | 30.2 ms | 110.1 ms |
| Node | 2.05 s | 148.1 ms | 812.7 ms | 89.6 ms | 135.2 ms |
| Blood | 843.5 ms | 125.4 ms | 47.4 ms | 11.7 ms | 6.3 ms |
| Rattle | 946.2 ms | 110 ms | 55.1 ms | 13.3 ms | 11.8 ms |

### Full size, peak memory in MB

| | calls | floats | lists | words | records |
| --- | ---: | ---: | ---: | ---: | ---: |
| Ubi native | 2.4 | 2.4 | – | – | 2.4 |
| Ubi JavaScript | – | 58.7 | – | – | 88.0 |
| Rust | 2.0 | 2.0 | 8.4 | 13.5 | 2.2 |
| Rust, overflow checks | 2.0 | 2.0 | 8.4 | 13.5 | 2.1 |
| Go | 2.0 | 1.9 | 21.2 | 18.6 | 6.8 |
| Node | 51.0 | 53.1 | 159.1 | 87.2 | 83.4 |
| Blood | 1.5 | 1.4 | 6.8 | 7.2 | 1.8 |
| Rattle | 0.2 | 0.2 | 7.4 | 9.2 | 0.2 |

### Small size, time

| | calls | floats | lists | words | records |
| --- | ---: | ---: | ---: | ---: | ---: |
| Ubi native | 1.6 ms | 1.2 ms | 404.1 ms | 597.4 ms | 2.7 ms |
| Ubi JavaScript | 47.5 ms | 38.7 ms | over 20 s | 808.2 ms | 93.7 ms |
| Ubi interpreter | 128.9 ms | 24.2 ms | 319.6 ms | 205.8 ms | 97.5 ms |
| Rust | 1.1 ms | 1 ms | 2.2 ms | 1.8 ms | 1.1 ms |
| Rust, overflow checks | 1.2 ms | 1 ms | 2 ms | 1.7 ms | 1.2 ms |
| Go | 2.3 ms | 1.9 ms | 9 ms | 2.6 ms | 3.9 ms |
| Node | 26.2 ms | 28.4 ms | 38.9 ms | 26.3 ms | 32.1 ms |
| Blood | 1 ms | 0.8 ms | 1.8 ms | 1.1 ms | 0.9 ms |
| Rattle | 0.7 ms | 0.4 ms | 1.8 ms | 1 ms | 0.7 ms |

### Small size, peak memory in MB

| | calls | floats | lists | words | records |
| --- | ---: | ---: | ---: | ---: | ---: |
| Ubi native | 2.2 | 2.4 | 2.8 | 2.7 | 2.4 |
| Ubi JavaScript | 56.5 | 57.2 | – | 87.4 | 64.2 |
| Ubi interpreter | 8.2 | 8.1 | 9.4 | 8.9 | 10.1 |
| Rust | 2.0 | 2.0 | 2.2 | 2.4 | 2.1 |
| Rust, overflow checks | 2.0 | 2.0 | 2.2 | 2.4 | 2.1 |
| Go | 2.0 | 2.0 | 7.2 | 2.6 | 4.1 |
| Node | 51.1 | 52.9 | 56.3 | 46.8 | 55.4 |
| Blood | 1.5 | 1.5 | 1.9 | 1.9 | 1.9 |
| Rattle | 0.2 | 0.2 | 0.2 | 0.8 | 0.2 |

### Build, small program (149 lines of Ubi)

| | First build | After an edit | Program size |
| --- | ---: | ---: | ---: |
| Ubi native, release | 239 ms | 241 ms | 4,284 KB |
| Ubi JavaScript, release | 7 ms | 6 ms | – |
| Rust, release | 76 ms | 77 ms | 4,252 KB |
| Rust, development | 81 ms | 75 ms | 4,271 KB |
| Rust, overflow checks, release | 77 ms | 78 ms | 4,252 KB |
| Go, release | 123 ms | 123 ms | 2,294 KB |
| Blood, release | 299 ms | 148 ms | 105 KB |
| Blood, development | 306 ms | 146 ms | 330 KB |
| Rattle, release | 137 ms | 123 ms | 85 KB |
| Rattle, development | 35 ms | 34 ms | 95 KB |
| Ubi native, check only | 3 ms | 3 ms | – |

### Build, large program (14,504 lines of Ubi)

| | First build | After an edit | Program size |
| --- | ---: | ---: | ---: |
| Ubi native, release | 8.99 s | 8.75 s | 4,284 KB |
| Ubi JavaScript, release | 159 ms | 164 ms | – |
| Rust, release | 505 ms | 496 ms | 4,252 KB |
| Rust, development | 852 ms | 524 ms | 5,971 KB |
| Rust, overflow checks, release | 674 ms | 682 ms | 4,252 KB |
| Go, release | 425 ms | 434 ms | 2,755 KB |
| Blood, release | 927 ms | 456 ms | 299 KB |
| Blood, development | 698 ms | 306 ms | 2,196 KB |
| Rattle, release | 199 ms | 195 ms | 368 KB |
| Rattle, development | 81 ms | 83 ms | 911 KB |
| Ubi native, check only | 136 ms | 115 ms | – |
