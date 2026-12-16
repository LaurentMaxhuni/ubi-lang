// Each preview and its playground project use the same standalone main.ubi.
const app = (imports, program) => `import { View, Event, Prop, Space, ButtonVariant } from "./ubi_modules/@ubi/ui/core.ubi";
import { window, card, heading, ${imports} } from "@ubi/ui";

${program}`;

export default [
  {
    slug: 'packing',
    icon: 'M4 7h16v14H4zM9 7V3h6v4M8 13l3 3 5-5',
    name: 'Packing list',
    category: 'Everyday',
    description: 'Get ready for a weekend flight. Check off each essential to see how much is left to pack.',
    source: app('checkbox, progressBar, text', `export record Bag { passport: bool, charger: bool, jacket: bool, tickets: bool }
export enum Message { Passport, Charger, Jacket, Tickets }

export fn init() Bag = Bag { passport: true, charger: false, jacket: false, tickets: true }

export fn update(b: Bag, event: Event<Message>) Bag {
    match (event) {
        Event.Toggle(Message.Passport, v) => Bag { ...b, passport: v },
        Event.Toggle(Message.Charger, v) => Bag { ...b, charger: v },
        Event.Toggle(Message.Jacket, v) => Bag { ...b, jacket: v },
        Event.Toggle(Message.Tickets, v) => Bag { ...b, tickets: v },
        _ => b
    }
}

export fn view(b: Bag) View<Message> {
    let items = [b.passport, b.charger, b.jacket, b.tickets];
    let count = length(filter(items, (packed: bool) => packed));
    let status = if (count == 4) { "Ready for takeoff!" } else { f"{count} of 4 packed" };
    window("app", [Prop.Center(true)], [
        card("bag", [Prop.Width(360), Prop.Gap(Space.Md)], [
            heading("trip", "Weekend in Lisbon", 2),
            text("count", status),
            progressBar("progress", "Packed", count * 25),
            checkbox("passport", "Passport", b.passport, Message.Passport, []),
            checkbox("tickets", "Boarding passes", b.tickets, Message.Tickets, []),
            checkbox("charger", "Phone charger", b.charger, Message.Charger, []),
            checkbox("jacket", "Rain jacket", b.jacket, Message.Jacket, [])
        ])
    ])
}`),
  },
  {
    slug: 'budget',
    icon: 'M4 6l13-3v4M4 7h16v13H4zM20 11h-6v5h6',
    name: 'Budget planner',
    category: 'Everyday',
    description: 'Divide a $2,000 monthly budget between essentials, savings and spending. Move either slider to rebalance the plan.',
    source: app('slider, text', `export record Plan { needs: int, savings: int }
export enum Message { Needs, Savings }
export fn init() Plan = Plan { needs: 50, savings: 20 }

export fn update(p: Plan, event: Event<Message>) Plan {
    match (event) {
        Event.Select(which, value) => match (parseInt(value)) {
            Option.Some(n) => match (which) {
                Message.Needs => Plan { ...p, needs: clamp(n, 0, 100 - p.savings) },
                Message.Savings => Plan { ...p, savings: clamp(n, 0, 100 - p.needs) }
            },
            Option.None => p
        },
        _ => p
    }
}

export fn view(p: Plan) View<Message> {
    let needs = 20 * p.needs;
    let saved = 20 * p.savings;
    let left = 2000 - needs - saved;
    window("app", [Prop.Center(true)], [
        card("plan", [Prop.Width(360), Prop.Gap(Space.Md)], [
            heading("left", f"\${left} to spend", 2),
            text("bills", f"Essentials · \${needs}"),
            slider("needs", "Essentials (%)", p.needs, Message.Needs, []),
            text("bank", f"Savings · \${saved}"),
            slider("savings", "Savings (%)", p.savings, Message.Savings, [])
        ])
    ])
}`),
  },
  {
    slug: 'writer',
    icon: 'M4 20l1-5L17 3l4 4L9 19zM14 6l4 4M13 20h8',
    name: 'Short post editor',
    category: 'Everyday',
    description: 'Draft a post with a 280-character limit. The meter tracks your space as you type, even if you go over.',
    source: app('textArea, progressBar, button', `export enum Message { Write, Clear }
export fn init() string = "Postcard from Lisbon. Today we took the tram up the hill and watched the boats sail past."

export fn update(draft: string, event: Event<Message>) string {
    match (event) {
        Event.Input(Message.Write, content) => content,
        Event.Activate(Message.Clear) => "",
        _ => draft
    }
}

export fn view(draft: string) View<Message> {
    let size = length(draft);
    let left = 280 - size;
    let extra = size - 280;
    let status = if (left < 0) { f"{extra} over limit" } else { f"{left} characters left" };
    window("app", [Prop.Center(true)], [
        card("editor", [Prop.Width(420), Prop.Gap(Space.Md)], [
            heading("count", status, 2),
            progressBar("meter", "Characters used", clamp(size * 100 / 280, 0, 100)),
            textArea("draft", "Your post", draft, Message.Write, [Prop.Height(120)]),
            button("clear", "Clear draft", Message.Clear, [Prop.Disabled(size == 0)])
        ])
    ])
}`),
  },
  {
    slug: 'cards',
    icon: 'M3 7h15v13H3zM7 3h15v13M7 12h7M7 16h4',
    name: 'Portuguese flashcards',
    category: 'Learn & play',
    description: 'Practice travel phrases. Reveal the translation, then move through the deck at your own pace.',
    source: app('button, text', `export record Deck { index: int, flipped: bool }
export enum Message { Flip, Next }
export fn init() Deck = Deck { index: 0, flipped: false }

export fn update(d: Deck, event: Event<Message>) Deck {
    match (event) {
        Event.Activate(Message.Flip) => Deck { ...d, flipped: !d.flipped },
        Event.Activate(Message.Next) => Deck { index: (d.index + 1) % 4, flipped: false },
        _ => d
    }
}

export fn view(d: Deck) View<Message> {
    let number = d.index + 1;
    let front = ["Bom dia", "Por favor", "Quanto custa?", "Até amanhã"];
    let back = ["Good morning", "Please", "How much is it?", "See you tomorrow"];
    let entry = if (d.flipped) { back[d.index] } else { front[d.index] };
    let phrase = match (entry) { Option.Some(word) => word, Option.None => "End of deck" };
    let action = if (d.flipped) { "Show Portuguese" } else { "Reveal translation" };
    window("app", [Prop.Center(true)], [
        card("deck", [Prop.Width(340), Prop.Gap(Space.Md)], [
            text("position", f"Card {number} of 4"),
            heading("phrase", phrase, 2),
            button("flip", action, Message.Flip, []),
            button("next", "Next card", Message.Next, [Prop.Variant(ButtonVariant.Outline)])
        ])
    ])
}`),
  },
  {
    slug: 'score',
    icon: 'M5 13a7 7 0 1 1 6 6l-4-4zM6 14l-4 5 3 3 5-5M15 19a3 3 0 1 0 6 0 3 3 0 1 0-6 0',
    name: 'Table tennis',
    category: 'Learn & play',
    description: 'Keep score for two players. First to 11 wins by two points, so a tie at 10 sends the game into overtime.',
    source: app('button, text', `export record Score { a: int, b: int }
export enum Message { Blue, Red, Restart }
export fn init() Score = Score { a: 0, b: 0 }

fn won(a: int, b: int) bool = a >= 11 && a - b >= 2

export fn update(s: Score, event: Event<Message>) Score {
    let done = won(s.a, s.b) || won(s.b, s.a);
    match (event) {
        Event.Activate(Message.Restart) => init(),
        Event.Activate(Message.Blue) => if (done) { s } else { Score { ...s, a: s.a + 1 } },
        Event.Activate(Message.Red) => if (done) { s } else { Score { ...s, b: s.b + 1 } },
        _ => s
    }
}

export fn view(s: Score) View<Message> {
    let done = won(s.a, s.b) || won(s.b, s.a);
    let status = if (won(s.a, s.b)) { "Blue wins!" } else if (won(s.b, s.a)) { "Red wins!" } else { "Playing" };
    window("app", [Prop.Center(true)], [
        card("game", [Prop.Width(320), Prop.Gap(Space.Md)], [
            text("status", status),
            heading("score", toString(s.a) + "  –  " + toString(s.b), 1),
            button("blue", "Blue +1", Message.Blue, [Prop.Disabled(done)]),
            button("red", "Red +1", Message.Red, [Prop.Disabled(done), Prop.Variant(ButtonVariant.Outline)]),
            button("reset", "New game", Message.Restart, [Prop.Variant(ButtonVariant.Ghost)])
        ])
    ])
}`),
  },
];
