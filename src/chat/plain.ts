// Markdown taken back to plain words, where there is no room to draw it (md.tsx draws it).

/** The same text without its marks and on one line, for a short preview: "**Istanbul** is
 * sunny\n- 9 °C" becomes "Istanbul is sunny • 9 °C". */
export const plain = (md: string) => md
  .replace(/```[\w+#.-]*\n?([\s\S]*?)(?:```|$)/g, '$1')
  .replace(/`([^`\n]+)`/g, '$1')
  .replace(/\*\*([^*\n]+)\*\*|__([^_\n]+)__/g, '$1$2')
  .replace(/\*([^*\s][^*\n]*)\*/g, '$1')
  // a link's address may hold balanced brackets (Wikipedia's Mercury_(planet))
  .replace(/\[([^\]\n]+)\]\((https?:\/\/(?:[^\s()]|\([^\s()]*\))+)\)/g, '$1')
  .replace(/^\s{0,3}#{1,4}\s+/gm, '')
  .replace(/^\s*>\s?/gm, '')
  .replace(/\n+\s*(?:[-*•]|\d+[.)])\s+/g, ' • ')
  .replace(/^\s*(?:[-*•]|\d+[.)])\s+/, '')
  .replace(/\s*\n+\s*/g, ' ')
  .trim();
