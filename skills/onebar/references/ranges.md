# The ranges

One limit can't fit a café menu and a map application. A range is a page
weight and the number of requests that goes with it. The human picks one, or
gives a number of their own; you build to it.

| Range | Per page | Requests | Download on slow 4G | For |
|---|---|---|---|---|
| **1 bar** (default) | 100 kB | 10 | 0.5 s | text, drawings, a photo or two: shops, menus, landing pages |
| **2 bars** | 300 kB | 20 | 1.5 s | several photos: portfolios, blogs, product pages |
| **3 bars** | 1 MB | 40 | 5 s | many photos or real behaviour: galleries, stores, small web apps |
| **4 bars** | 2.5 MB | 75 | 12.5 s | large web apps, maps, video |

The bars are a name for how much signal a page asks for. They are not a
measurement of any phone or network.

The download column is arithmetic: the page's weight at 1.6 Mbit/s, the rate
browser tools call slow 4G. It leaves out connecting, the server's own time
and running scripts, so a real visit takes longer. It is there because "five
seconds" means more to most people than "1 MB".

`onebar ranges` prints this table.

## Helping someone choose

Start from what the page is for.

- People reach it from a phone, outdoors, in a hurry (opening hours, a menu,
  a timetable, a ticket): **1 bar**.
- The pictures are why they came, and there are a handful: **2 bars**.
- The pictures or the tool are the whole point: **3 bars**.
- It is an application people open once and stay in, on a good connection:
  **4 bars**.

Between two, name both and say what the smaller one would cost them. Most
sites are mixed. Give the site the smaller range and the one heavy page its
own:

```json
{ "bars": 1, "pages": { "/gallery.html": { "bars": 3 } } }
```

## A number of their own

Any size works, larger than the last range too:

```json
{ "budget": "450kb" }
```

**Requests follow the weight.** Without this, a page allowed 450 kB would
still be held to 10 requests and could never spend it. The scale uses the
request limit of the lightest range that holds the weight: 40 for 450 kB.
Past 2.5 MB it stays at 75. Write `"requests"` yourself to set another; a
number someone wrote down always wins.

## Which limit counts

From strongest to weakest:

1. a page's own entry under `"pages"`,
2. `--bars`, `--budget` and `--requests`,
3. `"bars"`, `"budget"` and `"requests"` in `onebar.json`,
4. 1 bar.

In one place, a number wins over the range beside it:
`{ "bars": 3, "budget": "500kb" }` is 500 kB with the 40 requests of 3 bars.
`--bars` or `--budget` starts afresh and ignores the limits in the file, so a
request limit meant for another weight doesn't linger.

The first line of the scorecard says which limit was used. `default, nobody
chose` means just that.

## Where the numbers come from

- **1 bar** is the limit this skill began with. The example site and the
  [café comparison](https://github.com/likeBloodMoon/strawweight/blob/main/comparisons/onebar-cafe/README.md)
  show what fits in it.
- **4 bars** is about the web as it is. The HTTP Archive puts the median
  mobile home page at roughly 2.5 MB and 75 requests in July 2025
  ([Web Almanac 2025, Page Weight](https://almanac.httparchive.org/en/2025/page-weight)).
  A page over it is heavier than most home pages.
- **2 and 3 bars** are round steps in between, each about three times the
  one before. They are a choice, not a finding.
