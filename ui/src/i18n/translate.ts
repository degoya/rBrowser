// The one type of a translation function (RB-100-48): what plain modules take for vue-i18n's `t`
// - a catalogue key and, where the sentence has them, its named arguments - so a module stays
// testable with a stub and a component hands its `t` in.

/** Translates catalogue key `key` with the named arguments `args`. */
export type Translate = (key: string, args?: Record<string, unknown>) => string;
