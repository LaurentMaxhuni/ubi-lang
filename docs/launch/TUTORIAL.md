# Why I test a Ubi counter with two clicks

A counter that always returns two passes a surprising test. Start at zero, click once and check whether the result is two.

Click again and the bug becomes obvious.

I’m building [Ubi](https://github.com/LaurentMaxhuni/ubi-lang), a statically typed programming language. I used AI coding agents extensively on the implementation. Here’s a small exercise you can use to check its behavior yourself.

## Start in the browser

Open the [playground](https://ubi-lang.vercel.app/playground.html) and choose **Ubi UI · Stars**. In `main.ubi`, find this branch of the event handler.

```ubi
Event.Activate(Message.Add) => n + 1,
```

Change the final number to `2`, click **Run** and press **Add a star** twice. You should see **Stars: 4**.

For a deliberate bug, replace `n + 2` with the constant `2`. Run it again. The first click looks right. The second leaves the score at two. Restore `n + 2` when you’re done.

## Reproduce the same idea on desktop

The desktop starter calls its message `Increment` and its state `model`. This is a separate project from the Stars demo. Install the [v0.2.0 CLI](https://github.com/LaurentMaxhuni/ubi-lang/releases/tag/v0.2.0) and start in an empty directory.

```sh
ubi add @ubi/ui
ubi generate counter
ubi test tests/counter.ubi
```

The generated test expects one. Before changing the code, append this function to `tests/counter.ubi`. It reuses the imports already in the file.

```ubi
export fn test_two_clicks() -> bool {
    let first = update(init(), Event.Activate(Message.Increment))
    let second = update(first, Event.Activate(Message.Increment))
    init() == 0 and first == 2 and second == 4
}
```

Run `ubi test tests/counter.ubi` again. The new test should fail. It describes behavior we haven't implemented yet.

## Make it pass

In `src/counter.ubi`, change `model + 1` to `model + 2`. Adjust the original `test_increment` expectation from `1` to `2`. Run the tests.

```text
PASS test_increment
PASS test_two_clicks
2 passed, 0 failed
```

The important detail is `update(first, ...)`. The second call starts with the state returned by the first call. Passing `init()` each time would only test the first click twice.

## Check the actual button

```sh
ubi ui src/counter.ubi
```

Click the button twice and check that the display reaches four. The unit test checks the state transition. The window checks that a real button sends the right message and displays the result.

For a next exercise, add a reset message and write a test that increments twice, resets, then increments again. What should the final number be?

[Browse working examples](https://ubi-lang.vercel.app/showcase.html) · [Discuss your first Ubi project](https://github.com/LaurentMaxhuni/ubi-lang/discussions/23)
