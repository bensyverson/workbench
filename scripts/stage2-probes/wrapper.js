// A surface a package author wraps around a generated builder, in a file of its own (case 5a). Not kept code.
/** @param {any} builder @param {string} from @param {string} to */
export const connect = (builder, from, to) =>
  builder.named(from, 7);   // deliberately wrong: the second argument is a string
