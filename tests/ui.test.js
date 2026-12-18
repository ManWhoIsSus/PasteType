const test = require('node:test')
const assert = require('node:assert/strict')
const fs = require('node:fs')
const vm = require('node:vm')
const shortcutFor = require('../ui/keys')

test('shortcut requires a modifier and accepts supported physical keys', () => {
  assert.equal(shortcutFor({code:'KeyA'}), null)
  assert.equal(shortcutFor({code:'Enter',ctrlKey:true}), null)
  assert.equal(shortcutFor({altKey:true,shiftKey:true,code:'KeyV'}), 'Alt+Shift+KeyV')
  assert.equal(shortcutFor({metaKey:true,code:'F12'}), 'Super+F12')
})

function launch(store = new Map(), portal = false, send) {
  const calls = [], events = {}, elements = {}
  const html = fs.readFileSync('ui/index.html','utf8')
  function element() {
    return {value:'', style:{}, classList:{toggle(){},add(){},remove(){}},
      focus(){}, setAttribute(){}, querySelector:element, scrollHeight:100}
  }
  for (const [,id] of html.matchAll(/id="(\w+)"/g)) elements[id] = element()
  const speeds = [...html.matchAll(/data-delay="(\d+)"/g)].map(([,delay]) =>
    ({...element(),dataset:{delay}}))
  const context = vm.createContext({
    window:{__TAURI__:{core:{async invoke(name,args) {
      calls.push([name,args])
      if (name === 'uses_wayland') return portal
      if (name === 'type_text' && send) return send(args)
      if (args?.combo === 'Alt+KeyZ') throw 'Unavailable'
      if (args?.text === 'stop') throw 'Cancelled'
    }}},addEventListener:(name,fn)=>events[name]=fn},
    document:{body:element(),getElementById:id=>elements[id],querySelector:()=>({offsetHeight:364}),
      querySelectorAll:()=>speeds,addEventListener:(name,fn)=>events[name]=fn},
    localStorage:{getItem:key=>store.get(key),setItem:(key,v)=>store.set(key,String(v))},
    matchMedia:()=>({matches:false}),screen:{availHeight:900}
  })
  for (const file of ['keys','app']) vm.runInContext(fs.readFileSync('ui/'+file+'.js','utf8'),context)
  return {calls,events,elements,speeds}
}
const tick = () => new Promise(resolve=>setImmediate(resolve))

test('record, reject a conflict, reload the saved shortcut', async () => {
  const store = new Map()
  const {elements,events} = launch(store)
  await tick()
  for (const code of ['KeyV','KeyZ']) {
    elements.shortcut.onclick()
    events.keydown({code,altKey:true,preventDefault(){}})
    await tick()
    assert.equal(elements.shortcut.textContent,'Alt + V')
  }
  assert.equal(elements.status.textContent,'Unavailable')
  const restarted = launch(store)
  await tick()
  assert.equal(restarted.calls.find(([name])=>name==='bind_key')[1].combo,'Alt+KeyV')
})

test('resize, select speed, send exact draft, clear only on success', async () => {
  const {elements:e,calls,speeds,events} = launch()
  await tick()
  events.summon()
  assert.equal(e.type.disabled,true)
  e.draft.value = 'ç\n\t.'
  e.draft.scrollHeight = 1200
  e.draft.oninput()
  assert.equal(e.draft.style.height,'390px')
  assert.match(e.status.textContent,/submit/)
  speeds[2].onclick()
  await e.type.onclick()
  const [,args] = calls.find(([name])=>name==='type_text')
  assert.equal(args.text,'ç\n\t.')
  assert.equal(args.delay,12)
  assert.equal(e.draft.value,'')
  e.draft.value = 'stop'
  e.draft.oninput()
  await e.type.onclick()
  assert.equal(e.draft.value,'stop')
  assert.equal(e.status.textContent,'Cancelled')
})

test('Wayland can type and stop even when shortcut registration fails', async () => {
  const {elements:e, calls, events} = launch(new Map([['shortcut','Alt+KeyZ']]), true)
  await tick()
  e.draft.value = 'hello'
  e.draft.oninput()
  assert.equal(e.type.disabled, false)
  assert.match(e.status.textContent, /Wayland/)
  const job = e.type.onclick()
  events['choose-target']()
  assert.match(e.status.textContent, /30 seconds/)
  events['request-keyboard']()
  assert.match(e.status.textContent, /permission/)
  events['keyboard-approved']()
  assert.match(e.status.textContent, /connected/)
  events['typing-wayland']()
  assert.match(e.status.textContent, /approved/)
  assert.equal(e.action.textContent, 'Stop')
  await e.type.onclick()
  await job
  assert.ok(calls.some(([name]) => name === 'stop_typing'))
  assert.equal(e.action.textContent, 'Type')
})


test('pin choice survives restart and stale X11 preference cannot force input', async () => {
  const store = new Map()
  const {elements:e} = launch(store, true)
  await tick()
  assert.equal(e.pin.checked, true)
  e.pin.checked = false
  await e.pin.onchange()
  store.set('x11', 'true')
  const restarted = launch(store, true)
  await tick()
  assert.ok(restarted.calls.some(([name,args]) => name === 'set_pinned' && !args.pinned))
  assert.match(restarted.elements.status.textContent, /automatically/)
  assert.equal(JSON.parse(fs.readFileSync('tauri.conf.json')).app.windows[0].alwaysOnTop, true)
})

for (const portal of [false, true]) {
  test('repeated resume keeps whitespace and Unicode, portal=' + portal, async () => {
    const pending = [4, 0, 2]
    const attempts = []
    const {elements:e, events} = launch(new Map(), portal, ({text}) => {
      attempts.push(text)
      if (pending.length) throw {sent:pending.shift(), message:'Stopped.'}
    })
    await tick()
    e.draft.value = '😀a\r\n   \t  b\n\n  '
    e.draft.oninput()
    assert.equal(e.resume.hidden, true)
    await e.type.onclick()
    assert.equal(e.resume.hidden, false)
    assert.match(e.count.textContent, /^4 of /)
    events.summon()
    await e.resume.onclick()
    assert.match(e.count.textContent, /^4 of /)
    await e.resume.onclick()
    assert.match(e.count.textContent, /^6 of /)
    await e.resume.onclick()
    assert.deepEqual(attempts, [
      '😀a\n   \t  b\n\n  ',
      '  \t  b\n\n  ',
      '  \t  b\n\n  ',
      '\t  b\n\n  '
    ])
    assert.equal(e.resume.hidden, true)
    assert.equal(e.draft.value, '')
  })
}

test('Type starts over and editing or clearing invalidates progress', async () => {
  const {elements:e,calls} = launch(new Map(), false, () => {
    throw {sent:1, message:'Paused.'}
  })
  await tick()
  e.draft.value = 'abc'
  e.draft.oninput()
  await e.type.onclick()
  await e.type.onclick()
  assert.deepEqual(calls.filter(([name]) => name === 'type_text').map(([,args]) => args.text), ['abc','abc'])
  assert.equal(e.resume.hidden, false)
  e.draft.value = 'abc '
  e.draft.oninput()
  assert.equal(e.resume.hidden, true)
  await e.type.onclick()
  e.erase.onclick()
  assert.equal(e.resume.hidden, true)
})

test('fresh and upgraded installs do not register the former default', async () => {
  for (const settings of [new Map(), new Map([['shortcut','Control+Shift+Space']])]) {
    const {elements:e, calls, events} = launch(settings)
    await tick()
    assert.equal(calls.some(([name]) => name === 'bind_key'), false)
    assert.equal(e.shortcut.textContent,'Set shortcut')
    assert.equal(e.removeShortcut.disabled,true)
    e.draft.value = '  test'
    e.draft.oninput()
    assert.equal(e.type.disabled,false)
    const job = e.type.onclick()
    events['typing-manual']()
    assert.equal(e.action.textContent,'Stop')
    assert.equal(e.type.disabled,false)
    await e.type.onclick()
    await job
    assert.ok(calls.some(([name]) => name === 'stop_typing'))
    assert.equal(calls.some(([name]) => ['dismiss','quit'].includes(name)), false)
    assert.equal(e.action.textContent,'Type')
  }
})

test('a deliberately chosen shortcut can be cleared and stays cleared', async () => {
  const settings = new Map([['shortcut','Alt+KeyX']])
  const {elements:e,events,calls} = launch(settings)
  await tick()
  assert.equal(e.shortcut.textContent, 'Alt + X')
  e.shortcut.onclick()
  events.keydown({ctrlKey:true,shiftKey:true,code:'Space',preventDefault(){}})
  await tick()
  const next = launch(settings)
  await tick()
  assert.equal(next.elements.shortcut.textContent, 'Ctrl + Shift + Space')
  await e.removeShortcut.onclick()
  assert.equal(calls.filter(([name]) => name === 'bind_key').at(-1)[1].combo, '')
  assert.equal(e.shortcut.textContent,'Set shortcut')
  const after = launch(settings)
  await tick()
  assert.equal(after.calls.some(([name]) => name === 'bind_key'),false)
})
