import { voice } from "voice";

export default ($) => voice("lead").param("cutoff", { value: 880, min: 20, max: 2000 });
