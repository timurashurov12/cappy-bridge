import Hero, { Nav } from "./components/Hero";
import { Compare, Directions, Features, Final, Footer, Install, WorksWith } from "./components/Sections";

export default function App() {
  return (
    <main data-figma-id="1:1748">
      <div className="sticky top-0 z-40 border-b border-border/70 bg-page/85 backdrop-blur-md">
        <Nav />
      </div>
      <Hero />
      <WorksWith />
      <Install />
      <Directions />
      <Features />
      <Compare />
      <Final />
      <Footer />
    </main>
  );
}
