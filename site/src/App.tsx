import { showExtras } from "./components/shared";
import Hero, { Nav } from "./components/Hero";
import { Compare, Directions, Features, Final, Install, WhatsNew, WorksWith } from "./components/Sections";

export default function App() {
  return (
    <main data-figma-id="1:1748">
      <div className="sticky top-0 z-40 bg-dark/85 backdrop-blur-md">
        <Nav />
      </div>
      <Hero />
      <WorksWith />
      <Directions />
      <Compare />
      <Features />
      <Install />
      {showExtras && <WhatsNew />}
      <Final />
    </main>
  );
}
