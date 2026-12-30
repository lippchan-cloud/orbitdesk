async function boot() {
  try {
    await reload()
    await view(document.body.dataset.initial)
  } catch (err) {
    $('#rail').innerHTML = `<div class="logo">${brand}</div>`
    top('读取失败')
    page.innerHTML = empty(err.message) + btn('retry', '重试')
    throw err
  }
}
on('retry', () => boot())
const loaded = boot()
window.smoke = async function () {
  await loaded
  const assert = (x, m) => {
    if (!x) throw Error(m)
  }
  for (let k of Object.keys(labels)) {
    await view(k)
    assert(page.children.length > 0, 'empty view ' + k)
  }
  await testConnect()
  await handlers.bleRefresh()
  await awaitBle(() => bluetooth.live?.rssi === -51)
  await handlers.bleDisconnect()
  await awaitBle(() => bluetooth.phase === 'idle')
  assert(!bluetooth.live && !$('.device').textContent.includes('86%'), 'stale Bluetooth data')
  let n = 0
  for (let row of [...state.faces]) {
    const p = await api('face.get', { id: row.id })
    await startEdit(p)
    assert($('#watch') && edit, 'editor')
    for (let [key, value] of [
      ['dx', 42],
      ['scale', 88],
      ['charge', 36],
      ['pulse', 177],
      ['weather', 17],
    ]) {
      let ctl = $('#' + key)
      ctl.value = value
      ctl.dispatchEvent(new Event('input'))
      ctl.dispatchEvent(new Event('change'))
    }
    assert(edit.p.design.layoutOffsets.hours.dx === 42, 'offset')
    assert(edit.stats.pulse === 177, 'simulation')
    await handlers.mip('', document.querySelector('[data-act=mip]'))
    assert($('#watch').width === 260, '260 preview')
    let pixels = $('#watch').getContext('2d').getImageData(0, 0, 260, 260).data
    assert(
      pixels.some((v, k) => k % 4 !== 3 && v > 120),
      'empty render',
    )
    handlers.undo()
    handlers.undo()
    if (n === 0 && state.demo) {
      await saveEdit()
      assert(state.faces[0].source === 'local', 'save')
    }
    n++
  }
  if (state.demo) {
    await change('plan.save', { name: '示例计划', day: state.today, minutes: 60 })
    view('calendar')
    assert(state.plans.length === 1, 'calendar')
  }
  if (state.feed.activities.length) {
    await handlers.detail(state.feed.activities[0].id)
    assert(modal.open, 'detail')
    modal.close()
  }
  view('home')
  return 'UI OK / ' + n + ' designs / ' + Object.keys(labels).length + ' views / BLE simulated'
}

window.showcase = async function (i) {
  await loaded
  if (!state.demo) throw Error('Demo only')
  if (i === 0) view('home')
  if (i === 1) view('studio')
  if (i === 2) await handlers.open('preset:1')
  if (i === 3) await testConnect()
  await new Promise((done) => setTimeout(done, 460))
  return true
}

async function awaitBle(check) {
  const end = Date.now() + 4000
  while (!check()) {
    if (Date.now() > end) throw Error('Bluetooth timeout ' + bluetooth.phase)
    await new Promise((done) => setTimeout(done, 30))
  }
}
async function testConnect() {
  await view('gear')
  await handlers.bleScan()
  await awaitBle(() => $('#blePanel [data-act="bleConnect"]'))
  $('#blePanel [data-act="bleConnect"]').click()
  await awaitBle(() => bluetooth.phase === 'connected' && bluetooth.live?.battery === 86)
  if (!$('#blePanel').textContent.includes('NOMAD') || !$('.device').textContent.includes('86%'))
    throw Error('Bluetooth UI')
}
