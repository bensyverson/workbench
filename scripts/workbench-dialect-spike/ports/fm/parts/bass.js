import { voice } from "voice";

export default ($) => voice("bass").param("cutoff", { value: 110, min: 20, max: 2000 });
