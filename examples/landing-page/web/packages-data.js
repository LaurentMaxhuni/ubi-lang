// One source for the library browser, editor import picker and runnable examples.
export const packages = [
  {
    slug: 'date',
    category: 'Calendar',
    symbols: 'validDate, isoDate',
    icon: 'M4 5h16v16H4z M4 10h16 M8 3v4 M16 3v4 M8 14h2 M14 14h2 M8 17h2',
    description: 'Check calendar dates and format them as ISO strings.',
    usage:
      'Try changing 2028 to 2027. February 29 only exists in a leap year, so the same function will return the fallback message.',
    api: [
      [
        'validDate(year, month, day)',
        'Checks the day against the length of the month for years 1 to 9999.',
      ],
      ['isoDate(year, month, day)', 'Returns Some with a YYYY-MM-DD string for a valid date, or None.'],
    ],
    generator: 'date-test',
    source: `import { isoDate } from "@ubi/date";

export fn main() string {
    match (isoDate(2028, 2, 29)) {
        Option.Some(day) => day,
        Option.None => "Invalid date"
    }
}`,
  },
  {
    slug: 'forms',
    category: 'Validation',
    symbols: 'textField',
    icon: 'M6 4h12v17H6z M10 4V2h4v2 M9 11l2 2 4-5 M9 17h6',
    description: 'Trim text and return typed validation errors for form fields.',
    usage:
      'The first argument is the raw input. Replace Ada with a single letter to trigger TooShort, or use spaces to trigger Required.',
    api: [
      [
        'textField(raw, minimum, maximum)',
        'Trims the text, then checks the inclusive length bounds. Returns Result<string, FieldError>.',
      ],
      ['FieldError', 'Match Required, TooShort(minimum), TooLong(maximum) or InvalidBounds.'],
    ],
    source: `import { textField, FieldError } from "@ubi/forms";

export fn main() Result<string, FieldError> {
    textField("  Ada  ", 2, 20)
}`,
  },
  {
    slug: 'http',
    version: '0.2.0',
    category: 'Requests',
    symbols: 'postJson',
    icon: 'M2 12h20 M12 2a10 10 0 1 0 0 20 10 10 0 1 0 0-20 M12 2c-6 5-6 15 0 20 6-5 6-15 0-20',
    description: 'Send a JSON body through an explicit HTTP client.',
    usage:
      'The playground supplies a local echo client. Change the body to inspect the request without sending anything over the network. In a real host, supply an Http capability and check the returned status.',
    api: [
      [
        'postJson(client, url, body)',
        'Awaits a POST with a JSON content type. Success contains the status, headers and response text. Handle HostError on failure.',
      ],
    ],
    source: `import { postJson } from "@ubi/http";

export async fn main(client: Http)
    Result<(int, string, string), HostError> effects(http) {
    let url = "https://example.invalid/flights"
    let body = "{\\"pilot\\":\\"Ada\\"}"
    await postJson(client, url, body)
}`,
  },
  {
    slug: 'pattern',
    category: 'Text',
    symbols: 'regexMatch, regexSearch',
    icon: 'M9 3v10 M4 6l10 5 M4 11l10-5 M16 17l5 5 M17 13a4 4 0 1 0-8 0 4 4 0 1 0 8 0',
    description: 'Match a whole string or find a pattern inside a longer one.',
    usage:
      'Change UB204 to UB and run again. The plus sign requires at least one digit. Unsupported patterns, patterns above 64 characters and input above 256 characters return None.',
    api: [
      [
        'regexMatch(text, pattern)',
        'Checks the entire input. Supports literals, dot, digit escapes and the ?, + and * quantifiers.',
      ],
      [
        'regexSearch(text, pattern)',
        'Looks for a match anywhere in the input, including an empty match.',
      ],
    ],
    source: String.raw`import { regexMatch } from "@ubi/pattern";

export fn main() Option<bool> {
    regexMatch("UB204", "UB\\d+")
}`,
  },
  {
    slug: 'router',
    category: 'Navigation',
    symbols: 'navigate, current, back',
    icon: 'M6 4a2 2 0 1 0 0 4 2 2 0 1 0 0-4 M18 16a2 2 0 1 0 0 4 2 2 0 1 0 0-4 M8 6h8a3 3 0 0 1 0 6H8a3 3 0 0 0 0 6h8',
    description: 'Manage a typed stack of screens and keep the root screen when going back.',
    usage:
      'Run the example to return from Settings to Profile. Replace back(settings) with settings to keep the newest route. Your host decides how to display the current screen.',
    api: [
      ['navigate(routes, next)', 'Appends a route and returns the new stack.'],
      ['current(routes)', 'Returns the last route as an Option. An empty stack gives None.'],
      ['back(routes)', 'Removes the top route unless only the root remains.'],
    ],
    source: `import { navigate, current, back } from "@ubi/router";

export fn main() Option<string> {
    let profile = navigate(["Home"], "Profile")
    let settings = navigate(profile, "Settings")
    current(back(settings))
}`,
  },
  {
    slug: 'state',
    category: 'History',
    symbols: 'history, commit, value, undo, redo',
    icon: 'M3 4v6h6 M3 10a9 9 0 1 1 1 7 M12 7v6l4 2',
    description: 'Keep a history of immutable snapshots with undo and redo.',
    usage:
      'The example saves a new title and undoes it. Wrap undo(saved) in redo to restore the new title. Committing after undo discards the old redo branch.',
    api: [
      ['history(initial)', 'Starts a History with one snapshot.'],
      ['commit(state, next)', 'Records a new snapshot at the cursor.'],
      ['value(state)', 'Reads the current snapshot as an Option.'],
      ['undo(state) and redo(state)', 'Move the cursor one step without passing either end.'],
    ],
    source: `import { history, commit, value, undo, redo } from "@ubi/state";

export fn main() Option<string> {
    let draft = history("First draft")
    let saved = commit(draft, "Flight log")
    value(undo(saved))
}`,
  },
  {
    slug: 'ui',
    category: 'Interface',
    symbols: 'window, column, heading, button',
    icon: 'M3 3h7v7H3z M14 3h7v7h-7z M3 14h7v7H3z M14 14h7v7h-7z',
    description: 'Build interactive interfaces from typed components and events.',
    usage:
      'Press the counter to update its model. In the playground, change the starting value in init or edit the button label. UI preview rebuilds as you type.',
    api: [
      [
        'window(key, props, children)',
        'Creates the application root. Give each view a unique, stable key.',
      ],
      ['button(key, label, message, props)', 'Dispatches an Activate event to the update function.'],
    ],
    generator: 'counter',
    source: `import { View, Event, Prop } from "./ubi_modules/@ubi/ui/core.ubi";
import { window, button } from "@ubi/ui";

export enum Message { Add }
export fn init() int = 0

export fn update(n: int, event: Event<Message>) int {
    match (event) {
        Event.Activate(Message.Add) => n + 1,
        _ => n
    }
}

export fn view(n: int) View<Message> {
    window("app", [], [
        button("counter", f"Count: {n}", Message.Add, [Prop.Width(180)])
    ])
}`,
  },
].map((item) => ({ version: '0.1.0', ...item, name: '@ubi/' + item.slug }));
export function outputText({ result, echo }) {
  if (echo && result?.tag === 'Ok' && Array.isArray(result.values?.[0])) {
    const [status, , body] = result.values[0];
    try {
      const request = JSON.parse(body);
      return [status + ' OK', request.method + ' ' + request.url, request.headers, request.body].join(
        '\n',
      );
    } catch {
      /* Display other result shapes unchanged. */
    }
  }
  return typeof result === 'string' ? result || '""' : JSON.stringify(result, null, 2);
}
