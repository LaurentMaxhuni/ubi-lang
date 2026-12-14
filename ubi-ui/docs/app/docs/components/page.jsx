import Gallery from "../../gallery";
import { components } from "../../lib/content";
export const metadata = { title: "Components", description: "Browse Ubi components, source modules, and interactive examples." };
export default function Components() {
  const items = components.map(({name,category,slug,description})=>({name,category,slug,description}));
  return <main id="content"><Gallery items={items}/></main>;
}
