const $ = id => document.getElementById(id)
const invoke = window.__TAURI__?.core.invoke
const draft = $('draft'), shortcut = $('shortcut'), type = $('type')
const defaultKey = 'Control+Shift+Space'
let combo = '', recording = false, busy = false, summoned = false, binding = false
let delay = 40, portal = false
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
  $('action').textContent = portal && busy ? 'Stop' : 'Type'
  type.disabled = (!portal && (!combo || busy)) || recording || binding || !draft.value
  $('more').disabled = busy
  choices.forEach(button => button.disabled = busy)
  $('erase').disabled = !draft.value || busy
  const n = Array.from(draft.value).length
  $('count').textContent = n + (n === 1 ? ' character' : ' characters')
  const help = summoned ? 'Returns to the original window.' : 'After Type, click the destination within 2 seconds.'
  const warning = /[\n\t]/.test(draft.value) ? ' Enter or Tab can submit or move focus.' : ''
  $('status').textContent = message || (recording ? 'Use Ctrl, Alt or Super with a letter, number, Space or F1–F12. Esc cancels.'
    : portal ? 'Wayland · Click the destination after Type. Return here to stop. Use Quit to end keyboard access.' + warning
    : combo ? ($('x11').checked ? 'X11 only · ' : '') + help + ' ' + label() + ' stops typing.' + warning : 'Choose a global shortcut to start.')
  $('status').classList.toggle('error', error)
  fit()
}

async function bind(next) {
  recording = false
  binding = true
  refresh('Registering shortcut…')
  let error
  try {
    if (!invoke) throw 'Open PasteType as a desktop app to register a shortcut.'
    await invoke('bind_key', {combo:next})
    combo = next
    localStorage.setItem('shortcut', next)
  } catch (e) { error = String(e) }
  binding = false
  refresh(error, !!error)
  draft.focus()
}

shortcut.onclick = () => { recording = !recording; refresh() }
document.addEventListener('keydown', event => {
  if (busy && portal && event.key === 'Escape') invoke('stop_typing')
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
window.addEventListener('choose-target', () => {
  if (busy) refresh('Click PasteType first if inactive, then click the destination within 30 seconds. Return here to stop.')
})
window.addEventListener('summon', () => {
  recording = false
  summoned = true
  menu(false)
  refresh()
  draft.focus()
})
draft.oninput = () => refresh()
$('erase').onclick = () => { draft.value = ''; refresh(); draft.focus() }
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
$('reset').onclick = () => { menu(false); bind(defaultKey) }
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
type.onclick = async () => {
  if (type.disabled) return
  if (busy && portal) return invoke('stop_typing')
  menu(false)
  busy = true
  draft.readOnly = true
  refresh(portal ? 'Connecting to keyboard portal…' : 'Typing… Press ' + label() + ' to stop.')
  let error
  try {
    await invoke('type_text', {text:draft.value, delay})
    if ($('clear').checked) draft.value = ''
  } catch (e) { error = String(e) }
  busy = false
  draft.readOnly = false
  refresh(error, !!error)
  draft.focus()
}
document.body.classList.add('loading')
async function configureInput(x11) {
  const [usePortal, canSelect] = await invoke('configure_input', {x11})
  portal = usePortal
  $('x11row').hidden = !canSelect
  $('x11').checked = canSelect && !portal
  shortcut.title = portal ? 'Shortcut for X11 windows. Use the task switcher for native Wayland apps.' : 'Change global shortcut'
}
$('x11').onchange = async () => {
  const x11 = $('x11').checked
  binding = true
  $('x11').disabled = true
  refresh('Changing keyboard input…')
  let error
  try {
    await configureInput(x11)
    localStorage.setItem('x11', String(x11))
    summoned = false
  } catch (e) {
    $('x11').checked = !x11
    error = String(e)
  }
  binding = false
  $('x11').disabled = false
  refresh(error, !!error)
}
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
    await configureInput(localStorage.getItem('x11') === 'true')
  }
  await bind(localStorage.getItem('shortcut') || defaultKey)
}
start().catch(e => refresh(String(e), true)).finally(() => document.body.classList.remove('loading'))
