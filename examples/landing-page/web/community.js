import './site.js';
import { showContributors } from './contributors.js';

const $ = (selector) => document.querySelector(selector);
if ($('.people')) showContributors($('.people'));
const filters = $('.filters');
if (filters) {
  const goals = [...document.querySelectorAll('details[data-stage]')];
  const openMilestone = () => {
    const goal = goals.find(item => '#' + item.id === location.hash);
    if (!goal) return;
    if (goal.hidden) filters.firstElementChild.click();
    goal.open = true;
    goal.scrollIntoView({block: 'start'});
  };
  addEventListener('hashchange', openMilestone);
  openMilestone();
  filters.hidden = false;
  $('#count').textContent = goals.length + ' milestones';
  for (const button of filters.children) {
    button.onclick = () => {
      const stage = button.textContent;
      for (const option of filters.children)
        option.setAttribute('aria-pressed', String(option === button));
      for (const goal of goals)
        goal.hidden = stage !== 'All' && goal.dataset.stage !== stage;
      if (goals.some(goal => goal.hidden && '#' + goal.id === location.hash)) history.replaceState(null, '', location.pathname + location.search);
      const visible = goals.filter((goal) => !goal.hidden);
      $('#count').textContent = `${visible.length} of ${goals.length} milestones`;
    };
  }
}

if ($('#sample')) {
  const { createRuntime } = await import('./runtime.js');
  const { examples } = await import('/__ubi/modules/src/main.mjs');
  const { loadSample } = await import('./samples.js');
  const sample = $('#sample');
  const message = $('#message');
  const projects = [...document.querySelectorAll('[data-example]')];
  const featured = examples().filter(app => projects.some(p => p.dataset.example === app.slug));
  const apps = await Promise.all(featured.map(loadSample));
  const open = $('#open-project');
  function fail(reason) {
    runtime.cancel();
    sample.hidden = true;
    message.hidden = false;
    message.textContent = reason || 'Preview unavailable. Try the playground link below.';
  }
  const runtime = createRuntime(sample, (data) => {
    if (!data.view) return fail(data.error ?? data.errors?.[0]?.message);
    sample.hidden = false;
    message.hidden = true;
    try { runtime.present(data); } catch (error) { fail(error.message); }
  }, fail, true);

  function select(project) {
    const app = apps.find((item) => item.slug === project.dataset.example);
    for (const item of projects) item.removeAttribute('aria-current');
    project.setAttribute('aria-current', 'true');
    open.href = project.href;
    open.textContent = 'Open ' + app.name + ' in playground →';
    runtime.cancel();
    sample.hidden = true;
    message.hidden = false;
    message.textContent = 'Loading ' + app.name + '…';
    if (!app.source) return fail('Could not load ' + app.sample);
    runtime.send({ files: { 'main.ubi': app.source }, preview: true });
  }
  for (const project of projects) {
    project.onclick = (event) => {
      if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
      event.preventDefault();
      select(project);
      if (matchMedia('(max-width: 800px)').matches) $('.showcase-stage').scrollIntoView({block: 'nearest'});
    };
  }
  select(projects[0]);
}
