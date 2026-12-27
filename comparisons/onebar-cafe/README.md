# With and without: a café website

One brief, two agents. Both were asked to build the same small website. One
was told to use the onebar skill. The other was told nothing about page
weight. Both results were weighed with the same scale and then opened in a
real browser.

<p align="center"><img src="side-by-side.jpg" width="900" alt="The two café websites side by side on a desktop and a phone screen: the home pages and the galleries. Both have a dawn picture of a mountain village, a serif heading typeface and a grid of bakery pictures."></p>

## The result

What a visitor's browser fetches for each page, on a phone screen, scrolled
to the end so that every picture has loaded:

| Page | With the skill | Without | |
|---|---:|---:|---:|
| Home | 80.9 kB | 269.3 kB | 3.3 times |
| Menu | 21.5 kB | 185.1 kB | 8.6 times |
| Gallery | 82.5 kB | 282.7 kB | 3.4 times |
| Visit | 22.2 kB | 134.6 kB | 6.1 times |

On a desktop screen the home pages are 97.4 kB and 227.7 kB; the other pages
weigh the same as on the phone.

What the scale said, reading the files:

<p align="center"><img src="with.svg" width="780" alt="onebar scorecard for the site built with the skill: all four pages pass, between 21.5 and 51.9 kB."></p>
<p align="center"><img src="without.svg" width="780" alt="onebar scorecard for the site built without the skill: all four pages are over the 100 kB budget, between 138.0 and 179.9 kB, and the three font files are the heaviest things on every page."></p>

Other differences:

| | With the skill | Without |
|---|---:|---:|
| The folder to upload | 2.1 MB, 67 files | 12 MB, 138 files |
| The largest picture a visitor can open | 92 kB | 220 kB (365 kB in a browser without AVIF) |
| Requests to other hosts | 0 | 0 |

## Where the weight went

The home page on a phone, by kind:

| | With the skill | Without |
|---|---:|---:|
| Fonts | 12.3 kB | 117.2 kB |
| Pictures | 59.2 kB | 136.9 kB |
| Styles | 4.1 kB | 7.0 kB |
| Script | 2.1 kB | 4.4 kB |
| The page itself | 3.2 kB | 3.8 kB |

Fonts are most of it. Both sites use the same heading typeface. The site
built without the skill ships it as two variable files plus a third for body
text, 117 kB on every page. The site built with the skill ships one file
with a single weight of it, 12 kB, and sets body text in the fonts the
visitor already has.

The agent without the skill was not careless. It used a modern picture
format, several sizes of every picture, and cut its fonts down too. Nothing
in its brief gave it a number to stop at, so it stopped where the site
looked right. That is the difference a budget and a scale make.

## What it cost

| | With the skill | Without |
|---|---:|---:|
| Time | 47 minutes | 43 minutes |
| Tokens | 324,000 | 363,000 |
| Tool calls | 47 | 80 |

Building to the budget took about as long and used no more of the model.

## What it showed about the scale

Running a real site through the scale turned up three things. Two are fixed
in the change that added this page.

- **Pictures marked lazy are not counted, and some of them load at once.**
  The scale reads the gallery built with the skill as 51.9 kB in 10
  requests. A browser fetches 82.5 kB in 16 requests as soon as the page
  opens, because a lazy picture that is on or near the screen is loaded
  straight away. The page is still under 100 kB, but it is over the limit
  of 10 requests, and the scale passed it. The agent with the skill found
  this itself, measured it in a browser and reported it. The scale could
  not see it at the time. It has since been given a `--browser` mode that
  does.
- **A form that sends was taken for a script that loads.** The site built
  without the skill posts its contact form with `fetch`, and the new
  warning about scripts that load more fired on all four pages. A `fetch`
  that only sends is no longer counted.
- **The scorecard card ran off its edge** on a long line, and drew a
  warning as a failure. Fixed.

## How far to trust this

- It is one run of each. Another run would give other numbers. It is an
  example, not a statistic.
- Both agents were the same Claude model in fresh sessions. Neither saw the
  other's work.
- The brief, the skill and this page have the same author.
- The brief required every font, script and picture to live in the folder,
  so that every byte could be weighed. Without that rule the agent without
  the skill might have loaded fonts or a framework from another host, which
  the scale would have flagged and not weighed.
- The pictures are drawn stand-ins, not photographs. Real photographs
  compress differently.
- The two sites are 14 MB together and are not in this repository.

## The brief and the method

[brief.md](brief.md) is the brief, word for word. The agent with the skill
got one more paragraph in front of it: use the onebar skill, read its
`SKILL.md` first and follow it.

The scorecards are the scale's own output:
[with-scorecard.txt](with-scorecard.txt) and
[without-scorecard.txt](without-scorecard.txt).

The browser numbers come from [browser.py](browser.py), which opens every
page of both sites in headless Chrome on a phone screen (360 px wide, 2x)
and a desktop screen (1440 px), waits for the network to go quiet, scrolls
to the end and writes down every file fetched. [sizes.mjs](sizes.mjs) adds
them up with the scale's own arithmetic: text as gzip, everything else as
it is on disk. The full table is in [browser.json](browser.json).
