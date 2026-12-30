const metrics = { pulse: 78, charge: 86, move: 61, heat: 52, weather: 0, night: false }
const template = {
  hours: [182, 249],
  minutes: [182, 397],
  seconds: [182, 511],
  dateMonth: [531, 631],
  dateDay: [613, 631],
  heartRate: [200, 608],
  batteryIcon: [410, 845],
}
const fresh = {
  hours: [257, 373],
  minutes: [543, 373],
  seconds: [400, 558],
  dateMonth: [334, 196],
  dateDay: [466, 196],
  heartRate: [224, 558],
  batteryIcon: [588, 558],
}
const layers = {
  hours: '小时',
  minutes: '分钟',
  seconds: '秒数',
  heartRate: '心率',
  dateMonth: '月份',
  dateDay: '日期',
}
const fonts = (k) =>
  k.startsWith('date') ? 'dateStyles' : k === 'heartRate' ? 'metricStyles' : 'timeStyles'
function center(d, k) {
  let [x, y] = (d.orbit ? fresh : template)[k],
    o = d.layoutOffsets?.[k]
  return [x + (+o?.dx || 0), y + (+o?.dy || 0)]
}
async function loadDial(d) {
  let images = new Map()
  const add = (o) => {
    let src = typeof o === 'string' ? o : o?.dataUrl
    if (!/^data:image\/(png|webp|jpeg);base64,/.test(src) || images.has(src) || images.size >= 240)
      return
    let im = new Image()
    images.set(src, im)
    im.src = src
  }
  add(d.artwork)
  for (let k of Object.keys(layers)) add(d[fonts(k)]?.[k]?.rasterFont)
  if (d.animation?.enabled) d.animation.frames?.slice(0, 120).forEach(add)
  for (let k of ['day', 'night'])
    for (let c of [0, 1, 2, 14, 17, 37]) add(d.weatherIndicator?.assets?.[k]?.[c])
  for (let o of Object.values(d.configAssetOverrides?.['config:battery_icon']?.stateReplacements || {}))
    add(o)
  add(d.configAssetOverrides?.['config:time_second_icon']?.replacement)
  for (let a of Object.values(d.nativeData?.weather_temp_min?.assets || {}))
    Object.values(a).forEach(add)
  await Promise.all(
    [...images].map(async ([k, i]) => {
      try {
        await i.decode()
      } catch {
        images.delete(k)
      }
    }),
  )
  return (o) => images.get(typeof o === 'string' ? o : o?.dataUrl)
}
function ring(ctx, x, y, r, color, w, pct = 100, from = -Math.PI / 2, reverse = false) {
  if (!(r > 0) || pct <= 0) return
  ctx.beginPath()
  ctx.arc(x, y, r, from, from + ((reverse ? -1 : 1) * Math.PI * 2 * pct) / 100, reverse)
  ctx.strokeStyle = color
  ctx.lineWidth = w
  ctx.stroke()
}
function baseFace(c, d, m, clock, t) {
  let accent = d.accentColor,
    pattern = d.orbit.pattern
  c.fillStyle = pattern === 'tide' ? '#052f3b' : pattern === 'ridge' ? '#311418' : '#161b15'
  c.fillRect(0, 0, 800, 800)
  if (pattern === 'orbit') {
    for (let i = 0; i < 3; i++) {
      c.save()
      c.translate(400, 400)
      c.rotate(Math.PI * (i / 3 + t / 22000))
      c.beginPath()
      c.ellipse(0, 0, 353, 151, 0, 0, Math.PI * 2)
      c.lineWidth = 4
      c.strokeStyle = '#41542e'
      c.stroke()
      c.restore()
    }
  } else if (pattern === 'tide') {
    for (let j = 0; j < 11; j++) {
      c.beginPath()
      for (let x = 0; x <= 800; x += 6)
        c.lineTo(x, 85 + 61 * j + Math.sin(x / 62 + j / 4 + t / 1300) * 30)
      c.strokeStyle = '#115360'
      c.lineWidth = 8
      c.stroke()
    }
  } else {
    c.fillStyle = '#a4381b'
    c.beginPath()
    c.arc(400, 265, 130, 0, Math.PI * 2)
    c.fill()
    for (let i = 0; i < 3; i++) {
      c.beginPath()
      c.moveTo(0, 800)
      for (let x = 0; x < 820; x += 32)
        c.lineTo(x, 365 + i * 96 + Math.sin(x / 72 + i + t / 5500) * 87 + Math.cos(x / 22) * 31)
      c.lineTo(810, 800)
      c.fillStyle = ['#782e29', '#4a2020', '#261415'][i]
      c.fill()
    }
  }
  for (let i = 0; i < 60; i++) {
    c.save()
    c.translate(400, 400)
    c.rotate((i * Math.PI) / 30)
    c.fillStyle = i % 5 ? '#85918b' : '#fff'
    c.fillRect(-3, -390, 6, i % 5 ? 11 : 20)
    c.restore()
  }
  ring(c, 400, 400, 354, '#FFFFFF30', 13)
  ring(c, 400, 400, 354, accent, 13, m.move)
  ring(c, 400, 400, 380, accent, 22, 2, -Math.PI / 2 + (clock.getSeconds() * Math.PI) / 30)
  c.fillStyle = accent
  c.textAlign = 'center'
  c.textBaseline = 'middle'
  c.font = '800 64px system-ui'
  c.fillText('/', 400, 192)
  c.fillRect(390, 324, 20, 20)
  c.fillRect(390, 398, 20, 20)
  c.font = 'bold 27px system-ui'
  c.fillText('BPM', 224, 503)
  c.fillText('SEC', 400, 503)
  if (d.layerVisibility?.batteryIcon !== false) {
    c.fillText('PWR', 588, 503)
    c.font = 'bold 48px system-ui'
    c.fillText(m.charge + '%', 588, 558)
  }
  ring(c, 400, 558, 73, accent, 7, m.heat)
  if (d.layerVisibility?.weather !== false) {
    c.fillStyle = '#fff'
    c.font = '600 32px system-ui'
    c.fillText(
      { 0: m.night ? '夜晴' : '晴', 1: '多云', 14: '雨', 17: '雪', 37: '雷暴', 2: '雾' }[m.weather] +
        '   ' +
        (m.weather === 17 ? '−12 / −3' : '8 / 21') +
        '°C',
      400,
      674,
    )
  }
}
function renderDial(c, d, im, t, clock, m) {
  c.save()
  c.fillStyle = d.backgroundColor || '#000'
  c.fillRect(0, 0, 800, 800)
  const show = (k) => d.layerVisibility?.[k] !== false
  const draw = (item, ...args) => {
    const pic = im(item)
    if (pic) c.drawImage(pic, ...args)
  }
  if (d.orbit) baseFace(c, d, m, clock, t)
  if (d.artworkVisible !== false) draw(d.artwork, 0, 0, 800, 800)
  const a = d.animation
  if (a?.enabled && a.frames?.length) {
    const delays = a.frames.map((_, i) => Math.max(30, Number(a.delays?.[i]) || 200))
    let moment = t % delays.reduce((x, y) => x + y, 0),
      index = 0
    while (index < delays.length - 1 && moment >= delays[index]) moment -= delays[index++]
    draw(a.frames[index], a.x, a.y, a.width, a.height)
  }
  function progress(g, n, color, rect) {
    if (!g) return
    if (g.arcEnabled && g.arc) {
      let r = g.arc
      ring(c, r.centerX, r.centerY, r.radiusX, color, r.strokeWidth, n, 0, true)
    } else if (rect && g.rect) {
      let { x0, x1, y0, y1, direction } = g.rect,
        w = x1 - x0,
        h = y1 - y0,
        f = n / 100
      c.fillStyle = color
      if (direction === 'bottom' || direction === 'top')
        c.fillRect(x0, y0 + (direction === 'bottom' ? h * (1 - f) : 0), w, h * f)
      else c.fillRect(x0 + (direction === 'right' ? w * (1 - f) : 0), y0, w * f, h)
    }
  }
  let ex = d.exerciseProgress,
    kc = d.kcalProgress
  if (ex?.enabled) progress(ex, m.move, ex.color, true)
  if (kc) progress(kc, m.heat, kc.arcEnabled ? kc.arcColor : kc.rectColor, kc.rectEnabled)
  const cell = d.configAssetOverrides?.['config:battery_icon']
  if (show('batteryIcon') && cell?.enabled && cell.stateReplacements) {
    let q = cell.stateReplacements[1 + Math.floor(m.charge / 10)] || cell.stateReplacements[0]
    if (q) {
      let [x, y] = center(d, 'batteryIcon'),
        w = q.width * (cell.scale || 1),
        h = q.height * (cell.scale || 1)
      draw(q, x - w / 2, y - h / 2, w, h)
    }
  }
  const wx = d.weatherIndicator
  if (show('weather') && wx?.enabled) {
    let asset = wx.assets?.[m.night ? 'night' : 'day']?.[m.weather],
      pic = im(asset)
    if (pic) draw(asset, wx.x, wx.y, pic.width * wx.scale, pic.height * wx.scale)
  }
  const temp = d.nativeData?.weather_temp_min
  if (temp?.enabled && temp.assets) {
    const s = temp.scale || 1,
      at = temp.assets
    let values =
      { 0: '8/21', 1: '12/20', 14: '3/15', 2: '0/9', 17: '-12/-3', 37: '16/24' }[m.weather] + 'c'
    const glyphs = Array.from(values, (ch) =>
      im(
        ch === '/'
          ? at.separator?.[0]
          : ch === '-'
            ? at.symbols?.[0]
            : ch === 'c'
              ? at.unit?.[0]
              : at.digits?.[ch],
      ),
    ).filter(Boolean)
    let x = temp.x + ((218 - glyphs.reduce((n, g) => n + g.width, 0)) * s) / 2 - 8
    for (let g of glyphs) {
      c.drawImage(g, x, temp.y, g.width * s, g.height * s)
      x += g.width * s
    }
  }
  const nums = {
    hours: pad(clock.getHours()),
    minutes: pad(clock.getMinutes()),
    seconds: pad(clock.getSeconds()),
    heartRate: m.pulse,
    dateMonth: clock.getMonth() + 1,
    dateDay: clock.getDate(),
  }
  for (let [k, v] of Object.entries(nums)) {
    if (!show(k)) continue
    let st = d[fonts(k)]?.[k] || {},
      r = st.rasterFont,
      pic = im(r),
      [x, y] = center(d, k),
      s = st.scale || 1,
      txt = String(v)
    if (pic) {
      let cols = r.columns || 5,
        glyphs = r.glyphs || '0123456789',
        w = pic.width / cols,
        h = pic.height / Math.ceil(glyphs.length / cols)
      for (let j = 0; j < txt.length; j++) {
        let q = glyphs.indexOf(txt[j])
        if (q >= 0)
          c.drawImage(
            pic,
            (q % cols) * w,
            Math.floor(q / cols) * h,
            w,
            h,
            Math.round(x + (j - txt.length / 2) * w * s),
            Math.round(y - (h * s) / 2),
            w * s,
            h * s,
          )
      }
    } else {
      let big = k === 'hours' || k === 'minutes'
      c.fillStyle = k === 'minutes' ? d.accentColor : '#fff'
      c.font = `800 ${s * (big ? 197 : 56)}px system-ui`
      c.textAlign = 'center'
      c.textBaseline = 'middle'
      c.fillText(txt, x, y, big ? 258 : 126)
    }
  }
  const tick = d.configAssetOverrides?.['config:time_second_icon']
  if (tick?.enabled) {
    c.translate(400, 400)
    c.rotate((clock.getSeconds() * Math.PI) / 30)
    draw(tick.replacement, -400, -400)
  }
  c.restore()
}
function animate(selector, d, im, g, session = null) {
  let canvas = $(selector)
  if (!canvas) return
  const buffer = document.createElement('canvas')
  buffer.width = buffer.height = 800
  const ctx = buffer.getContext('2d'),
    view = canvas.getContext('2d', { willReadFrequently: true })
  let prev = 0
  function refresh() {
    const ms = session?.paused ?? Date.now(),
      m = session?.stats || metrics
    renderDial(ctx, d, im, ms, new Date(ms), m)
    let w = session?.mip ? 260 : 800
    if (canvas.width !== w) canvas.width = canvas.height = w
    view.imageSmoothingQuality = 'high'
    view.drawImage(buffer, 0, 0, w, w)
    if (w === 260) {
      let pix = view.getImageData(0, 0, w, w)
      for (let k = 0; k < pix.data.length; k += 4)
        for (let j = 0; j < 3; j++) pix.data[k + j] = Math.round(pix.data[k + j] / 85) * 85
      view.putImageData(pix, 0, 0)
    }
  }
  if (session) session.refresh = refresh
  refresh()
  function tick(t) {
    if (g !== generation || !canvas.isConnected) return
    if (t - prev >= 95 && !session?.paused) {
      prev = t
      refresh()
    }
    requestAnimationFrame(tick)
  }
  requestAnimationFrame(tick)
}
