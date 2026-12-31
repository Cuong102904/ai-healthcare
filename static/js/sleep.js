function evaluateSleep(day) {
  const total = day.sleep_minutes || 0;
  if (total <= 0) return null;

  const deepPct = (day.sleep_deep_minutes / total) * 100;
  const remPct = (day.sleep_rem_minutes / total) * 100;
  const lightPct = (day.sleep_light_minutes / total) * 100;
  const awakeCount = day.sleep_awake_count || 0;
  const awakeMin = day.sleep_awake_minutes || 0;

  // Bedtime in hours relative to 18:00 VN (so 22:00 = 4, 23:30 = 5.5, 01:00 = 7, 02:30 = 8.5)
  let bedRelH = null;
  if (day.sleep_bedtime) {
    const d = new Date((day.sleep_bedtime + 7 * 3600) * 1000);
    const h = d.getUTCHours() + d.getUTCMinutes() / 60;
    bedRelH = h >= 18 ? h - 18 : h + 6;
  }

  // 1. Duration score (35 pts): 7-9h optimal
  let durPts = 35;
  let durStatus = 'Normal';
  if (total < 420) {
    durPts = Math.max(8, Math.round(35 * (total / 420)));
    durStatus = 'Low';
  } else if (total > 570) {
    durPts = 30;
    durStatus = 'High';
  }

  // 2. Deep % (20 pts): 15-25% optimal
  let deepPts = 20;
  let deepStatus = 'Normal';
  if (deepPct < 15) {
    deepPts = Math.max(6, Math.round(20 * (deepPct / 15)));
    deepStatus = 'Low';
  } else if (deepPct > 25) {
    deepPts = 18;
    deepStatus = 'High';
  }

  // 3. REM % (20 pts): 20-25% optimal (15-25% acceptable)
  let remPts = 20;
  let remStatus = 'Normal';
  if (remPct < 20) {
    remPts = Math.max(6, Math.round(20 * (remPct / 20)));
    remStatus = 'Low';
  } else if (remPct > 25) {
    remPts = 18;
    remStatus = 'High';
  }

  // Light %: 45-60% normal
  const lightStatus = lightPct < 45 ? 'Low' : lightPct > 60 ? 'High' : 'Normal';

  // 4. Bedtime timing (15 pts): 22:00-23:30 (rel 4.0-5.5) optimal
  let bedPts = 12;
  let bedStatus = 'Normal';
  if (bedRelH !== null) {
    if (bedRelH < 4.0) {
      bedPts = 14;
      bedStatus = 'Early';
    } else if (bedRelH <= 5.5) {
      bedPts = 15;
      bedStatus = 'Normal';
    } else if (bedRelH <= 6.5) {
      bedPts = 10;
      bedStatus = 'Late';
    } else {
      bedPts = 4;
      bedStatus = 'Late';
    }
  }

  // 5. Continuity (10 pts)
  let contPts = 10;
  let awakeStatus = 'Normal';
  if (awakeCount >= 3 || awakeMin > 30) {
    contPts = 3;
    awakeStatus = 'High';
  } else if (awakeCount === 2 || awakeMin > 15) {
    contPts = 6;
    awakeStatus = 'High';
  } else if (awakeCount === 1) {
    contPts = 8;
  }

  const score = Math.min(100, Math.max(0, durPts + deepPts + remPts + bedPts + contPts));
  const tier = score >= 85 ? 'Excellent' : score >= 70 ? 'Good' : score >= 55 ? 'Fair' : 'Poor';
  const color = score >= 85 ? '#10b981' : score >= 70 ? '#38bdf8' : score >= 55 ? '#f59e0b' : '#ef4444';

  const notes = [];
  if (bedStatus === 'Late') {
    notes.push(`Went to bed late at ${fmtClockVN(day.sleep_bedtime)} (target 22:00–23:30).`);
  } else if (bedRelH !== null) {
    notes.push(`Bedtime ${fmtClockVN(day.sleep_bedtime)} is within healthy circadian window.`);
  }
  if (durStatus === 'Low') {
    notes.push(`Total sleep ${fmtHM(total)} is below the 7h–9h adult recommendation.`);
  } else if (durStatus === 'High') {
    notes.push(`Total sleep ${fmtHM(total)} is above the 7h–9h typical range.`);
  } else {
    notes.push(`Total sleep ${fmtHM(total)} meets the 7h–9h adult target.`);
  }
  if (deepStatus === 'Low') {
    notes.push(`Deep sleep (${deepPct.toFixed(0)}%) is low — physical recovery may be reduced.`);
  } else {
    notes.push(`Deep sleep (${deepPct.toFixed(0)}%) is ${deepStatus.toLowerCase()} (target 15–25%).`);
  }
  if (remStatus === 'Low') {
    notes.push(`REM sleep (${remPct.toFixed(0)}%) is below the 20–25% target.`);
  } else {
    notes.push(`REM sleep (${remPct.toFixed(0)}%) is ${remStatus.toLowerCase()} (target 20–25%).`);
  }
  if (awakeStatus === 'High') {
    notes.push(`Interrupted sleep: ${awakeCount} awakening(s), ${Math.round(awakeMin)}m awake.`);
  }

  return {
    score, tier, color, notes,
    deepPct, remPct, lightPct, bedRelH,
    durStatus, deepStatus, remStatus, lightStatus, bedStatus, awakeStatus,
  };
}

function rangeBarHtml(val, min, max, normLow, normHigh, status) {
  const clamp = v => Math.max(0, Math.min(100, ((v - min) / (max - min)) * 100));
  const left = clamp(normLow);
  const width = Math.max(4, clamp(normHigh) - left);
  const dot = clamp(val);
  const dotColor = status === 'Normal' ? '#10b981' : status === 'Late' ? '#ef4444' : status === 'High' ? '#38bdf8' : '#f59e0b';
  return `
    <div class="range-track">
      <div class="range-normal" style="left:${left.toFixed(1)}%;width:${width.toFixed(1)}%;"></div>
      <div class="range-dot" style="left:${dot.toFixed(1)}%;background:${dotColor};"></div>
    </div>
  `;
}

function tsToVnDatetimeLocal(unixSec) {
  if (!unixSec) return '';
  const d = new Date((unixSec + 7 * 3600) * 1000);
  const y = d.getUTCFullYear();
  const mo = String(d.getUTCMonth() + 1).padStart(2, '0');
  const da = String(d.getUTCDate()).padStart(2, '0');
  const hh = String(d.getUTCHours()).padStart(2, '0');
  const mm = String(d.getUTCMinutes()).padStart(2, '0');
  return `${y}-${mo}-${da}T${hh}:${mm}`;
}

function vnDatetimeLocalToTs(val) {
  if (!val || !/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}$/.test(val)) return null;
  const [datePart, timePart] = val.split('T');
  const [y, mo, da] = datePart.split('-').map(Number);
  const [hh, mm] = timePart.split(':').map(Number);
  const utcMs = Date.UTC(y, mo - 1, da, hh, mm, 0) - 7 * 3600 * 1000;
  return Math.floor(utcMs / 1000);
}

function tsToVnTime(unixSec) {
  if (!unixSec) return '';
  const d = new Date((unixSec + 7 * 3600) * 1000);
  const hh = String(d.getUTCHours()).padStart(2, '0');
  const mm = String(d.getUTCMinutes()).padStart(2, '0');
  return `${hh}:${mm}`;
}

function vnDateTimeToTs(dateStr, hhmm) {
  if (!dateStr || !hhmm || !/^\d{2}:\d{2}$/.test(hhmm)) return null;
  const [y, mo, da] = dateStr.split('-').map(Number);
  const [hh, mm] = hhmm.split(':').map(Number);
  const utcMs = Date.UTC(y, mo - 1, da, hh, mm, 0) - 7 * 3600 * 1000;
  return Math.floor(utcMs / 1000);
}

function renderNapTimelineSvg(day) {
  const napMin = Math.round(day.sleep_nap_minutes || 0);
  if (napMin <= 0) return '';
  const creditMin = Math.round(napMin * 0.8);
  const ns = day.sleep_nap_start;
  const ne = day.sleep_nap_end;
  if (!ns || !ne || ne <= ns) {
    return `<div style="margin-top:12px;padding:10px 12px;border-radius:10px;background:rgba(56,189,248,0.08);border:1px dashed rgba(56,189,248,0.35);font-size:0.8rem;color:var(--muted);">
      <strong style="color:var(--cyan);">Daytime Nap:</strong> ${napMin}m logged (+${creditMin}m Sleep Debt credit at 0.8×). Set Nap Start & End in Edit Sleep to plot on the daytime axis.
    </div>`;
  }
  const dayStart11 = vnDateTimeToTs(day.date, '11:00');
  const dayEnd18 = vnDateTimeToTs(day.date, '18:00');
  const minTs = Math.min(dayStart11, ns - 1800);
  const maxTs = Math.max(dayEnd18, ne + 1800);
  const span = Math.max(1, maxTs - minTs);
  const W = 820, H = 68, padL = 58, padR = 16, padT = 10, padB = 22;
  const plotW = W - padL - padR;

  const x = padL + ((ns - minTs) / span) * plotW;
  const w = Math.max(8, ((ne - ns) / span) * plotW);
  const tip = `Daytime Nap (Manual): ${fmtClockVN(ns)}–${fmtClockVN(ne)} (${napMin}m) • +${creditMin}m Sleep Debt credit (0.8×)`;

  const defs = `<defs>
    <pattern id="napHatch" width="8" height="8" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
      <rect width="8" height="8" fill="rgba(56,189,248,0.22)" />
      <line x1="0" y1="0" x2="0" y2="8" stroke="rgba(56,189,248,0.55)" stroke-width="2" />
    </pattern>
  </defs>`;

  let ticks = '';
  const tickCount = 5;
  for (let i = 0; i <= tickCount; i++) {
    const ts = Math.round(minTs + (span * i) / tickCount);
    const tx = padL + (plotW * i) / tickCount;
    ticks += `<text x="${tx.toFixed(1)}" y="${H - 4}" text-anchor="middle" fill="#94a3b8" font-size="10">${fmtClockVN(ts)}</text>`;
  }

  return `
    <div style="margin-top:14px;padding-top:12px;border-top:1px solid var(--border);">
      <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:6px;font-size:0.76rem;color:var(--muted);">
        <span>Daytime Nap (${fmtClockVN(ns)} → ${fmtClockVN(ne)})</span>
        <span style="color:var(--cyan);font-weight:600;">${napMin}m • +${creditMin}m Sleep Debt credit (0.8×)</span>
      </div>
      <svg viewBox="0 0 ${W} ${H}" style="width:100%;height:auto;display:block;">
        ${defs}
        <text x="${padL - 8}" y="${padT + 18}" text-anchor="end" fill="#38bdf8" font-size="11">Nap</text>
        <line x1="${padL}" y1="${padT + 14}" x2="${W - padR}" y2="${padT + 14}" stroke="rgba(255,255,255,0.06)" />
        <rect class="info-tip-svg" data-tip="${escHtml(tip)}" x="${x.toFixed(1)}" y="${padT + 2}" width="${w.toFixed(1)}" height="24" rx="4" fill="url(#napHatch)" stroke="#38bdf8" stroke-width="1.2" stroke-dasharray="4 3" style="cursor:pointer;"><title>${escHtml(tip)}</title></rect>
        ${ticks}
      </svg>
    </div>
  `;
}

function defaultSleepInputsForDate(day) {
  if (day.sleep_bedtime && day.sleep_wakeup) {
    return {
      bed: tsToVnDatetimeLocal(day.sleep_bedtime),
      wake: tsToVnDatetimeLocal(day.sleep_wakeup),
    };
  }
  const [y, mo, da] = day.date.split('-').map(Number);
  const prev = new Date(Date.UTC(y, mo - 1, da - 1));
  const py = prev.getUTCFullYear();
  const pmo = String(prev.getUTCMonth() + 1).padStart(2, '0');
  const pda = String(prev.getUTCDate()).padStart(2, '0');
  return {
    bed: `${py}-${pmo}-${pda}T23:00`,
    wake: `${day.date}T07:00`,
  };
}

function renderSleepTab(day, history) {
  const root = document.getElementById('sleepRoot');
  if (!day) {
    root.innerHTML = `<div class="card"><div style="color:var(--muted);">No sleep data available yet.</div></div>`;
    return;
  }
  const total = day.sleep_minutes || 0;
  const awake = day.sleep_awake_minutes || 0;
  const timeInBed = total + awake;
  const efficiency = timeInBed > 0 ? Math.round((total / timeInBed) * 100) : null;
  const deepPct = total > 0 ? Math.round((day.sleep_deep_minutes / total) * 100) : 0;
  const remPct = total > 0 ? Math.round((day.sleep_rem_minutes / total) * 100) : 0;
  const lightPct = total > 0 ? Math.round((day.sleep_light_minutes / total) * 100) : 0;
  const ev = evaluateSleep(day);

  const recentWithSleep = (history || []).slice(-7).filter(d => (d.sleep_minutes || 0) > 0);
  const sleepDebtMin = recentWithSleep.reduce(
    (acc, d) => acc + Math.max(0, 450 - ((d.sleep_minutes || 0) + 0.8 * (d.sleep_nap_minutes || 0))),
    0
  );
  const bedtimesRel = recentWithSleep
    .map(d => {
      if (!d.sleep_bedtime) return null;
      const dt = new Date((d.sleep_bedtime + 7 * 3600) * 1000);
      const mins = dt.getUTCHours() * 60 + dt.getUTCMinutes();
      return mins < 720 ? mins + 1440 : mins;
    })
    .filter(v => v !== null);
  let consistencyText = '--';
  if (bedtimesRel.length >= 2) {
    const mean = bedtimesRel.reduce((a, b) => a + b, 0) / bedtimesRel.length;
    const avgDev = Math.round(bedtimesRel.reduce((a, b) => a + Math.abs(b - mean), 0) / bedtimesRel.length);
    consistencyText = `±${avgDev}m`;
  }

  const effStatus = efficiency === null ? 'Low' : efficiency >= 85 ? 'Normal' : 'Low';
  const reg = day.sleep_regularity || null;
  const sc = day.sleep_score || null;

  function fmtDeltaMin(delta) {
    if (delta === null || delta === undefined) return '--';
    const r = Math.round(delta);
    if (Math.abs(r) <= 10) return 'On schedule';
    return r > 0 ? `+${r}m later` : `${Math.abs(r)}m earlier`;
  }

  function deltaColor(delta) {
    if (delta === null || delta === undefined) return 'var(--muted)';
    const a = Math.abs(delta);
    if (a <= 20) return 'var(--green)';
    if (a <= 45) return 'var(--amber)';
    return 'var(--red)';
  }

  function sdColor(sd) {
    if (sd === null || sd === undefined) return 'var(--muted)';
    if (sd <= 30) return 'var(--green)';
    if (sd <= 60) return 'var(--amber)';
    return 'var(--red)';
  }

  function scoreColor(v) {
    if (v >= 85) return 'var(--green)';
    if (v >= 70) return 'var(--cyan)';
    if (v >= 55) return 'var(--amber)';
    return 'var(--red)';
  }

  const sleepScoreBlock = sc ? `
    <div style="margin-top:14px;padding:12px;border-radius:12px;background:rgba(255,255,255,0.03);border:1px solid var(--border);">
      <div style="display:flex;justify-content:space-between;align-items:baseline;gap:8px;">
        <span style="font-size:0.78rem;color:var(--muted);font-weight:600;letter-spacing:0.04em;text-transform:uppercase;">
          Sleep Score (0–100) ${infoTip('A simple 100-point sleep quality score made of 3 easy-to-understand parts: how long you slept (50 pts), how close your bedtime was to your usual schedule (30 pts), and how uninterrupted your sleep was (20 pts).')}
        </span>
        <strong style="font-size:1.35rem;color:${scoreColor(sc.total)}">${sc.total}<span style="font-size:0.78rem;color:var(--dim);font-weight:500;">/100</span></strong>
      </div>
      <div style="display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:8px;margin-top:10px;font-size:0.76rem;">
        <div style="padding:6px 8px;border-radius:8px;background:rgba(255,255,255,0.025);">
          <div style="color:var(--muted);">Duration ${infoTip('Up to 50 points for sleeping enough hours. Sleeping 7–9 hours earns the full 50 points; shorter sleep scores lower.')}</div>
          <strong style="color:var(--text);">${sc.duration_pts} / 50</strong>
        </div>
        <div style="padding:6px 8px;border-radius:8px;background:rgba(255,255,255,0.025);">
          <div style="color:var(--muted);">Bedtime ${infoTip('Up to 30 points for going to bed near your usual time over the past 2 weeks. Within ±15 minutes earns full points; going to bed much earlier or later lowers this score.')}</div>
          <strong style="color:var(--text);">${sc.consistency_pts} / 30</strong>
        </div>
        <div style="padding:6px 8px;border-radius:8px;background:rgba(255,255,255,0.025);">
          <div style="color:var(--muted);">Continuity ${infoTip('Up to 20 points for sleeping through the night with few wake-ups. Frequent awakenings or long awake time during the night deduct points.')}</div>
          <strong style="color:var(--text);">${sc.continuity_pts} / 20</strong>
        </div>
      </div>
    </div>
  ` : '';

  const regularityBlock = reg ? `
    <div class="mini-stats" style="margin-top:10px;grid-template-columns:repeat(2,minmax(0,1fr));">
      <div class="mini-box">
        <div class="mini-label">Bedtime vs Usual ${infoTip('How much earlier or later you fell asleep compared to your recent average bedtime (up to 13 prior nights). Staying within ±20 minutes helps keep your body clock steady.')}</div>
        <div class="mini-val" style="font-size:0.95rem;color:${deltaColor(reg.bedtime_delta_min)}">${fmtDeltaMin(reg.bedtime_delta_min)}</div>
      </div>
      <div class="mini-box">
        <div class="mini-label">Wake-up vs Usual ${infoTip('How much earlier or later you woke up compared to your recent average wake-up time. Waking up at a steady time every day is one of the strongest habits for better energy.')}</div>
        <div class="mini-val" style="font-size:0.95rem;color:${deltaColor(reg.wakeup_delta_min)}">${fmtDeltaMin(reg.wakeup_delta_min)}</div>
      </div>
      <div class="mini-box">
        <div class="mini-label">Bedtime Spread (SD) ${infoTip('How much your bedtime jumps around from night to night over the past 1–2 weeks. Under 30 minutes = very steady; 30–60 minutes = moderate; over 60 minutes = irregular.')}</div>
        <div class="mini-val" style="font-size:0.95rem;color:${sdColor(reg.bedtime_sd_min)}">${reg.bedtime_sd_min !== null && reg.bedtime_sd_min !== undefined ? '±' + Math.round(reg.bedtime_sd_min) + 'm' : '--'}</div>
      </div>
      <div class="mini-box">
        <div class="mini-label">Wake-up Spread (SD) ${infoTip('How much your wake-up time varies from day to day over the past 1–2 weeks. Under 30 minutes = very steady; 30–60 minutes = moderate; over 60 minutes = irregular.')}</div>
        <div class="mini-val" style="font-size:0.95rem;color:${sdColor(reg.wakeup_sd_min)}">${reg.wakeup_sd_min !== null && reg.wakeup_sd_min !== undefined ? '±' + Math.round(reg.wakeup_sd_min) + 'm' : '--'}</div>
      </div>
    </div>
  ` : '';

  const defaultInputs = defaultSleepInputsForDate(day);
  const overrideBadge = day.sleep_is_override
    ? `<span class="pill" style="color:var(--amber);border-color:rgba(245,158,11,0.4);background:rgba(245,158,11,0.12);">Manual Override</span>`
    : '';
  const napMin = Math.round(day.sleep_nap_minutes || 0);
  const napStartVal = tsToVnTime(day.sleep_nap_start);
  const napEndVal = tsToVnTime(day.sleep_nap_end);
  const napLabel = (day.sleep_nap_start && day.sleep_nap_end)
    ? `Nap: ${fmtClockVN(day.sleep_nap_start)}–${fmtClockVN(day.sleep_nap_end)} (${napMin}m)`
    : `Nap: ${napMin}m`;
  const napBadge = napMin > 0
    ? `<span class="pill" style="color:var(--cyan);border-color:rgba(56,189,248,0.4);background:rgba(56,189,248,0.12);">${napLabel}</span>`
    : '';
  const overrideFormHtml = `
    <form id="sleepOverrideForm" style="display:none;margin-top:12px;padding:12px;border-radius:12px;background:rgba(255,255,255,0.03);border:1px solid var(--border-strong);">
      <div style="display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:10px;">
        <div class="form-row">
          <label style="font-size:0.74rem;color:var(--muted);">Bedtime (UTC+7)</label>
          <input type="datetime-local" id="ovBedtime" value="${escHtml(defaultInputs.bed)}" required style="padding:6px 8px;font-size:0.8rem;" />
        </div>
        <div class="form-row">
          <label style="font-size:0.74rem;color:var(--muted);">Wake-up (UTC+7)</label>
          <input type="datetime-local" id="ovWakeup" value="${escHtml(defaultInputs.wake)}" required style="padding:6px 8px;font-size:0.8rem;" />
        </div>
      </div>
      <div style="display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:10px;margin-top:10px;">
        <div class="form-row">
          <label style="font-size:0.74rem;color:var(--muted);">Nap Start (optional)</label>
          <input type="time" id="ovNapStart" value="${escHtml(napStartVal)}" style="padding:6px 8px;font-size:0.8rem;" />
        </div>
        <div class="form-row">
          <label style="font-size:0.74rem;color:var(--muted);">Nap End (optional)</label>
          <input type="time" id="ovNapEnd" value="${escHtml(napEndVal)}" style="padding:6px 8px;font-size:0.8rem;" />
        </div>
        <div class="form-row">
          <label style="font-size:0.74rem;color:var(--muted);">Nap (min) ${infoTip('Manual daytime nap (0–180m). Conservatively credited at 0.8× toward Sleep Debt only — never alters nightly Sleep Score, Regularity, or sleep stage charts.')}</label>
          <input type="number" id="ovNap" min="0" max="180" step="5" value="${napMin}" style="padding:6px 8px;font-size:0.8rem;" />
        </div>
      </div>
      <div style="display:flex;align-items:flex-end;gap:10px;margin-top:10px;flex-wrap:wrap;">
        <div class="form-row" style="width:110px;">
          <label style="font-size:0.74rem;color:var(--muted);">Awake (min)</label>
          <input type="number" id="ovAwake" min="0" max="300" step="1" value="${Math.round(day.sleep_awake_minutes || 0)}" style="padding:6px 8px;font-size:0.8rem;" />
        </div>
        <button type="submit" class="primary" id="saveSleepOverrideBtn" style="padding:7px 12px;font-size:0.8rem;">Save Override</button>
        ${day.sleep_is_override ? `<button type="button" id="resetSleepOverrideBtn" style="padding:7px 12px;font-size:0.8rem;color:var(--amber);border-color:rgba(245,158,11,0.4);">Reset to Watch Data</button>` : ''}
      </div>
      <div id="sleepOverrideErr" style="font-size:0.76rem;color:var(--red);margin-top:8px;"></div>
    </form>
  `;

  const evalSection = ev ? `
    <section class="sleep-eval-grid">
      <div class="card">
        <div class="card-kicker">
          <span>Sleep Summary & Regularity ${infoTip('Combines your wearable sleep measurements with a transparent 50/30/20 sleep score and schedule regularity tracking.')}</span>
          <div style="display:flex;align-items:center;gap:6px;flex-wrap:wrap;">
            ${overrideBadge}
            ${napBadge}
            <span class="pill">${day.date}</span>
            <button type="button" id="editSleepBtn" style="padding:4px 10px;font-size:0.74rem;border-radius:8px;">Edit Sleep</button>
          </div>
        </div>
        ${overrideFormHtml}
        ${sleepScoreBlock}
        <div class="mini-stats" style="margin-top:12px;grid-template-columns:repeat(2,minmax(0,1fr));">
          <div class="mini-box">
            <div class="mini-label">Total Sleep ${infoTip('Actual time spent asleep, excluding awake periods.')}</div>
            <div class="mini-val" style="color:var(--text)">${fmtHM(total)}</div>
          </div>
          <div class="mini-box">
            <div class="mini-label">Efficiency ${infoTip('Percentage of time in bed actually spent asleep. Healthy target is 85% or higher.')}</div>
            <div class="mini-val" style="color:${efficiency !== null && efficiency >= 85 ? 'var(--green)' : 'var(--amber)'}">${efficiency !== null ? efficiency + '%' : '--'}</div>
          </div>
          <div class="mini-box">
            <div class="mini-label">7d Sleep Debt ${infoTip('Total hours of sleep you missed over the past 7 nights compared to a 7.5-hour nightly target. Manual naps are conservatively credited at 0.8×.')}</div>
            <div class="mini-val" style="color:${sleepDebtMin > 120 ? 'var(--amber)' : 'var(--cyan)'}">${fmtHM(sleepDebtMin)}</div>
          </div>
          <div class="mini-box">
            <div class="mini-label">Consistency ${infoTip('Average bedtime variation across recent nights. Smaller variation keeps your internal body clock stable.')}</div>
            <div class="mini-val">${consistencyText}</div>
          </div>
        </div>
        ${regularityBlock}
        <div style="font-size:0.8rem;color:var(--muted);margin-top:14px;">
          Window: <b style="color:var(--text)">${fmtClockVN(day.sleep_bedtime)} → ${fmtClockVN(day.sleep_wakeup)}</b>
          ${day.sleep_breath_quality ? ` • Breath Quality: <b style="color:var(--text)">${day.sleep_breath_quality}/100</b>` : ''}
        </div>
      </div>

      <div class="card">
        <div class="card-kicker">
          <span>Sleep Stages vs Reference ${infoTip('Compares your measured sleep stages against adult reference ranges from the National Sleep Foundation.')}</span>
          <span class="pill">NSF Reference</span>
        </div>
        <div class="sleep-metric-row">
          <span>Total Duration<br><small style="color:var(--dim)">Ref 7h–9h</small></span>
          ${rangeBarHtml(total / 60, 4, 11, 7, 9, ev.durStatus)}
          <strong style="text-align:right">${fmtHM(total)}</strong>
          ${statusChipHtml(ev.durStatus)}
        </div>
        <div class="sleep-metric-row">
          <span>Efficiency<br><small style="color:var(--dim)">Ref ≥ 85%</small></span>
          ${rangeBarHtml(efficiency ?? 0, 50, 100, 85, 100, effStatus)}
          <strong style="text-align:right">${efficiency !== null ? efficiency + '%' : '--'}</strong>
          ${statusChipHtml(effStatus)}
        </div>
        <div class="sleep-metric-row">
          <span>Deep Sleep<br><small style="color:var(--dim)">Ref 15–25%</small></span>
          ${rangeBarHtml(ev.deepPct, 0, 45, 15, 25, ev.deepStatus)}
          <strong style="text-align:right">${ev.deepPct.toFixed(0)}% (${Math.round(day.sleep_deep_minutes)}m)</strong>
          ${statusChipHtml(ev.deepStatus)}
        </div>
        <div class="sleep-metric-row">
          <span>REM Sleep<br><small style="color:var(--dim)">Ref 20–25%</small></span>
          ${rangeBarHtml(ev.remPct, 0, 40, 20, 25, ev.remStatus)}
          <strong style="text-align:right">${ev.remPct.toFixed(0)}% (${Math.round(day.sleep_rem_minutes)}m)</strong>
          ${statusChipHtml(ev.remStatus)}
        </div>
        <div class="sleep-metric-row">
          <span>Light Sleep<br><small style="color:var(--dim)">Ref 45–60%</small></span>
          ${rangeBarHtml(ev.lightPct, 20, 80, 45, 60, ev.lightStatus)}
          <strong style="text-align:right">${ev.lightPct.toFixed(0)}% (${Math.round(day.sleep_light_minutes)}m)</strong>
          ${statusChipHtml(ev.lightStatus)}
        </div>
        <div class="sleep-metric-row">
          <span>Awakenings<br><small style="color:var(--dim)">Ref 0–1x</small></span>
          ${rangeBarHtml(day.sleep_awake_count || 0, 0, 5, 0, 1, ev.awakeStatus)}
          <strong style="text-align:right">${day.sleep_awake_count || 0}x (${Math.round(day.sleep_awake_minutes || 0)}m)</strong>
          ${statusChipHtml(ev.awakeStatus)}
        </div>
      </div>
    </section>
  ` : `
    <section class="card">
      <div class="card-kicker">
        <span>Sleep Summary & Regularity</span>
        <div style="display:flex;align-items:center;gap:6px;flex-wrap:wrap;">
          ${overrideBadge}
          <span class="pill">${day.date}</span>
          <button type="button" id="editSleepBtn" style="padding:4px 10px;font-size:0.74rem;border-radius:8px;">Edit Sleep</button>
        </div>
      </div>
      <div style="color:var(--muted);font-size:0.85rem;">No sleep recorded by watch for ${day.date}. Use Edit Sleep to log a manual override.</div>
      ${overrideFormHtml}
    </section>
  `;

  root.innerHTML = `
    ${evalSection}
    <section class="card" style="margin-top:18px;">
      <div class="card-kicker">
        <span>Sleep Timeline (${day.date}) ${infoTip('Shows when you transitioned between Awake, REM, Light, and Deep sleep from bedtime to wake-up.')}</span>
        <span class="pill">${fmtClockVN(day.sleep_bedtime)} → ${fmtClockVN(day.sleep_wakeup)}</span>
      </div>
      <div class="hypnogram-wrap">${renderHypnogramSvg(day)}</div>
      <div class="sleep-legend">
        <span><i class="sleep-swatch" style="background:#a855f7;"></i>Deep ${deepPct}% (${Math.round(day.sleep_deep_minutes || 0)}m)</span>
        <span><i class="sleep-swatch" style="background:#6366f1;"></i>Light ${lightPct}% (${Math.round(day.sleep_light_minutes || 0)}m)</span>
        <span><i class="sleep-swatch" style="background:#38bdf8;"></i>REM ${remPct}% (${Math.round(day.sleep_rem_minutes || 0)}m)</span>
        <span><i class="sleep-swatch" style="background:#f59e0b;"></i>Awake (${Math.round(day.sleep_awake_minutes || 0)}m)</span>
        ${day.sleep_is_override ? `<span><i class="sleep-swatch" style="background:rgba(148,163,184,0.35);border:1px dashed #94a3b8;"></i>Manual / Unmeasured</span>` : ''}
      </div>
      ${renderNapTimelineSvg(day)}
    </section>
  `;

  const editBtn = document.getElementById('editSleepBtn');
  const ovForm = document.getElementById('sleepOverrideForm');
  if (editBtn && ovForm) {
    editBtn.addEventListener('click', () => {
      const open = ovForm.style.display === 'none';
      ovForm.style.display = open ? 'block' : 'none';
    });
    const syncNapMin = () => {
      const ns = vnDateTimeToTs(day.date, document.getElementById('ovNapStart').value);
      const ne = vnDateTimeToTs(day.date, document.getElementById('ovNapEnd').value);
      if (ns && ne && ne > ns) {
        document.getElementById('ovNap').value = String(Math.round((ne - ns) / 60));
      }
    };
    document.getElementById('ovNapStart')?.addEventListener('change', syncNapMin);
    document.getElementById('ovNapEnd')?.addEventListener('change', syncNapMin);

    ovForm.addEventListener('submit', async (e) => {
      e.preventDefault();
      const errEl = document.getElementById('sleepOverrideErr');
      const saveBtn = document.getElementById('saveSleepOverrideBtn');
      errEl.textContent = '';
      const bedtimeTs = vnDatetimeLocalToTs(document.getElementById('ovBedtime').value);
      const wakeupTs = vnDatetimeLocalToTs(document.getElementById('ovWakeup').value);
      const awakeMin = Number(document.getElementById('ovAwake').value || 0);
      const napStartStr = document.getElementById('ovNapStart').value;
      const napEndStr = document.getElementById('ovNapEnd').value;
      const napStartTs = napStartStr ? vnDateTimeToTs(day.date, napStartStr) : null;
      const napEndTs = napEndStr ? vnDateTimeToTs(day.date, napEndStr) : null;
      let napVal = Number(document.getElementById('ovNap').value || 0);
      if ((napStartTs && !napEndTs) || (!napStartTs && napEndTs)) {
        errEl.textContent = 'Please set both Nap Start and Nap End (or leave both empty).';
        return;
      }
      if (napStartTs && napEndTs) {
        if (napEndTs <= napStartTs) {
          errEl.textContent = 'Nap End must be after Nap Start.';
          return;
        }
        napVal = Math.round((napEndTs - napStartTs) / 60);
      }
      if (!bedtimeTs || !wakeupTs || wakeupTs <= bedtimeTs) {
        errEl.textContent = 'Wake-up time must be after bedtime.';
        return;
      }
      saveBtn.disabled = true;
      try {
        const res = await fetch('/api/sleep/overrides', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            date: day.date,
            bedtime_ts: bedtimeTs,
            wakeup_ts: wakeupTs,
            awake_minutes: awakeMin,
            nap_minutes: napVal,
            nap_start_ts: napStartTs,
            nap_end_ts: napEndTs,
            notes: '',
          }),
        });
        const body = await res.json();
        if (!res.ok) {
          errEl.textContent = body.error || 'Failed to save override.';
          return;
        }
        await loadDashboard(day.date);
      } catch (err) {
        errEl.textContent = String(err);
      } finally {
        saveBtn.disabled = false;
      }
    });
  }
  const resetBtn = document.getElementById('resetSleepOverrideBtn');
  if (resetBtn) {
    resetBtn.addEventListener('click', async () => {
      resetBtn.disabled = true;
      try {
        await fetch(`/api/sleep/overrides/${encodeURIComponent(day.date)}`, { method: 'DELETE' });
        await loadDashboard(day.date);
      } finally {
        resetBtn.disabled = false;
      }
    });
  }

  const labels = history.map(d => d.date.slice(5));
  const deepHrs = history.map(d => +(d.sleep_deep_minutes / 60).toFixed(2));
  const remHrs = history.map(d => +(d.sleep_rem_minutes / 60).toFixed(2));
  const lightHrs = history.map(d => +(d.sleep_light_minutes / 60).toFixed(2));
  const napCreditHrs = history.map(d => +(((d.sleep_nap_minutes || 0) * 0.8) / 60).toFixed(2));

  if (sleepHistoryChart) sleepHistoryChart.destroy();
  sleepHistoryChart = new Chart(document.getElementById('sleepHistoryChart'), {
    type: 'bar',
    data: {
      labels,
      datasets: [
        { label: 'Deep (h)', data: deepHrs, backgroundColor: '#a855f7', borderRadius: 3 },
        { label: 'REM (h)', data: remHrs, backgroundColor: '#38bdf8', borderRadius: 3 },
        { label: 'Light (h)', data: lightHrs, backgroundColor: '#6366f1', borderRadius: 3 },
        {
          label: 'Nap 0.8× (h)',
          data: napCreditHrs,
          backgroundColor: 'rgba(56, 189, 248, 0.35)',
          borderColor: '#38bdf8',
          borderWidth: 1,
          borderRadius: 3,
        },
        {
          label: '7h Target',
          type: 'line',
          data: labels.map(() => 7),
          borderColor: 'rgba(16, 185, 129, 0.7)',
          borderDash: [5, 5],
          borderWidth: 1.5,
          pointRadius: 0,
          fill: false,
        },
      ],
    },
    options: {
      responsive: true,
      maintainAspectRatio: false,
      scales: {
        x: { stacked: true, ticks: { color: '#94a3b8', font: { size: 11 } }, grid: { display: false } },
        y: {
          stacked: true,
          ticks: { color: '#94a3b8', font: { size: 11 }, callback: v => `${v}h` },
          grid: { color: 'rgba(255,255,255,0.05)' },
        },
      },
      plugins: {
        legend: { labels: { color: '#94a3b8', font: { size: 11 } } },
      },
    },
  });
}
