import { showExtras } from "./components/shared";
import Hero from "./components/Hero";
import { Compare, Directions, Features, Final, Install, WhatsNew, WorksWith } from "./components/Sections";

export default function App() {
  return (
    <main data-figma-id="1:1748">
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
