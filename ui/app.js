const $ = id => document.getElementById(id)
const invoke = window.__TAURI__?.core.invoke
const draft = $('draft'), shortcut = $('shortcut'), type = $('type')
let combo = '', recording = false, busy = false, summoned = false, binding = false
let delay = 40, portal = false
const resume = $('resume')
let sent = 0
const label = () => combo.replace('Control','Ctrl').replace(/Key|Digit/,'').replaceAll('+',' + ')
const reduced = matchMedia('(prefers-reduced-motion: reduce)')
const motion = () => $('motion').checked && !reduced.matches

function fit() {
  const scroll = draft.scrollTop
  draft.style.height = 'auto'
  const limit = Math.max(126, Math.min(390, screen.availHeight - 325))
  draft.style.height = Math.min(limit, Math.max(126, draft.scrollHeight)) + 'px'
  draft.scrollTop = scroll
  const height = document.querySelector('main').offsetHeight
  if (invoke) invoke('resize_editor', {height}).catch(() => document.body.style.overflow = 'auto')
}

function refresh(message = '', error = false) {
  shortcut.textContent = recording ? 'Press keys…' : label() || 'Set shortcut'
  shortcut.classList.toggle('recording', recording)
  shortcut.disabled = binding || busy
  $('removeShortcut').disabled = !combo || busy || binding
  $('action').textContent = busy ? 'Stop' : 'Type'
  type.disabled = recording || binding || !draft.value
  resume.hidden = !sent || busy
  resume.disabled = resume.hidden || type.disabled
  type.title = sent && !busy ? 'Type the entire draft from the beginning' : ''
  $('more').disabled = busy
  choices.forEach(button => button.disabled = busy)
  $('erase').disabled = !draft.value || busy
  const n = Array.from(draft.value).length
  $('count').textContent = sent && !busy
    ? sent + ' of ' + n + ' sent · ' + (n - sent) + ' remaining'
    : n + (n === 1 ? ' character' : ' characters')
  const help = summoned ? 'Returns to the original window.' : 'After Type, click the destination within 2 seconds.'
  const warning = /[\n\t]/.test(draft.value) ? ' Enter or Tab can submit or move focus.' : ''
  $('status').textContent = message || (recording ? 'Use Ctrl, Alt or Super with a letter, number, Space or F1–F12. Esc cancels.'
    : sent && !busy ? 'Resume continues at the next character. Type starts over.' + warning
    : portal ? 'Wayland · Click Type, then click your destination. Input is selected automatically. Return here to stop.' + warning
    : combo ? help + ' ' + label() + ' stops typing.' + warning : 'Click Type, then click your destination within 30 seconds. Return here to stop.' + warning)
  $('status').classList.toggle('error', error)
  fit()
}

async function bind(next) {
  recording = false
  binding = true
  refresh(next ? 'Registering shortcut…' : 'Removing shortcut…')
  let error
  try {
    if (!invoke) throw 'Open PasteType as a desktop app to register a shortcut.'
    await invoke('bind_key', {combo:next})
    combo = next
    if (!next) summoned = false
    localStorage.setItem('chosenShortcut', next)
  } catch (e) { error = String(e) }
  binding = false
  refresh(error, !!error)
  draft.focus()
}

shortcut.onclick = () => { recording = !recording; refresh() }
document.addEventListener('keydown', event => {
  if (busy && event.key === 'Escape') invoke('stop_typing')
  if (busy || binding) return
  if (event.key === 'Escape') {
    event.preventDefault()
    if (recording) { recording = false; refresh() }
    else if (!$('options').hidden) menu(false)
    else if (invoke) invoke('dismiss')
  } else if (recording) {
    event.preventDefault()
    const next = shortcutFor(event)
    if (next && !event.repeat) bind(next)
  }
})
for (const [event, message] of Object.entries({
  'choose-target': 'Click your destination within 30 seconds. PasteType will detect the input method.',
  'request-keyboard': 'Waiting for Wayland keyboard permission…',
  'keyboard-approved': 'Keyboard connected. Focus PasteType, then click the destination again.',
  'typing-manual': 'Typing… Return here or click Stop to pause.',
  'typing-x11': 'Typing with X11. Return here to stop.',
  'typing-wayland': 'Typing with the approved Wayland keyboard. Return here to stop.'
})) {
  window.addEventListener(event, () => { if (busy) refresh(message) })
}
window.addEventListener('summon', () => {
  recording = false
  summoned = true
  menu(false)
  refresh()
  draft.focus()
})
draft.oninput = () => { sent = 0; refresh() }
$('erase').onclick = () => { draft.value = ''; sent = 0; refresh(); draft.focus() }
const choices = document.querySelectorAll('[data-delay]')
choices.forEach((button, index) => {
  button.onclick = () => {
    delay = Number(button.dataset.delay)
    choices.forEach(b => b.setAttribute('aria-pressed', String(b === button)))
    $('speeds').querySelector('i').style.transform = 'translateX(' + index * 100 + '%)'
  }
})

function menu(open, x) {
  const panel = $('options')
  panel.hidden = !open
  $('more').setAttribute('aria-expanded', String(open))
  if (open) {
    const rect = panel.getBoundingClientRect()
    panel.style.setProperty('--x', (x ? x - rect.left : rect.width - 16) + 'px')
  }
}
$('more').onclick = e => menu($('options').hidden, e.clientX)
document.addEventListener('pointerdown', e => {
  if (!e.target.closest('#options,#more')) menu(false)
  if (recording && e.target !== shortcut) { recording = false; refresh() }
})
$('removeShortcut').onclick = () => { menu(false); return bind('') }
for (const id of ['clear','motion']) {
  $(id).checked = localStorage.getItem(id) !== 'false'
  $(id).onchange = () => {
    localStorage.setItem(id, String($(id).checked))
    document.body.classList.toggle('still', !motion())
  }
}
document.body.classList.toggle('still', !motion())
let lastX, time, timer
type.onpointermove = e => {
  if (!motion() || type.disabled) return
  const r = type.getBoundingClientRect()
  const dx = (e.clientX - r.left - r.width / 2) * .08
  const dy = (e.clientY - r.top - r.height / 2) * .14
  const speed = (e.clientX - (lastX ?? e.clientX)) / Math.max(1, e.timeStamp - time || 1)
  lastX = e.clientX
  time = e.timeStamp
  const shift = 'translate(' + dx + 'px,' + dy + 'px)'
  type.style.transform = shift + ' rotate(' + Math.max(-4, Math.min(4,speed * 3)) + 'deg)'
  clearTimeout(timer)
  timer = setTimeout(() => type.style.transform = shift, 95)
}
type.onpointerleave = () => { clearTimeout(timer); type.style.transform = ''; lastX = undefined }
type.onclick = () => {
  if (type.disabled) return
  if (busy) return invoke('stop_typing')
  return runJob(0)
}
resume.onclick = () => {
  if (!resume.disabled) return runJob(sent)
}
async function runJob(start) {
  // Match Rust chars(), including non-BMP characters and normalized newlines.
  const chars = Array.from(draft.value.replace(/\r\n?/g, '\n'))
  const text = chars.slice(start).join('')
  menu(false)
  busy = true
  draft.readOnly = true
  refresh(portal || !combo ? 'Click your destination within 30 seconds.' : 'Typing… Press ' + label() + ' to stop.')
  let error
  try {
    await invoke('type_text', {text, delay})
    sent = 0
    if ($('clear').checked) draft.value = ''
  } catch (e) {
    // A cancelled handoff has sent nothing. Preserve any earlier checkpoint.
    if (Number.isInteger(e?.sent) && e.sent > 0 && start + e.sent < chars.length) {
      sent = start + e.sent
    }
    error = e?.message || String(e)
    if (sent) error += ' Resume continues at the next character. Type starts over.'
  }
  busy = false
  draft.readOnly = false
  refresh(error, !!error)
  draft.focus()
}
document.body.classList.add('loading')
$('pin').onchange = async () => {
  const pinned = $('pin').checked
  try {
    await invoke('set_pinned', {pinned})
    localStorage.setItem('pin', String(pinned))
  } catch (e) {
    $('pin').checked = !pinned
    refresh(String(e), true)
  }
}
$('quit').onclick = () => invoke('quit')
async function start() {
  $('pin').checked = localStorage.getItem('pin') !== 'false'
  if (invoke) {
    if (!$('pin').checked) await $('pin').onchange()
    portal = await invoke('uses_wayland')
    if (portal) shortcut.title = 'Shortcut for X11 windows. Use the task switcher for native Wayland apps.'
  }
  // Old builds wrote the factory shortcut even when the user never chose it.
  const legacy = localStorage.getItem('shortcut')
  const saved = localStorage.getItem('chosenShortcut') ?? (legacy === 'Control+Shift+Space' ? '' : legacy)
  if (saved) await bind(saved)
  else { refresh(); draft.focus() }
}
start().catch(e => refresh(String(e), true)).finally(() => document.body.classList.remove('loading'))
