import Link from "next/link";
import { ArrowRight } from "lucide-react";
import Dashboard from "./dashboard";
import "./home.css";

export default function Home() {
  return <main className="library-home" id="content">
    <section className="library-intro">
      <Link className="announcement" href="/examples">Sculpture, Gradient Text and more <ArrowRight/></Link>
      <h1>The Foundation for your Design System</h1>
      <p>Composable, accessible components with thoughtful defaults. Build your own Ubi library with source you can customize, extend, and make your own.</p>
      <div>
        <Link href="/docs/installation">Get Started</Link>
        <Link href="/docs/components">View Components</Link>
      </div>
    </section>
    <Dashboard/>
  </main>;
}
