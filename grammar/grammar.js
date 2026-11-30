// Unicode White_Space, with LF reserved as the line separator.
const whitespace = "\\t\\x0B-\\r \\u0085\\u00A0\\u1680\\u2000-\\u200A\\u2028\\u2029\\u202F\\u205F\\u3000";
const text = "[" + whitespace + "]*[^\\n" + whitespace + "][^\\n]*";
const levels = [1, 2, 3, 4, 5, 6];
const sectionAt = ($, level) => alias($["_section_" + level], $.section);

module.exports = grammar({
  name: "maki",
  extras: $ => [],

  rules: {
    document: $ => seq(
      repeat($._content),
      repeat(choice(...levels.map(level => sectionAt($, level)))),
    ),
    _content: $ => choice($.paragraph, $._blank_line),

    // A section ends at the next heading of the same or shallower level.
    ...Object.fromEntries(levels.map(level => [
      "_section_" + level,
      $ => {
        const children = levels.slice(level).map(child => sectionAt($, child));
        return prec.right(seq(
          field("heading", alias($["_heading_" + level], $.heading)),
          repeat($._content),
          ...(children.length ? [repeat(choice(...children))] : []),
        ));
      },
    ])),

    ...Object.fromEntries(levels.map(level => [
      "_heading_" + level,
      $ => token(prec(1, new RustRegex("=".repeat(level) + " " + text))),
    ])),

    paragraph: $ => prec.right(seq(
      $._paragraph_line,
      repeat(seq($._newline, $._paragraph_line)),
      optional($._newline),
    )),

    escaped_heading: $ => token(prec(1, new RustRegex("\\\\={1,6} " + text))),
    _paragraph_line: $ => choice($.escaped_heading, $.text_line),
    text_line: $ => new RustRegex(text),

    _blank_line: $ => choice($._newline, new RustRegex("[" + whitespace + "]+")),
    _newline: $ => "\n",
  },
});
