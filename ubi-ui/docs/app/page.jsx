import Link from "next/link";
import { components, readSource } from "./lib/content";
import { NativePreview } from "./controls";
import Sculpture from "./sculpture";
import Playground, { NearViewport } from "./playground";
import "./showcase.css";

export default function Home() {
  const examples = components.filter(item => item.category === "Compositions")
    .map(({ name, slug }) => ({ name, slug }));
  return <main id="content" className="showcase">
    <section className="opening">
      <div className="pitch">
        <Link className="edition" href="#playground"><span className="pulse"/>{examples.length} new motion components <span aria-hidden="true">↗</span></Link>
        <h1>Interfaces<br/><em>in motion.</em></h1>
        <p>{components.length} Ubi components for web, desktop and mobile WebViews. Try them live, then take the source.</p>
        <div className="hero-links">
          <a href="#playground">Play with components <span aria-hidden="true">↓</span></a>
          <Link href="/docs/installation">Get started</Link>
        </div>
      </div>
      <Sculpture/>
    </section>
    <Playground examples={examples}/>
    <section className="instrument">
      <h2>One model, three views.</h2>
      <p>Change the workspace in the live app, compare the native render, or read the Ubi source.</p>
      <NearViewport><NativePreview name="Ubi UI gallery" home code={readSource("examples/gallery.ubi")}/></NearViewport>
    </section>
  </main>;
}
