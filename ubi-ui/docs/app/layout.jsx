import { GeistSans } from "geist/font/sans";
import "./style.css";
import "./highlight.css";
import "./preview.css";
import "./identity.css";
import "./shell.css";
import { SiteShell } from "./controls";
import { guides, guideHref, components, searchEntries } from "./lib/content";
export const metadata = { icons: { icon: "/ubi.svg" }, title: { default: "Ubi UI — The Foundation for your Design System", template: "%s — Ubi UI" }, description: "Source-owned Ubi components for web, mobile and desktop. Shared typed state and interactive examples." };
export default function Layout({ children }) {
  return <html lang="en" suppressHydrationWarning><head><script dangerouslySetInnerHTML={{ __html: `try{document.documentElement.dataset.theme=localStorage.getItem('ubi-theme')||(matchMedia('(prefers-color-scheme: dark)').matches?'dark':'light')}catch{document.documentElement.dataset.theme='light'}` }}/></head><body className={GeistSans.className}><SiteShell guides={guides.map(guide => ({ ...guide, href: guideHref(guide) }))} components={components.map(({ slug, name, category }) => ({ slug, name, category }))} searchEntries={searchEntries}>{children}</SiteShell></body></html>;
}
