// Manual Actions check. Instrument the disposable checkout only, never a release build.
import { execFileSync, spawn } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, realpathSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import assert from 'node:assert/strict';

const mode = process.argv[2];
function insert(path, anchor, probe) {
  const text = readFileSync(path, 'utf8').replaceAll('\r\n', '\n');
  assert.equal(text.split(anchor).length, 2, path);
  writeFileSync(path, text.replace(anchor, anchor + probe));
}

if (mode === 'instrument') {
  assert.equal(process.env.GITHUB_ACTIONS, 'true', 'Only instrument an Actions checkout');
  // Observe presented frames in the real event loop. Route synthetic keys through
  // the same input state as the window, without global keyboard permissions.
  insert('ubi-ui/crates/ubi-ui-platform/src/lib.rs', '\n                self.system_dark,\n            );', `
            static STARTED: std::sync::OnceLock<WindowId> = std::sync::OnceLock::new();
            if matches!(result, Ok(true)) {
                let window = &self.state.as_ref().unwrap().window;
                if STARTED.get().is_none() && !window.has_focus() {
                    window.focus_window();
                    window.request_redraw();
                    return;
                }
                assert_eq!(*STARTED.get_or_init(|| id), id, "window replaced");
                assert!(window.has_focus() && self.window_focused, "window lost focus");
                let label = self.app.view().nodes["counter"].content.clone();
                if label == "Count: 0" && self.input.focused.is_none() {
                    let tab = self.input.key(self.app.view(), UiKey::Tab, true, false);
                    self.dispatch(tab);
                }
                assert_eq!(self.input.focused.as_deref(), Some("counter"), "control lost focus");
                eprintln!("FOCUSED {label}");
                if matches!(label.as_str(), "Count: 0" | "Edited: 1" | "Final: 6") {
                    for down in [true, false] {
                        let event = self.input.key(self.app.view(), UiKey::Enter, down, false);
                        self.dispatch(event);
                    }
                    self.state.as_ref().unwrap().window.request_redraw();
                }
            }
`);
  // A task tied to the mounted SwiftUI button records the observed title and
  // exercises its normal preview transport, including revision checks.
  insert('src/mobile/ios/UbiUI.swift',
    'Text(verbatim: n.title).frame(maxWidth: .infinity, minHeight: 32)', `
                        .task(id: n.title) {
                            guard key == "counter" else { return }
                            let file = URL.documentsDirectory.appendingPathComponent("seen-" + n.title)
                            try! Data().write(to: file)
                            if ["Count: 0", "Edited: 1", "Final: 6"].contains(n.title) {
                                screen.send(key, "Activate")
                            }
                        }`);
  process.exit(0);
}

assert(['desktop','ios'].includes(mode));
const ios = mode === 'ios';
const ubi = resolve('target/debug/ubi');
// On macOS /var is a symlink. Use the physical path for both generated projects.
process.env.TMPDIR = realpathSync(tmpdir());
const project = join(mkdtempSync(join(process.env.TMPDIR, 'ubi-live-')), 'app');
execFileSync(ubi, ['new', project, '--template', 'universal']);
const entry = join(project, 'src/counter.ubi');
const original = readFileSync(entry, 'utf8');
const edited = original.replace('Count:', 'Edited:').replace('model + 1', 'model + 5');
const sim = (...args) => execFileSync('xcrun', ['simctl', ...args], {encoding:'utf8', timeout:180000}).trim();
if (ios) {
  const devices = JSON.parse(sim('list','devices','available','--json')).devices;
  const phone = Object.values(devices).flat().find(d => d.name.startsWith('iPhone'));
  assert(phone, 'No iPhone simulator installed');
  process.env.UBI_IOS_UDID = phone.udid;
  console.log('Booting', phone.name);
  sim('bootstatus', phone.udid, '-b');
}
const child = spawn(ubi, ['dev', ...(ios ? ['--ios','--native'] : ['--desktop'])],
  {cwd:project, stdio:['ignore','inherit','pipe']});
let log = '', documents;
child.stderr.setEncoding('utf8').on('data', chunk => { log = (log + chunk).slice(-16000); });
async function waitFor(label, ready, seconds = 60) {
  const end = Date.now() + seconds * 1000;
  while (!ready()) {
    if (child.exitCode !== null || child.signalCode || Date.now() > end) {
      throw Error('Failed waiting for ' + label + '\n' + log.slice(-3000));
    }
    await sleep(150);
  }
  console.log('PASS', mode, label);
}
const seen = label => waitFor(label, () => ios
  ? existsSync(join(documents, 'seen-' + label)) : log.includes('FOCUSED ' + label));
try {
  if (ios) {
    await waitFor('preview launch', () => log.includes('Native ios preview ready'), 240);
    documents = join(sim('get_app_container', process.env.UBI_IOS_UDID, 'dev.ubi.preview', 'data'), 'Documents');
  }
  await seen('Count: 0');
  await seen('Count: 1');
  writeFileSync(entry, edited);
  await seen('Edited: 1');
  await seen('Edited: 6');
  writeFileSync(entry, edited.replace('"counter"', '""'));
  await waitFor('invalid view rejected', () => log.includes(ios ? 'Keeping previous screen:' : 'Reload rejected'));
  writeFileSync(entry, edited.replace('Edited:', 'Final:'));
  await seen('Final: 6');
  await seen('Final: 11');
} finally {
  child.kill();
  if (ios) sim('shutdown', process.env.UBI_IOS_UDID);
}
