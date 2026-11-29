import { defineDialect } from "kit/define";

// Orbits has no lambdas and no run: its Programs say what plays, and the instruments make the sound.
export const orbitsDialect = defineDialect({ name: "orbits" });
