import Link from "next/link";
import { ArrowRight, ArrowUpRight } from "lucide-react";
import Gallery from "./gallery";
import KineticMark from "./kinetic-mark";
import { components } from "./lib/content";
import "./home.css";

export default function Home() {
  return <main className="library-home" id="content">
    <section className="mast">
      <div className="mast-copy">
        <div className="folio"><i/> Ubi UI  /  {components.length} components</div>
        <h1>Interfaces<br/><em>in motion.</em></h1>
        <p>Build for web and desktop with the same Ubi source. Try the controls, explore their motion, and take the code.</p>
        <div className="mast-links">
          <Link href="/docs/components">Browse components <ArrowRight/></Link>
          <Link href="/docs/installation">Get started <ArrowUpRight/></Link>
        </div>
      </div>
      <KineticMark/>
    </section>
    <Gallery compact items={components.map(({name,category,slug})=>({name,category,slug}))}/>
  </main>;
}
