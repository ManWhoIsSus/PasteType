function shortcutFor(event) {
  const {ctrlKey, altKey, metaKey, shiftKey, code} = event
  if (!(ctrlKey || altKey || metaKey)) return null
  if (!/^(Key[A-Z]|Digit[0-9]|Space|F([1-9]|1[0-2]))$/.test(code)) return null
  return [ctrlKey && 'Control', altKey && 'Alt', shiftKey && 'Shift', metaKey && 'Super', code]
    .filter(Boolean).join('+')
}
if (typeof module !== 'undefined') module.exports = shortcutFor
