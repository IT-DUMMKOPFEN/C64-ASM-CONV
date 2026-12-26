// Small syntax colouring for the three assemblers
"use strict";
const HL = (() => {
  const MN = new Set(("adc and asl bcc bcs beq bit bmi bne bpl brk bvc bvs clc cld cli clv cmp cpx cpy dec dex dey eor inc inx iny jmp jsr lda ldx ldy " +
    "lsr nop ora pha php pla plp rol ror rti rts sbc sec sed sei sta stx sty tax tay tsx txa txs tya slo rla sre rra sax lax dcp isc anc alr asr arr sbx axs " +
    "ane xaa lxa las tas sha ahx shx shy jam dop top anc2 sbc2 bra phx phy plx ply stz trb tsb").split(" "));
  const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  const TOKEN = {
    acme: /(;.*)|("(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])')|(![a-zA-Z0-9]+|\+[a-zA-Z_][\w]*)|(\$[0-9a-fA-F]+|%[01.#]+\b|\b\d[\d.]*\b)|([.@]?[A-Za-z_\u00c0-\u024f][\w\u00c0-\u024f]*)/g,
    tass: /(;.*)|("(?:""|[^"])*"|'(?:''|[^'])*')|(\.[a-zA-Z]+\b|#[a-zA-Z_][\w.]*)|(\$[0-9a-fA-F]+|%[01]+\b|\b\d[\d.]*\b)|([A-Za-z_\u00c0-\u024f][\w\u00c0-\u024f]*)/g,
    kick: /(\/\/.*|\/\*.*?(?:\*\/|$))|(@?"(?:[^"\\]|\\.)*"|'[^']')|([.#](?:[a-z]+)\b)|(\$[0-9a-fA-F]+|%[01]+\b|\b\d[\d.]*\b)|([A-Za-z_][\w]*:?)/g,
  };
  function line(s, d) {
    let out = "", last = 0, m, firstWord = true;
    const re = TOKEN[d];
    re.lastIndex = 0;
    while ((m = re.exec(s))) {
      out += esc(s.slice(last, m.index));
      last = re.lastIndex;
      const w = esc(m[0]);
      if (m[1] !== undefined) out += `<span class="c">${w}</span>`;
      else if (m[2] !== undefined) out += `<span class="s">${w}</span>`;
      else if (m[3] !== undefined && ((m[0][0] === "#" && !firstWord) || (m[0][0] !== "!" && /\w/.test(s[m.index - 1] || "")))) {
        // "#value" and "name.field" are no directives
        re.lastIndex = last = m.index + 1;
        out += esc(m[0][0]);
      } else if (m[3] !== undefined) { out += `<span class="d">${w}</span>`; firstWord = false; }
      else if (m[4] !== undefined) out += `<span class="n">${w}</span>`;
      else {
        const k = m[0].toLowerCase();
        if (MN.has(k)) { out += `<span class="m">${w}</span>`; firstWord = false; }
        else if (firstWord && (m.index === 0 || m[0].endsWith(":") || s[last] === ":")) out += `<span class="l">${w}</span>`;
        else { out += w; firstWord = false; }
      }
      if (re.lastIndex === m.index) re.lastIndex++;
    }
    return out + esc(s.slice(last));
  }
  /** Colours lines; block comments of Kick are followed over line ends. */
  function text(s, d) {
    let open = false;
    return s.split("\n").map((l) => {
      if (d === "kick") {
        if (open) {
          const p = l.indexOf("*/");
          if (p < 0) return `<span class="c">${esc(l)}</span>`;
          open = false;
          return `<span class="c">${esc(l.slice(0, p + 2))}</span>` + line(l.slice(p + 2), d);
        }
        const a = l.lastIndexOf("/*");
        if (a >= 0 && l.indexOf("*/", a) < 0 && !/\/\//.test(l.slice(0, a))) open = true;
      }
      return line(l, d);
    }).join("\n");
  }
  return { text, esc };
})();
