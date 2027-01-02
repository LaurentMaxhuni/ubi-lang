export function highlight(code) {
  const tokens = code.textContent.split(
    /(f"(?:[^"\\\n{]|\\.|\{\{|\{(?:[^{}"\n]|"(?:[^"\\\n]|\\.)*")*\})*"|"(?:[^"\\\n]|\\.)*"|\b(?:export|fn|async|await|if|else|let|var|for|in|record|enum|match|import|from|try|catch|fail|and|or|int|bool|string|[A-Z]\w*|\d+)\b)/g,
  );
  code.replaceChildren(
    ...tokens.map((token, i) => {
      if (i % 2 === 0) return token;
      const tag = document.createElement(
        /^(int|bool|string|[A-Z]\w*)$/.test(token) ? 'i' : /["0-9]/.test(token) ? 'em' : 'b',
      );
      tag.textContent = token;
      return tag;
    }),
  );
}
