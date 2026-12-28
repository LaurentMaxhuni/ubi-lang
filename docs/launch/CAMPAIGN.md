# Ubi launch kit

**Lead with the playground.** Give someone one small edit they can try in a minute. The first question to answer is where they got stuck. The second is what they would build next.

These are drafts for the maintainer. No posts have been published or scheduled. The public demo is free to try without a login. The installable release used here is v0.2.0. Mobile is in preview. Reserve the universal starter for a separate 0.3 development update.

## Suggested rollout

| When | Channel | What to share | What to watch |
| --- | --- | --- | --- |
| First session | X and LinkedIn | Playground screenshot and a direct link | Can people reproduce the edit? |
| Next available support window | Show HN | A personal account and the runnable playground | Be present to answer technical questions |
| After the first fixes | One relevant Reddit community and DEV | A concrete design question or the tutorial | Collect small reproducible examples |
| Later in the week | GitHub Discussions | A community update crediting a contribution | Which examples do people remix? |
| After onboarding is repeatable | Product Hunt | Screenshot gallery and maker introduction | Do visitors try an example or open an issue? |

Before publishing, check the live community rules, disclosure requirements and any release changes. Pick one Reddit audience at a time. Record the source of useful feedback, then compare new stars, distinct external contributors, issues with reproducers and first pull requests after 24 hours and seven days. Count contributors separately from stars.

## X thread

**1**

I made a programming language called Ubi. Try changing one number in the browser demo.

Open Stars, change n + 1 to n + 2, hit Run and click twice. You should see Stars: 4.

https://ubi-lang.vercel.app/playground.html

**2**

The button sends a message. A typed function decides what the next number should be. That means I can test two clicks without opening a window.

The same idea runs a packing list, a flashcard deck and a table tennis scoreboard.

https://ubi-lang.vercel.app/showcase.html

**3**

Ubi is open source and pre-1.0. I used AI coding agents extensively to build it. If you try it, I’d love a tiny program that surprised you, especially if the error message left you guessing.

https://github.com/LaurentMaxhuni/ubi-lang/discussions/23

**4**

Want to make a first contribution? You can work on Ubi’s libraries in Ubi itself. Pick an issue, run its test command and tell us what you found.

https://github.com/LaurentMaxhuni/ubi-lang/contribute

## LinkedIn

I built a programming language, then used it to build its own website.

Ubi code defines the pages and calculates the balloon’s altitude. JavaScript draws the landscape and connects browser events. You can open the playground, change a function and see the result without installing the compiler.

One small experiment in the playground is my favorite way to explain the language. Change a counter to add two. Click twice. Now write a test that would catch a function that always returned two.

Ubi is statically typed, open source and still pre-1.0. I directed AI coding agents through much of the implementation. Community contributions have already made the examples easier to run.

If you have a minute, try the demo. Which part would you want explained before you built something of your own?

https://ubi-lang.vercel.app/playground.html

## Reddit · choose one angle

### r/ProgrammingLanguages

**Title** — How should a language explain an unhandled empty list to a beginner?

I’m working on Ubi, a statically typed language with a Rust compiler. Indexing a list produces an Option. A small example from the language tour looks like this.

```ubi
match (open[0]) {
    Option.Some(task) => task.title,
    Option.None => "All done",
}
```

I like that the empty case is visible. I’m curious about the teaching cost of introducing pattern matching this early. Would you show this before loops, or start with a more specific library helper? If you’ve taught a similar language, what confused people most?

Full example and tests: https://github.com/LaurentMaxhuni/ubi-lang/blob/main/docs/TOUR.md

### r/SideProject

**Title** — I built a language and a playground where you can edit a tiny app in the browser

I’m making Ubi, an open-source programming language. I used AI coding agents for much of the implementation. The part I’d love feedback on is the first minute.

Try the packing list. Can you find where the app decides it’s ready for takeoff and change that message? I’m interested in where you looked first and whether the editor helped when you made a mistake.

https://ubi-lang.vercel.app/playground.html?example=packing

### r/rust

**Title** — Sharing a checked program between an interpreter and two emitters in Rust

I’m building Ubi in Rust. The interpreter consumes the checked analysis, while the JavaScript and Rust emitters share an intermediate representation. A passing interpreter test still leaves two questions about lowering and emitted behavior.

For people who maintain multiple backends, where do you get the most value from shared fixtures? I’m particularly interested in examples where the output matches but error behavior differs. The compiled backend still supports a subset of the language.

Architecture and source links: https://github.com/LaurentMaxhuni/ubi-lang/blob/main/ARCHITECTURE.md

## Show HN · personal submission checklist

[Show HN guidelines](https://news.ycombinator.com/showhn.html) · [Site guidelines](https://news.ycombinator.com/newsguidelines.html)

- Write your own title, submission and comments from scratch. HN prohibits generated and AI-edited text.
- Use the required Show HN prefix and submit the [runnable playground](https://ubi-lang.vercel.app/playground.html).
- Explain your own motivation, the choices you made, how you used AI tools and one limitation you want feedback on.
- Keep the [source](https://github.com/LaurentMaxhuni/ubi-lang), [spec](https://github.com/LaurentMaxhuni/ubi-lang/blob/main/SPEC.md) and a small reproducer at hand. Avoid soliciting votes.

## Product Hunt

**Name** — Ubi

**Tagline** — A typed language you can try in your browser

**Description**

Build websites, desktop apps, APIs and command-line tools in Ubi. Edit a working app in the browser, test its logic and explore the open-source compiler. The CLI runs on Windows, macOS and Linux. Mobile support is in preview.

**Maker comment**

I started Ubi because I wanted to write more of an application in a single language. I’ve used AI coding agents extensively, and I’m sharing the compiler and its tests so others can challenge the design.

For a quick tour, open the packing list and change the message that appears when everything is checked off. If you’d rather start from the command line, try the language tour in the repository.

What would you build first? I’d especially like to hear about a library or platform feature you’d need before you could start.

**Gallery order** — [website](gallery/1-website.png) · [playground](gallery/2-playground.png) · [showcase](gallery/3-showcase.png) · [roadmap](gallery/4-roadmap.png)

**Links** — [Website](https://ubi-lang.vercel.app/) · [Playground](https://ubi-lang.vercel.app/playground.html) · [Source](https://github.com/LaurentMaxhuni/ubi-lang)

## Follow-up

Publish [the hands-on tutorial](TUTORIAL.md) on DEV after checking the commands against the release you link. Credit contributors through their public work. Share one concrete change made in response to feedback and invite readers to test it.
