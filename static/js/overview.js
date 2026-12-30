const READINESS_META = {
  Green: { label: 'Ready to Push', color: '#10b981', pct: 88 },
  Yellow: { label: 'Moderate Load', color: '#f59e0b', pct: 58 },
  Red: { label: 'Prioritize Recovery', color: '#ef4444', pct: 26 },
  CollectingBaseline: { label: 'Collecting Baseline', color: '#64748b', pct: 18 },
};

const TIER_LIST = [
  { key: 'Sedentary', label: '<5k' },
  { key: 'LowActive', label: '5k–7.5k' },
  { key: 'SomewhatActive', label: '7.5k–10k' },
  { key: 'Active', label: '10k–12.5k' },
  { key: 'HighlyActive', label: '12.5k+' },
];

function renderMain(s, p, data) {
  const root = document.getElementById('appRoot');
  if (!s) {
    root.innerHTML = `
      <div class="card empty-state" style="margin-bottom:18px;">
        <h2 style="font-family:'Space Grotesk',sans-serif;color:var(--text);margin-bottom:8px;">No Telemetry Data Yet</h2>
        <p>Click <b>Sync HCGateway</b> above to pull your Mi Fitness / Health Connect records.</p>
      </div>
    `;
    return;
  }

  const esc = (v) => String(v ?? '').replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
  const mf = data.multi_flag;
  const effStatus = mf ? mf.status : s.readiness_status;
  const rMeta = READINESS_META[effStatus] || READINESS_META.CollectingBaseline;
  const effStrainScore = s.combined_strain_score != null ? s.combined_strain_score : s.strain_score;
  const effStrainLevel = s.combined_strain_level || s.strain_level;
  const strainColor = effStrainScore >= 80 ? '#ef4444' : effStrainScore >= 60 ? '#f59e0b' : effStrainScore >= 30 ? '#06b6d4' : '#10b981';

  const sevColor = (sev) => sev === 'critical' ? '#ef4444' : sev === 'warning' ? '#f59e0b' : sev === 'advisory' ? '#38bdf8' : '#10b981';
  const flagsHtml = (mf && mf.flags && mf.flags.length)
    ? mf.flags.map(f => `
        <li style="display:flex;align-items:center;justify-content:space-between;gap:8px;padding:4px 0;border-bottom:1px solid rgba(255,255,255,0.04);">
          <span style="display:flex;align-items:center;gap:6px;">
            <span style="width:8px;height:8px;border-radius:50%;background:${sevColor(f.severity)};display:inline-block;flex-shrink:0;"></span>
            <strong style="color:var(--text);font-size:0.78rem;">${esc(f.label)}</strong>
            ${infoTip(f.detail + ' — Source: ' + f.citation)}
          </span>
          <span class="mono" style="font-size:0.76rem;color:${sevColor(f.severity)};">${esc(f.value_summary)}</span>
        </li>
      `).join('')
    : s.readiness_reasons.map(r => `<li>${r}</li>`).join('');
  const calBadge = (mf && mf.calibration && mf.calibration.is_calibrating)
    ? `<span class="pill" style="color:#fbbf24;border-color:rgba(251,191,36,0.35);">Calibrating (${mf.calibration.days_collected}/${mf.calibration.target_days}d)</span>`
    : `<span class="pill" style="color:#10b981;border-color:rgba(16,185,129,0.35);">Zero-Weight Multi-Flag</span>`;
  const tc = data.today_checkin;
  const todayIso = s.date || new Date().toISOString().slice(0, 10);
  const checkinSummary = tc && tc.date === todayIso
    ? `Logged today • F:${tc.fatigue} S:${tc.soreness} Q:${tc.sleep_quality} St:${tc.stress}${tc.energy_intake_kcal ? ' • EI ' + Math.round(tc.energy_intake_kcal) + ' kcal' : ''}`
    : '30-second Hooper check-in (1 = Best, 7 = Worst)';
  const tierHtml = TIER_LIST.map(t =>
    `<div class="tier-seg ${s.step_tier === t.key ? 'active' : ''}">${t.label}</div>`
  ).join('');

  const restZoneHours = ((s.hr_zones.z0_below_50 || 0) / 60).toFixed(1);
  const zones = [
    { name: 'Z1 50-60', val: s.hr_zones.z1_50_60, color: '#38bdf8' },
    { name: 'Z2 60-70', val: s.hr_zones.z2_60_70, color: '#10b981' },
    { name: 'Z3 70-80', val: s.hr_zones.z3_70_80, color: '#f59e0b' },
    { name: 'Z4 80-90', val: s.hr_zones.z4_80_90, color: '#f97316' },
    { name: 'Z5 90%+', val: s.hr_zones.z5_90_plus, color: '#ef4444' },
  ];
  const totalActiveZoneMin = zones.reduce((acc, z) => acc + z.val, 0);
  const totalZoneMin = Math.max(0.01, totalActiveZoneMin);
  const zoneBarHtml = totalActiveZoneMin > 0
    ? zones
        .filter(z => z.val > 0)
        .map(z => `<div style="width:${(z.val / totalZoneMin * 100).toFixed(2)}%;background:${z.color}"></div>`)
        .join('')
    : `<div style="width:100%;background:rgba(255,255,255,0.06);"></div>`;
  const zoneRowsHtml = zones.map(z => `
    <div class="zone-row">
      <span class="zone-name">${z.name}</span>
      <div class="zone-mini-track">
        <div class="zone-mini-fill" style="width:${Math.min(100, z.val / totalZoneMin * 100).toFixed(1)}%;background:${z.color}"></div>
      </div>
      <span class="zone-min">${z.val.toFixed(1)}m</span>
    </div>
  `).join('');

  const strainLabel = fmtStrainLevel(effStrainLevel);
  const stepTierLabel = s.is_partial_day ? 'In Progress' : fmtStepTier(s.step_tier);
  const slTotal = s.sleep_minutes || 0;
  const slDeepPct = slTotal > 0 ? Math.round((s.sleep_deep_minutes / slTotal) * 100) : 0;
  const slLightPct = slTotal > 0 ? Math.round((s.sleep_light_minutes / slTotal) * 100) : 0;
  const slRemPct = slTotal > 0 ? Math.round((s.sleep_rem_minutes / slTotal) * 100) : 0;

  root.innerHTML = `
    <section class="card" style="margin-bottom:18px;">
      <div class="card-kicker" style="margin-bottom:0;">
        <span>Morning Check-in (Hooper Index) ${infoTip('Four independent 1–7 subscales (1 = best/fresh, 7 = worst/exhausted) tracked against your personal 14–30 day baseline. More sensitive than single objective sensors (Saw et al., 2016 BJSM).')}</span>
        <div style="display:flex;gap:8px;align-items:center;">
          <span style="font-size:0.78rem;color:var(--muted);">${esc(checkinSummary)}</span>
          <button type="button" id="toggleCheckinBtn" style="min-height:36px;">${tc && tc.date === todayIso ? 'Edit Check-in' : '+ Log Morning Check-in'}</button>
        </div>
      </div>
      <form id="checkinForm" style="display:${tc && tc.date === todayIso ? 'none' : 'block'};margin-top:14px;padding-top:12px;border-top:1px solid var(--border);">
        <div class="form-grid" style="grid-template-columns:repeat(auto-fit,minmax(145px,1fr));">
          <div class="form-row"><label>Fatigue (1=Fresh, 7=Exhausted)</label><input type="number" min="1" max="7" id="ckFatigue" value="${tc ? tc.fatigue : 2}" required /></div>
          <div class="form-row"><label>Soreness / DOMS (1–7)</label><input type="number" min="1" max="7" id="ckSoreness" value="${tc ? tc.soreness : 2}" required /></div>
          <div class="form-row"><label>Sleep Quality (1=Great, 7=Poor)</label><input type="number" min="1" max="7" id="ckSleepQ" value="${tc ? tc.sleep_quality : 2}" required /></div>
          <div class="form-row"><label>Life/Work Stress (1–7)</label><input type="number" min="1" max="7" id="ckStress" value="${tc ? tc.stress : 2}" required /></div>
          <div class="form-row"><label>Prior Session RPE (1–10)</label><input type="number" min="1" max="10" id="ckRpe" placeholder="Optional" value="${tc && tc.session_rpe != null ? tc.session_rpe : ''}" /></div>
          <div class="form-row"><label>Energy Intake (kcal)</label><input type="number" min="0" max="15000" step="50" id="ckEi" placeholder="Optional (for EA)" value="${tc && tc.energy_intake_kcal != null ? tc.energy_intake_kcal : ''}" /></div>
          <div class="form-row">
            <label>Diet Status</label>
            <select id="ckDiet">
              <option value="">Optional</option>
              <option value="deficit" ${tc && tc.diet_status === 'deficit' ? 'selected' : ''}>Deficit (Cutting)</option>
              <option value="maintenance" ${tc && tc.diet_status === 'maintenance' ? 'selected' : ''}>Maintenance</option>
              <option value="surplus" ${tc && tc.diet_status === 'surplus' ? 'selected' : ''}>Surplus</option>
            </select>
          </div>
          <div class="form-row" style="justify-content:flex-end;">
            <button type="submit" class="primary" id="ckSaveBtn" style="min-height:44px;">Save Check-in</button>
          </div>
        </div>
        <div id="ckStatus" style="font-size:0.78rem;color:var(--muted);margin-top:6px;"></div>
      </form>
    </section>

    <section class="hero-grid">
      <div class="card">
        <div class="card-kicker">
          <span>Readiness &amp; Recovery ${infoTip('Zero-Weight Multi-Flag Traffic Light: Green = 0 flags, Yellow = 1 flag or chronic advisory, Red = 2+ independent daily domains or 2+ extreme Hooper subscales (>=6/7).')}</span>
          ${calBadge}
        </div>
        <div class="hero-body">
          ${ringSvg(rMeta.pct, rMeta.color, effStatus, 'Multi-Flag')}
          <div class="hero-details">
            <div class="hero-title" style="color:${rMeta.color}">${rMeta.label}</div>
            <ul class="reason-list" style="list-style:none;padding:0;margin:8px 0 0;">${flagsHtml}</ul>
          </div>
        </div>
      </div>

      <div class="card">
        <div class="card-kicker">
          <span>Total Strain (Cardio + Muscular) ${infoTip('Blends Banister TRIMP Cardio Strain (from heart rate above rest) with Muscular Load (from completed hard sets, RIR/proximity to failure, systemic muscle factor, and relative load) on the same 0–100 logarithmic scale. Identical to Cardio Strain on non-lifting days.')}</span>
          <span class="pill">Active Total: ${s.active_kcal.toFixed(0)} kcal</span>
        </div>
        <div class="hero-body">
          ${ringSvg(effStrainScore, strainColor, effStrainScore.toFixed(1), strainLabel)}
          <div class="hero-details" style="flex:1;">
            <div class="hero-title">${strainLabel} Load</div>
            <div class="mini-stats" style="grid-template-columns:repeat(auto-fit,minmax(112px,1fr));">
              <div class="mini-box">
                <div class="mini-label">Cardio Strain</div>
                <div class="mini-val" style="color:#38bdf8;">${s.strain_score.toFixed(1)}</div>
              </div>
              <div class="mini-box">
                <div class="mini-label">Muscular Load</div>
                <div class="mini-val" style="color:#f59e0b;">${(s.muscular_load || 0).toFixed(1)}</div>
              </div>
              <div class="mini-box">
                <div class="mini-label">Strength Volume</div>
                <div class="mini-val">${s.strength_tonnage_kg >= 1000 ? (s.strength_tonnage_kg / 1000).toFixed(1) + 't' : Math.round(s.strength_tonnage_kg || 0) + ' kg'} <span style="font-size:0.7rem;color:var(--muted)">(${s.strength_sets || 0} sets)</span></div>
              </div>
              <div class="mini-box">
                <div class="mini-label">Workout Burn (EAT)</div>
                <div class="mini-val" style="color:#38bdf8;">${Math.round(data.workout_kcal_today || 0)} <span style="font-size:0.7rem;color:var(--muted)">kcal</span></div>
              </div>
              <div class="mini-box">
                <div class="mini-label">Daily Move (NEAT)</div>
                <div class="mini-val">${Math.max(0, Math.round(s.active_kcal - (data.workout_kcal_today || 0)))} <span style="font-size:0.7rem;color:var(--muted)">kcal</span></div>
              </div>
              <div class="mini-box">
                <div class="mini-label">EWMA 7d / 28d</div>
                <div class="mini-val">${mf ? mf.ewma_7d.toFixed(0) : '--'} <span style="font-size:0.7rem;color:var(--muted)">/ ${mf ? mf.ewma_28d.toFixed(0) : '--'}</span></div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </section>

    <section class="metrics-grid">
      <div class="card">
        <div class="card-kicker">
          <span>Daily Steps ${infoTip('Total steps walked today, deduplicated between your band and phone.')}</span>
          <span class="pill">${stepTierLabel}</span>
        </div>
        <div class="big-num">${s.total_steps.toLocaleString()}<span class="big-unit">steps</span></div>
        <div class="progress-track">
          <div class="progress-fill" style="width:${Math.min(100, s.step_goal_pct).toFixed(1)}%"></div>
        </div>
        <div style="display:flex;justify-content:space-between;font-size:0.78rem;color:var(--muted);">
          <span>${s.step_goal_pct.toFixed(1)}% of ${p.daily_step_goal.toLocaleString()} goal</span>
        </div>
        <div class="tier-strip">${tierHtml}</div>
      </div>

      <div class="card">
        <div class="card-kicker">
          <span>Heart Rate ${infoTip('Time-weighted average heart rate for the day, along with your resting heart rate (measured during sleep) and daily min/max.')}</span>
        </div>
        <div class="big-num">${s.hr_avg ? s.hr_avg.toFixed(1) : '--'}<span class="big-unit">bpm avg</span></div>
        <div class="mini-stats" style="margin-top:18px;">
          <div class="mini-box">
            <div class="mini-label">Resting</div>
            <div class="mini-val" style="color:var(--green)">${s.hr_resting ? s.hr_resting.toFixed(1) : '--'}</div>
          </div>
          <div class="mini-box">
            <div class="mini-label">Min</div>
            <div class="mini-val">${s.hr_min ?? '--'}</div>
          </div>
          <div class="mini-box">
            <div class="mini-label">Max</div>
            <div class="mini-val" style="color:var(--red)">${s.hr_max ?? '--'}</div>
          </div>
        </div>
      </div>

      <div class="card">
        <div class="card-kicker">
          <span>Active HR Zones (Z1–Z5) ${infoTip('Active heart-rate zones above 50% HRmax. Sedentary/sleep time (Z0) is separated into the badge so desk time does not drown out your workout zones.')}</span>
          <span class="pill">Rest (Z0): ${restZoneHours}h • Active: ${totalActiveZoneMin.toFixed(0)}m</span>
        </div>
        <div class="zone-bar">${zoneBarHtml}</div>
        ${zoneRowsHtml}
      </div>
    </section>

    <section class="metrics-grid metrics-grid-sleep">
      <div class="card">
        <div class="card-kicker">
          <span>Sleep ${infoTip('Shows your total sleep duration, stage breakdown, and exact timeline of Deep, Light, REM, and Awake periods through the night.')}</span>
          <span class="pill">${s.sleep_bedtime ? `${fmtClockVN(s.sleep_bedtime)} → ${fmtClockVN(s.sleep_wakeup)}` : 'No Data'}</span>
        </div>
        <div style="display:flex;align-items:baseline;justify-content:space-between;flex-wrap:wrap;gap:12px;">
          <div class="big-num">${slTotal > 0 ? fmtHM(slTotal) : '--'}</div>
          <div style="display:flex;gap:14px;font-size:0.8rem;color:var(--muted);">
            <span><b style="color:#a855f7;">Deep</b> ${Math.round(s.sleep_deep_minutes || 0)}m (${slDeepPct}%)</span>
            <span><b style="color:#818cf8;">Light</b> ${Math.round(s.sleep_light_minutes || 0)}m (${slLightPct}%)</span>
            <span><b style="color:#38bdf8;">REM</b> ${Math.round(s.sleep_rem_minutes || 0)}m (${slRemPct}%)</span>
            <span><b style="color:#f59e0b;">Awake</b> ${Math.round(s.sleep_awake_minutes || 0)}m</span>
          </div>
        </div>
        <div class="hypnogram-wrap" style="margin-top:12px;">${renderHypnogramSvg(s)}</div>
      </div>

      <div class="card">
        <div class="card-kicker">
          <span>Blood Oxygen (SpO2) ${infoTip('Percentage of oxygen carried by your red blood cells. Normal healthy values are 95%–100%.')}</span>
          ${s.spo2_avg ? statusChipHtml(s.spo2_avg >= 95 ? 'Normal' : 'Low') : ''}
        </div>
        <div class="big-num">${s.spo2_avg ? s.spo2_avg.toFixed(1) : '--'}<span class="big-unit">% avg</span></div>
        <div style="font-size:0.82rem;color:var(--muted);margin-top:12px;">
          Min SpO2: <b style="color:var(--text)">${s.spo2_min ? s.spo2_min.toFixed(0) + '%' : '--'}</b>
        </div>
      </div>

      <div class="card">
        <div class="card-kicker">
          <span>Stress Index ${infoTip('Estimates physiological stress (0–100) from heart-rate variability patterns recorded by your band.')}</span>
        </div>
        <div class="big-num">${s.stress_avg ? s.stress_avg.toFixed(0) : '--'}<span class="big-unit">avg</span></div>
        <div style="font-size:0.82rem;color:var(--muted);margin-top:12px;">
          Status: <b style="color:var(--text)">${!s.stress_avg ? '--' : s.stress_avg < 30 ? 'Relaxed' : s.stress_avg < 60 ? 'Normal' : 'Elevated'}</b>
        </div>
      </div>
    </section>
  `;

  window.__lastDash = data;
  const tBtn = document.getElementById('toggleCheckinBtn');
  const ckForm = document.getElementById('checkinForm');
  if (tBtn && ckForm) {
    tBtn.addEventListener('click', () => {
      ckForm.style.display = ckForm.style.display === 'none' ? 'block' : 'none';
    });
    ckForm.addEventListener('submit', async (ev) => {
      ev.preventDefault();
      const st = document.getElementById('ckStatus');
      const rpeRaw = document.getElementById('ckRpe').value.trim();
      const eiRaw = document.getElementById('ckEi').value.trim();
      const dietRaw = document.getElementById('ckDiet').value.trim();
      const payload = {
        date: todayIso,
        fatigue: parseInt(document.getElementById('ckFatigue').value, 10),
        soreness: parseInt(document.getElementById('ckSoreness').value, 10),
        sleep_quality: parseInt(document.getElementById('ckSleepQ').value, 10),
        stress: parseInt(document.getElementById('ckStress').value, 10),
        session_rpe: rpeRaw ? parseInt(rpeRaw, 10) : null,
        session_duration_min: null,
        energy_intake_kcal: eiRaw ? parseFloat(eiRaw) : null,
        diet_status: dietRaw || null,
        hrv_rmssd: null,
      };
      st.textContent = 'Saving check-in...';
      const res = await fetch('/api/checkins', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(payload),
      });
      if (!res.ok) {
        const err = await res.json().catch(() => ({}));
        st.textContent = 'Error: ' + (err.error || res.status);
        st.style.color = '#ef4444';
        return;
      }
      st.textContent = 'Saved! Updating readiness...';
      st.style.color = '#10b981';
      await loadDashboard(todayIso);
    });
  }
}

function renderCharts(trend) {
  const labels = trend.map(t => t.date.slice(5));
  const commonScales = {
    x: { grid: { display: false }, ticks: { color: '#8b95a7', font: { family: 'JetBrains Mono', size: 11 } } },
    y: {
      grid: { color: 'rgba(255,255,255,0.05)' },
      ticks: {
        color: '#8b95a7',
        font: { family: 'JetBrains Mono', size: 11 },
        callback: v => (v >= 1000 ? (v / 1000).toFixed(v % 1000 === 0 ? 0 : 1) + 'k' : v),
      },
    },
  };

  const stepGoal = currentProfile?.daily_step_goal || 8000;
  if (stepsChart) stepsChart.destroy();
  stepsChart = new Chart(document.getElementById('stepsChart'), {
    type: 'bar',
    data: {
      labels,
      datasets: [
        {
          label: 'Steps',
          data: trend.map(t => t.total_steps),
          backgroundColor: trend.map(t => t.total_steps >= stepGoal ? 'rgba(16, 185, 129, 0.82)' : 'rgba(6, 182, 212, 0.72)'),
          borderRadius: 6,
          maxBarThickness: 36,
        },
        {
          label: `Goal (${stepGoal.toLocaleString()})`,
          type: 'line',
          data: labels.map(() => stepGoal),
          borderColor: 'rgba(245, 158, 11, 0.75)',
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
      plugins: { legend: { labels: { color: '#cbd5e1', font: { size: 11 } } } },
      scales: commonScales,
    },
  });

  const rhrVals = trend.map(t => t.hr_resting).filter(v => v != null && v > 0);
  const rhrMin = rhrVals.length ? Math.floor(Math.min(...rhrVals) - 4) : 45;
  const rhrMax = rhrVals.length ? Math.ceil(Math.max(...rhrVals) + 4) : 80;
  if (strainChart) strainChart.destroy();
  strainChart = new Chart(document.getElementById('strainChart'), {
    type: 'line',
    data: {
      labels,
      datasets: [
        {
          label: 'Strain (0–100)',
          data: trend.map(t => t.strain_score),
          borderColor: '#06b6d4',
          backgroundColor: 'rgba(6, 182, 212, 0.14)',
          fill: true,
          tension: 0.35,
          pointRadius: 4,
          yAxisID: 'y',
        },
        {
          label: 'EWMA 7d (Acute)',
          data: (window.__lastDash && window.__lastDash.ewma_7d_series) || [],
          borderColor: '#f59e0b',
          borderDash: [5, 3],
          tension: 0.3,
          pointRadius: 2,
          yAxisID: 'y',
        },
        {
          label: 'EWMA 28d (Chronic)',
          data: (window.__lastDash && window.__lastDash.ewma_28d_series) || [],
          borderColor: '#a855f7',
          tension: 0.3,
          pointRadius: 2,
          yAxisID: 'y',
        },
        {
          label: 'Resting HR (bpm)',
          data: trend.map(t => t.hr_resting),
          borderColor: '#10b981',
          borderDash: [4, 3],
          tension: 0.35,
          pointRadius: 4,
          yAxisID: 'y1',
        },
      ],
    },
    options: {
      responsive: true,
      maintainAspectRatio: false,
      layout: { padding: { right: 12 } },
      plugins: { legend: { labels: { color: '#cbd5e1', font: { size: 11 } } } },
      scales: {
        x: commonScales.x,
        y: {
          position: 'left',
          min: 0,
          max: 100,
          grid: { color: 'rgba(255,255,255,0.05)' },
          ticks: { color: '#94a3b8', font: { family: 'JetBrains Mono', size: 11 } },
        },
        y1: {
          position: 'right',
          min: rhrMin,
          max: rhrMax,
          grid: { display: false },
          title: { display: true, text: 'bpm', color: '#10b981', font: { family: 'JetBrains Mono', size: 10 } },
          ticks: { color: '#10b981', font: { family: 'JetBrains Mono', size: 11 } },
        },
      },
    },
  });
}
