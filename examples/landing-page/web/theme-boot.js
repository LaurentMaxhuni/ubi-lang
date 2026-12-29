// Loaded in the head without `defer`, so the theme is set before the first paint.
// site.js reuses these functions for the toggle and the 7 AM and 7 PM changes.
globalThis.ubiTheme = {
  nightNow() {
    const hour = new Date().getHours();
    return hour >= 19 || hour < 7;
  },
  // A manual theme lasts across pages until the next 7 AM or 7 PM.
  timeSlot() {
    const now = new Date();
    now.setHours(now.getHours() - 7);
    return now.toDateString() + (now.getHours() < 12 ? ' day' : ' night');
  },
  initial() {
    try {
      if (sessionStorage.getItem('ubi-theme-slot') === this.timeSlot())
        return sessionStorage.getItem('ubi-theme') === 'night';
    } catch {
      /* Storage may be disabled. */
    }
    return this.nightNow();
  },
};
document.documentElement.classList.toggle('night', ubiTheme.initial());
