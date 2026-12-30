/* ── Module 1: Strength & Resistance Training ── */
const STR_MUSCLES = [
  { key: 'chest', label: 'Chest' },
  { key: 'lats', label: 'Lats' },
  { key: 'upper_back', label: 'Upper Back' },
  { key: 'traps', label: 'Traps' },
  { key: 'lower_back', label: 'Lower Back' },
  { key: 'front_delts', label: 'Front Delts' },
  { key: 'side_delts', label: 'Side Delts' },
  { key: 'rear_delts', label: 'Rear Delts' },
  { key: 'biceps', label: 'Biceps' },
  { key: 'triceps', label: 'Triceps' },
  { key: 'forearms', label: 'Forearms' },
  { key: 'abs', label: 'Abs' },
  { key: 'quads', label: 'Quads' },
  { key: 'hamstrings', label: 'Hamstrings' },
  { key: 'glutes', label: 'Glutes' },
  { key: 'calves', label: 'Calves' },
];
const STR_MUSCLE_LABELS = Object.fromEntries(STR_MUSCLES.map(m => [m.key, m.label]));
const STR_ZONE_COLORS = {
  untrained: '#1e293b',
  below_mev: '#0ea5e9',
  mev_to_mav: '#06b6d4',
  optimal_mav: '#10b981',
  high_approaching_mrv: '#f59e0b',
  above_mrv: '#ef4444',
};
const STR_EQUIPMENTS = ['all', 'barbell', 'dumbbell', 'machine', 'cable', 'bodyweight', 'kettlebell', 'band', 'other'];

const SVG_SIL_BODY = 'M 97.5,63.5 C 96.8,70.5 95.8,74.8 93.2,78 C 84.2,83 72.5,87.2 64,91.5 C 53.2,95.5 45.8,104.2 44.8,118.2 C 44.2,128.5 42.2,142 39.8,155.5 C 37.8,166.5 35.8,173 34.4,179 C 30.6,188.5 27.2,201 25.4,216.5 C 24,227 23.2,236 22.8,243 C 19.2,248 16.2,254.2 15.8,260.8 C 15.6,265.2 17,269.2 18.8,269.5 C 20.2,269.8 20.6,266.2 21,263.8 C 21.2,269 21.8,274.8 23.6,275.4 C 25.2,275.8 26.2,271.5 26.6,267.8 C 26.8,271.2 27.4,274.5 29,274.5 C 30.6,274.5 31.6,268.5 31.8,261.5 C 33.4,263.2 36.2,262.4 37.2,259.2 C 38.2,256.2 36.4,251.8 34.8,247.5 C 33.8,244.8 33.4,242 33.5,239.8 C 35,230.5 37.8,219 41,206.5 C 44.2,194.2 46.8,185 48.5,177.2 C 53.2,165.8 58.6,152.5 62.2,139.8 C 63.8,134 65.8,132.2 67,135.8 C 68.8,147.8 72,164 75.2,180.5 C 77.2,190 76.5,198 73.2,207.2 C 69.2,219.5 66.2,235 66,253 C 65.8,272 68.5,295 73.5,316 C 76,326.5 76.8,334.5 76.2,343 C 73.2,358 72.5,374 75.5,390 C 78.8,406 81,418 80.8,425 C 77,431.5 71.6,437.5 71.8,442 C 72.2,446.2 79.8,446.8 87,446.2 C 92.5,445.8 96.5,443.8 96.8,440 C 96.8,434.5 94,429 93.8,422.5 C 94.2,412 97,398 99,384 C 100.8,370 99.8,356 97.6,343.5 C 95.8,334.5 96.6,324.5 99,314 C 102.6,298 105.8,275.5 107.8,255 C 108.4,249.5 109.2,248.5 110,248.5 C 110.8,248.5 111.6,249.5 112.2,255 C 114.2,275.5 117.4,298 121,314 C 123.4,324.5 124.2,334.5 122.4,343.5 C 120.2,356 119.2,370 121,384 C 123,398 125.8,412 126.2,422.5 C 126,429 123.2,434.5 123.2,440 C 123.5,443.8 127.5,445.8 133,446.2 C 140.2,446.8 147.8,446.2 148.2,442 C 148.4,437.5 143,431.5 139.2,425 C 139,418 141.2,406 144.5,390 C 147.5,374 146.8,358 143.8,343 C 143.2,334.5 144,326.5 146.5,316 C 151.5,295 154.2,272 154,253 C 153.8,235 150.8,219.5 146.8,207.2 C 143.5,198 142.8,190 144.8,180.5 C 148,164 151.2,147.8 153,135.8 C 154.2,132.2 156.2,134 157.8,139.8 C 161.4,152.5 166.8,165.8 171.5,177.2 C 173.2,185 175.8,194.2 179,206.5 C 182.2,219 185,230.5 186.5,239.8 C 186.6,242 186.2,244.8 185.2,247.5 C 183.6,251.8 181.8,256.2 182.8,259.2 C 183.8,262.4 186.6,263.2 188.2,261.5 C 188.4,268.5 189.4,274.5 191,274.5 C 192.6,274.5 193.2,271.2 193.4,267.8 C 193.8,271.5 194.8,275.8 196.4,275.4 C 198.2,274.8 198.8,269 199,263.8 C 199.4,266.2 199.8,269.8 201.2,269.5 C 203,269.2 204.4,265.2 204.2,260.8 C 203.8,254.2 200.8,248 197.2,243 C 196.8,236 196,227 194.6,216.5 C 192.8,201 189.4,188.5 185.6,179 C 184.2,173 182.2,166.5 180.2,155.5 C 177.8,142 175.8,128.5 175.2,118.2 C 174.2,104.2 166.8,95.5 156,91.5 C 147.5,87.2 135.8,83 126.8,78 C 124.2,74.8 123.2,70.5 122.5,63.5 Z';

function buildAnteriorSvg(sizeClass) {
  return `<svg class="muscle-svg ${sizeClass}" data-view="anterior" viewBox="0 0 220 460" role="img" aria-label="Anterior muscle map" xmlns="http://www.w3.org/2000/svg">
    <g class="body-base" pointer-events="none">
      <path class="sil-body" d="${SVG_SIL_BODY}"/>
      <path class="sil-ear" d="M 91.6,35.2 C 88.6,35.0 87.4,39.2 88.6,44.0 C 89.4,47.0 91.2,47.8 92.4,46.0"/>
      <path class="sil-ear" d="M 128.4,35.2 C 131.4,35 132.6,39.2 131.4,44 C 130.6,47 128.8,47.8 127.6,46"/>
      <path class="sil-head" d="M 110,13 C 122.0,13 129.0,21.5 129.0,34.5 C 129.0,42.5 127.4,49.0 125.0,54.8 C 122.6,60.8 117.2,66.8 110,66.8 C 102.8,66.8 97.4,60.8 95.0,54.8 C 92.6,49.0 91.0,42.5 91.0,34.5 C 91.0,21.5 98.0,13 110,13 Z"/>
    </g>
    <g class="anatomy-details" pointer-events="none">
      <path class="anat-line" d="M 103.0,67.5 C 102.2,74.8 102.0,81.5 105.5,87.5"/>
      <path class="anat-line" d="M 117,67.5 C 117.8,74.8 118,81.5 114.5,87.5"/>
      <path class="anat-line" d="M 104.2,90.5 C 92.0,89.8 79.8,90.5 69.2,93.2"/>
      <path class="anat-line" d="M 115.8,90.5 C 128,89.8 140.2,90.5 150.8,93.2"/>
      <path class="anat-line" d="M 110,92.5 L 110,133.5"/>
      <path class="anat-patella" d="M 83.6,326.8 C 82.8,331.5 84.2,337.2 87.8,338.5 C 91.4,337.2 92.6,331.5 91.4,326.8 C 89.2,324.8 86.0,324.8 83.6,326.8 Z"/>
      <path class="anat-patella" d="M 136.4,326.8 C 137.2,331.5 135.8,337.2 132.2,338.5 C 128.6,337.2 127.4,331.5 128.6,326.8 C 130.8,324.8 134,324.8 136.4,326.8 Z"/>
    </g>
    <g class="muscles-layer">
      <path class="muscle-part info-tip-svg" data-muscle="traps" data-side="left" d="M 95.8,72.8 C 95.2,78.5 94.0,83.5 92.2,86.8 C 85.0,87.2 76.2,89.0 67.8,91.8 C 74.5,85.0 86.0,79.5 95.8,72.8 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="traps" data-side="right" d="M 124.2,72.8 C 124.8,78.5 126,83.5 127.8,86.8 C 135,87.2 143.8,89 152.2,91.8 C 145.5,85 134,79.5 124.2,72.8 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="side_delts" data-side="left" d="M 62.5,93.8 C 53.5,97.5 47.2,105.5 46.5,118.2 C 46.2,124.8 47.4,130.5 49.5,134.8 C 51.2,130.8 52.8,125.0 54.2,118.5 C 56.2,109.5 59.8,101.2 64.0,95.8 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="side_delts" data-side="right" d="M 157.5,93.8 C 166.5,97.5 172.8,105.5 173.5,118.2 C 173.8,124.8 172.6,130.5 170.5,134.8 C 168.8,130.8 167.2,125 165.8,118.5 C 163.8,109.5 160.2,101.2 156,95.8 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="front_delts" data-side="left" d="M 66.2,94.6 C 61.0,101.0 57.2,110.5 55.6,120.5 C 54.4,126.8 54.0,132.0 55.0,135.8 C 59.6,132.6 64.4,125.8 67.6,118.0 C 71.0,110.0 72.6,101.8 72.8,95.8 C 70.6,94.6 68.4,94.2 66.2,94.6 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="front_delts" data-side="right" d="M 153.8,94.6 C 159,101 162.8,110.5 164.4,120.5 C 165.6,126.8 166,132 165,135.8 C 160.4,132.6 155.6,125.8 152.4,118 C 149,110 147.4,101.8 147.2,95.8 C 149.4,94.6 151.6,94.2 153.8,94.6 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="chest" data-side="left" d="M 74.8,95.2 C 84.8,93.0 96.2,93.6 104.8,96.8 C 107.6,98.0 108.4,102.0 108.4,108.0 C 108.4,116.2 108.0,123.5 107.0,127.0 C 103.2,132.0 96.4,135.6 87.2,136.0 C 78.0,136.2 71.0,132.8 67.2,127.8 C 65.5,125.6 65.2,122.6 66.5,118.6 C 68.8,111.4 72.2,101.8 74.8,95.2 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="chest" data-side="right" d="M 145.2,95.2 C 135.2,93 123.8,93.6 115.2,96.8 C 112.4,98 111.6,102 111.6,108 C 111.6,116.2 112,123.5 113,127 C 116.8,132 123.6,135.6 132.8,136 C 142,136.2 149,132.8 152.8,127.8 C 154.5,125.6 154.8,122.6 153.5,118.6 C 151.2,111.4 147.8,101.8 145.2,95.2 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="biceps" data-side="left" d="M 51.0,136.2 C 46.8,142.2 43.4,151.2 41.4,161.2 C 40.0,167.8 39.8,172.6 41.6,175.0 C 44.2,173.4 47.2,167.2 49.8,158.8 C 52.2,150.2 53.6,141.8 53.4,135.5 C 52.6,135.4 51.6,135.6 51.0,136.2 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="biceps" data-side="right" d="M 169,136.2 C 173.2,142.2 176.6,151.2 178.6,161.2 C 180,167.8 180.2,172.6 178.4,175 C 175.8,173.4 172.8,167.2 170.2,158.8 C 167.8,150.2 166.4,141.8 166.6,135.5 C 167.4,135.4 168.4,135.6 169,136.2 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="biceps" data-side="left" d="M 55.2,135.2 C 55.0,142.5 52.8,152.2 49.8,161.2 C 47.6,167.8 45.6,172.6 45.0,175.2 C 48.2,173.6 52.5,165.8 56.2,156.0 C 59.2,148.0 60.8,140.5 60.2,134.8 C 59.0,132.8 57.0,133.2 55.2,135.2 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="biceps" data-side="right" d="M 164.8,135.2 C 165,142.5 167.2,152.2 170.2,161.2 C 172.4,167.8 174.4,172.6 175,175.2 C 171.8,173.6 167.5,165.8 163.8,156 C 160.8,148 159.2,140.5 159.8,134.8 C 161,132.8 163,133.2 164.8,135.2 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="forearms" data-side="left" d="M 38.8,173.5 C 33.8,182.0 29.2,196.0 26.8,212.5 C 25.2,223.2 24.6,232.8 24.8,238.5 C 26.8,238.5 28.4,234.8 30.2,226.8 C 33.2,213.5 37.0,197.8 40.5,186.2 C 42.0,180.8 41.6,175.0 38.8,173.5 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="forearms" data-side="right" d="M 181.2,173.5 C 186.2,182 190.8,196 193.2,212.5 C 194.8,223.2 195.4,232.8 195.2,238.5 C 193.2,238.5 191.6,234.8 189.8,226.8 C 186.8,213.5 183,197.8 179.5,186.2 C 178,180.8 178.4,175 181.2,173.5 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="forearms" data-side="left" d="M 43.2,180.5 C 40.0,189.2 36.2,202.5 33.2,216.2 C 31.2,225.2 30.2,233.2 30.2,238.2 C 32.0,237.5 34.0,230.2 37.0,218.5 C 40.8,204.2 44.8,190.5 47.0,181.8 C 47.2,179.5 44.8,178.8 43.2,180.5 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="forearms" data-side="right" d="M 176.8,180.5 C 180,189.2 183.8,202.5 186.8,216.2 C 188.8,225.2 189.8,233.2 189.8,238.2 C 188,237.5 186,230.2 183,218.5 C 179.2,204.2 175.2,190.5 173,181.8 C 172.8,179.5 175.2,178.8 176.8,180.5 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="abs" data-side="left" d="M 69.2,135.8 C 75.5,138.8 83.0,140.5 89.2,140.5 C 90.0,148.5 89.8,160.0 90.0,168.5 C 84.0,167.2 78.2,164.8 74.5,161.2 C 71.2,152.8 69.5,143.8 69.2,135.8 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="abs" data-side="right" d="M 150.8,135.8 C 144.5,138.8 137,140.5 130.8,140.5 C 130,148.5 130.2,160 130,168.5 C 136,167.2 141.8,164.8 145.5,161.2 C 148.8,152.8 150.5,143.8 150.8,135.8 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="abs" data-side="left" d="M 75.8,166.5 C 80.5,169.8 86.0,171.8 90.5,172.5 C 91.5,185.2 93.0,199.5 95.8,211.5 C 88.8,209.8 80.8,204.8 75.8,197.8 C 77.8,188.5 78.2,178.2 75.8,166.5 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="abs" data-side="right" d="M 144.2,166.5 C 139.5,169.8 134,171.8 129.5,172.5 C 128.5,185.2 127,199.5 124.2,211.5 C 131.2,209.8 139.2,204.8 144.2,197.8 C 142.2,188.5 141.8,178.2 144.2,166.5 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="abs" data-side="left" d="M 93.8,139.2 C 98.5,137.8 104.2,135.8 108.4,134.8 L 108.4,152.5 C 103.5,153.2 97.5,152.5 93.0,150.5 C 91.8,146.5 92.2,142.2 93.8,139.2 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="abs" data-side="right" d="M 126.2,139.2 C 121.5,137.8 115.8,135.8 111.6,134.8 L 111.6,152.5 C 116.5,153.2 122.5,152.5 127,150.5 C 128.2,146.5 127.8,142.2 126.2,139.2 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="abs" data-side="left" d="M 93.2,155.2 C 97.8,157.0 103.6,157.5 108.4,156.8 L 108.4,173.0 C 103.4,173.6 97.8,172.8 93.8,170.8 C 92.2,166.2 92.0,160.2 93.2,155.2 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="abs" data-side="right" d="M 126.8,155.2 C 122.2,157 116.4,157.5 111.6,156.8 L 111.6,173 C 116.6,173.6 122.2,172.8 126.2,170.8 C 127.8,166.2 128,160.2 126.8,155.2 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="abs" data-side="left" d="M 94.0,175.8 C 98.2,177.2 103.5,177.8 108.4,177.5 L 108.4,193.5 C 103.5,194.2 98.5,193.2 94.8,190.8 C 93.2,185.8 93.0,180.5 94.0,175.8 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="abs" data-side="right" d="M 126,175.8 C 121.8,177.2 116.5,177.8 111.6,177.5 L 111.6,193.5 C 116.5,194.2 121.5,193.2 125.2,190.8 C 126.8,185.8 127,180.5 126,175.8 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="abs" data-side="left" d="M 95.4,196.2 C 99.0,198.0 103.8,198.8 108.4,198.5 L 108.4,225.5 C 104.5,223.8 100.8,219.2 98.0,212.2 C 95.8,206.8 94.8,201.0 95.4,196.2 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="abs" data-side="right" d="M 124.6,196.2 C 121,198 116.2,198.8 111.6,198.5 L 111.6,225.5 C 115.5,223.8 119.2,219.2 122,212.2 C 124.2,206.8 125.2,201 124.6,196.2 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="quads" data-side="left" d="M 72.2,221.5 C 67.8,240.0 67.0,264.5 69.5,286.5 C 71.2,301.2 74.8,313.5 79.0,322.0 C 81.2,316.0 81.8,305.0 81.2,290.5 C 80.5,272.5 79.8,252.5 80.2,235.2 C 77.5,229.5 74.8,224.8 72.2,221.5 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="quads" data-side="right" d="M 147.8,221.5 C 152.2,240 153,264.5 150.5,286.5 C 148.8,301.2 145.2,313.5 141,322 C 138.8,316 138.2,305 138.8,290.5 C 139.5,272.5 140.2,252.5 139.8,235.2 C 142.5,229.5 145.2,224.8 147.8,221.5 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="quads" data-side="left" d="M 82.8,230.0 C 87.5,232.8 92.5,238.2 96.2,245.5 C 95.0,261.2 92.5,278.5 89.8,295.5 C 88.2,306.0 86.5,314.0 84.8,318.8 C 83.2,312.5 82.8,301.5 82.8,286.0 C 82.8,267.5 82.5,246.5 82.8,230.0 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="quads" data-side="right" d="M 137.2,230 C 132.5,232.8 127.5,238.2 123.8,245.5 C 125,261.2 127.5,278.5 130.2,295.5 C 131.8,306 133.5,314 135.2,318.8 C 136.8,312.5 137.2,301.5 137.2,286 C 137.2,267.5 137.5,246.5 137.2,230 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="quads" data-side="left" d="M 98.4,252.0 C 101.6,256.8 103.8,262.8 104.5,270.0 C 103.4,286.2 99.6,304.0 95.8,317.8 C 93.8,323.8 90.8,325.8 88.2,322.8 C 87.2,316.0 89.2,305.8 91.5,293.8 C 94.2,279.0 97.0,264.2 98.4,252.0 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="quads" data-side="right" d="M 121.6,252 C 118.4,256.8 116.2,262.8 115.5,270 C 116.6,286.2 120.4,304 124.2,317.8 C 126.2,323.8 129.2,325.8 131.8,322.8 C 132.8,316 130.8,305.8 128.5,293.8 C 125.8,279 123,264.2 121.6,252 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="calves" data-side="left" d="M 78.2,346.5 C 74.2,360.0 73.6,374.8 76.8,389.2 C 79.0,399.0 81.4,406.5 83.2,410.5 C 84.2,397.2 84.5,380.2 83.8,363.8 C 83.2,354.5 81.0,348.2 78.2,346.5 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="calves" data-side="right" d="M 141.8,346.5 C 145.8,360 146.4,374.8 143.2,389.2 C 141,399 138.6,406.5 136.8,410.5 C 135.8,397.2 135.5,380.2 136.2,363.8 C 136.8,354.5 139,348.2 141.8,346.5 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="calves" data-side="left" d="M 95.2,347.2 C 98.2,358.0 99.4,370.8 97.6,383.8 C 96.0,394.0 93.2,403.0 90.6,410.5 C 89.5,397.5 89.5,380.2 90.2,364.5 C 90.8,355.8 92.8,349.8 95.2,347.2 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="calves" data-side="right" d="M 124.8,347.2 C 121.8,358 120.6,370.8 122.4,383.8 C 124,394 126.8,403 129.4,410.5 C 130.5,397.5 130.5,380.2 129.8,364.5 C 129.2,355.8 127.2,349.8 124.8,347.2 Z"/>
    </g>
    <g class="striations-layer" pointer-events="none">
      <path class="fiber-line" d="M 75.5,103.5 C 85.2,107.0 95.5,112.0 104.5,116.5"/>
      <path class="fiber-line" d="M 144.5,103.5 C 134.8,107 124.5,112 115.5,116.5"/>
      <path class="fiber-line" d="M 72.8,246.0 C 73.5,265.0 75.0,285.0 78.0,303.0"/>
      <path class="fiber-line" d="M 147.2,246 C 146.5,265 145,285 142,303"/>
    </g>
  </svg>`;
}

function buildPosteriorSvg(sizeClass) {
  return `<svg class="muscle-svg ${sizeClass}" data-view="posterior" viewBox="0 0 220 460" role="img" aria-label="Posterior muscle map" xmlns="http://www.w3.org/2000/svg">
    <g class="body-base" pointer-events="none">
      <path class="sil-body" d="${SVG_SIL_BODY}"/>
      <path class="sil-ear" d="M 91.6,35.2 C 88.6,35.0 87.4,39.2 88.6,44.0 C 89.4,47.0 91.2,47.8 92.4,46.0"/>
      <path class="sil-ear" d="M 128.4,35.2 C 131.4,35 132.6,39.2 131.4,44 C 130.6,47 128.8,47.8 127.6,46"/>
      <path class="sil-head" d="M 110,13 C 122.0,13 129.0,21.5 129.0,34.5 C 129.0,42.5 127.4,49.0 125.0,54.8 C 122.6,60.8 117.2,66.8 110,66.8 C 102.8,66.8 97.4,60.8 95.0,54.8 C 92.6,49.0 91.0,42.5 91.0,34.5 C 91.0,21.5 98.0,13 110,13 Z"/>
    </g>
    <g class="anatomy-details" pointer-events="none">
      <path class="anat-line" d="M 110,70.0 L 110,218.0"/>
      <path class="anat-line-soft" d="M 79.2,336.0 C 84.0,339.4 90.0,339.4 94.5,336.0"/>
      <path class="anat-line-soft" d="M 140.8,336 C 136,339.4 130,339.4 125.5,336"/>
    </g>
    <g class="muscles-layer">
      <path class="muscle-part info-tip-svg" data-muscle="traps" data-side="left" d="M 108.4,68.2 C 103.2,68.5 98.0,70.8 95.2,74.8 C 90.0,82.0 81.2,87.8 71.5,92.5 C 75.5,97.2 84.0,106.0 93.0,115.5 C 99.8,122.8 104.8,131.5 108.4,139.0 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="traps" data-side="right" d="M 111.6,68.2 C 116.8,68.5 122,70.8 124.8,74.8 C 130,82 138.8,87.8 148.5,92.5 C 144.5,97.2 136,106 127,115.5 C 120.2,122.8 115.2,131.5 111.6,139 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="side_delts" data-side="left" d="M 62.5,93.8 C 53.5,97.5 47.2,105.5 46.5,118.2 C 46.2,124.8 47.4,130.5 49.5,134.8 C 51.2,130.5 52.8,124.2 54.0,118.0 C 55.8,109.2 59.8,101.0 64.0,95.6 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="side_delts" data-side="right" d="M 157.5,93.8 C 166.5,97.5 172.8,105.5 173.5,118.2 C 173.8,124.8 172.6,130.5 170.5,134.8 C 168.8,130.5 167.2,124.2 166,118 C 164.2,109.2 160.2,101 156,95.6 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="rear_delts" data-side="left" d="M 66.8,94.6 C 61.2,100.4 56.8,110.0 55.2,120.4 C 54.4,126.0 54.8,130.8 56.8,133.8 C 62.4,130.8 68.8,125.0 73.0,117.8 C 76.2,111.8 76.5,104.2 73.0,97.4 C 71.2,94.8 68.8,94.2 66.8,94.6 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="rear_delts" data-side="right" d="M 153.2,94.6 C 158.8,100.4 163.2,110 164.8,120.4 C 165.6,126 165.2,130.8 163.2,133.8 C 157.6,130.8 151.2,125 147,117.8 C 143.8,111.8 143.5,104.2 147,97.4 C 148.8,94.8 151.2,94.2 153.2,94.6 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="upper_back" data-side="left" d="M 75.8,98.6 C 78.6,106.5 77.6,115.8 72.8,123.5 C 70.0,127.8 67.8,130.8 66.8,133.2 C 73.8,135.0 82.0,136.5 89.2,136.8 C 91.0,129.5 91.4,122.0 89.8,115.0 C 84.5,108.8 79.5,102.8 75.8,98.6 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="upper_back" data-side="right" d="M 144.2,98.6 C 141.4,106.5 142.4,115.8 147.2,123.5 C 150,127.8 152.2,130.8 153.2,133.2 C 146.2,135 138,136.5 130.8,136.8 C 129,129.5 128.6,122 130.2,115 C 135.5,108.8 140.5,102.8 144.2,98.6 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="upper_back" data-side="left" d="M 92.2,118.2 C 98.0,125.2 103.8,133.5 108.4,141.5 L 108.4,151.2 C 103.2,149.8 97.2,147.8 91.2,144.8 C 90.4,142.2 90.6,139.2 91.4,136.5 C 93.4,130.0 93.6,123.8 92.2,118.2 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="upper_back" data-side="right" d="M 127.8,118.2 C 122,125.2 116.2,133.5 111.6,141.5 L 111.6,151.2 C 116.8,149.8 122.8,147.8 128.8,144.8 C 129.6,142.2 129.4,139.2 128.6,136.5 C 126.6,130 126.4,123.8 127.8,118.2 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="lats" data-side="left" d="M 66.5,136.0 C 74.8,138.0 83.2,139.5 89.0,139.8 C 88.0,143.5 88.4,146.8 91.0,148.6 C 96.2,151.5 101.2,153.2 105.0,154.0 C 100.2,162.5 95.8,175.0 93.5,188.5 C 92.6,193.8 92.0,198.2 91.8,201.5 C 87.2,200.5 82.0,198.8 77.2,196.2 C 76.2,191.8 75.2,186.5 74.0,180.5 C 70.8,165.5 68.0,149.8 66.5,136.0 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="lats" data-side="right" d="M 153.5,136 C 145.2,138 136.8,139.5 131,139.8 C 132,143.5 131.6,146.8 129,148.6 C 123.8,151.5 118.8,153.2 115,154 C 119.8,162.5 124.2,175 126.5,188.5 C 127.4,193.8 128,198.2 128.2,201.5 C 132.8,200.5 138,198.8 142.8,196.2 C 143.8,191.8 144.8,186.5 146,180.5 C 149.2,165.5 152,149.8 153.5,136 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="lower_back" data-side="left" d="M 106.2,155.8 C 107.0,155.6 107.8,155.6 108.4,155.8 L 108.4,210.8 C 104.2,208.8 99.5,206.2 94.2,204.2 C 94.6,197.5 95.5,189.0 97.4,180.2 C 99.6,170.2 102.6,161.2 106.2,155.8 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="lower_back" data-side="right" d="M 113.8,155.8 C 113,155.6 112.2,155.6 111.6,155.8 L 111.6,210.8 C 115.8,208.8 120.5,206.2 125.8,204.2 C 125.4,197.5 124.5,189 122.6,180.2 C 120.4,170.2 117.4,161.2 113.8,155.8 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="triceps" data-side="left" d="M 50.8,136.2 C 46.0,142.0 42.2,151.2 40.2,161.0 C 39.0,167.0 39.4,171.2 41.2,172.5 C 44.2,168.2 47.2,160.2 49.8,151.8 C 51.6,145.2 52.4,139.8 50.8,136.2 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="triceps" data-side="right" d="M 169.2,136.2 C 174,142 177.8,151.2 179.8,161 C 181,167 180.6,171.2 178.8,172.5 C 175.8,168.2 172.8,160.2 170.2,151.8 C 168.4,145.2 167.6,139.8 169.2,136.2 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="triceps" data-side="left" d="M 54.6,136.8 C 53.4,143.5 51.4,152.5 48.0,161.2 C 45.8,167.0 44.8,171.0 45.2,173.2 C 49.2,169.8 54.4,161.8 57.8,152.8 C 60.2,146.5 61.0,140.5 60.0,136.0 C 58.4,134.2 56.2,134.8 54.6,136.8 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="triceps" data-side="right" d="M 165.4,136.8 C 166.6,143.5 168.6,152.5 172,161.2 C 174.2,167 175.2,171 174.8,173.2 C 170.8,169.8 165.6,161.8 162.2,152.8 C 159.8,146.5 159,140.5 160,136 C 161.6,134.2 163.8,134.8 165.4,136.8 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="forearms" data-side="left" d="M 38.8,173.5 C 33.8,182.0 29.2,196.0 26.8,212.5 C 25.2,223.2 24.6,232.8 24.8,238.5 C 26.8,238.5 28.4,234.8 30.2,226.8 C 33.2,213.5 37.0,197.8 40.5,186.2 C 42.0,180.8 41.6,175.0 38.8,173.5 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="forearms" data-side="right" d="M 181.2,173.5 C 186.2,182 190.8,196 193.2,212.5 C 194.8,223.2 195.4,232.8 195.2,238.5 C 193.2,238.5 191.6,234.8 189.8,226.8 C 186.8,213.5 183,197.8 179.5,186.2 C 178,180.8 178.4,175 181.2,173.5 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="forearms" data-side="left" d="M 43.2,180.5 C 40.0,189.2 36.2,202.5 33.2,216.2 C 31.2,225.2 30.2,233.2 30.2,238.2 C 32.0,237.5 34.0,230.2 37.0,218.5 C 40.8,204.2 44.8,190.5 47.0,181.8 C 47.2,179.5 44.8,178.8 43.2,180.5 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="forearms" data-side="right" d="M 176.8,180.5 C 180,189.2 183.8,202.5 186.8,216.2 C 188.8,225.2 189.8,233.2 189.8,238.2 C 188,237.5 186,230.2 183,218.5 C 179.2,204.2 175.2,190.5 173,181.8 C 172.8,179.5 175.2,178.8 176.8,180.5 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="glutes" data-side="left" d="M 76.2,199.5 C 81.2,201.0 86.8,203.2 91.8,206.0 C 90.2,212.0 85.8,218.0 79.5,221.2 C 75.2,223.5 72.0,224.0 69.8,223.0 C 71.0,214.2 73.5,205.5 76.2,199.5 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="glutes" data-side="right" d="M 143.8,199.5 C 138.8,201 133.2,203.2 128.2,206 C 129.8,212 134.2,218 140.5,221.2 C 144.8,223.5 148,224 150.2,223 C 149,214.2 146.5,205.5 143.8,199.5 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="glutes" data-side="left" d="M 94.2,208.0 C 100.2,210.2 105.2,214.2 108.4,220.0 L 108.4,251.8 C 104.5,257.2 98.5,260.8 90.5,261.8 C 81.5,262.8 73.8,259.8 68.8,254.0 C 67.8,244.8 68.2,235.2 69.8,226.5 C 75.8,227.0 82.8,223.2 89.0,216.8 C 91.8,213.8 93.2,210.8 94.2,208.0 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="glutes" data-side="right" d="M 125.8,208 C 119.8,210.2 114.8,214.2 111.6,220 L 111.6,251.8 C 115.5,257.2 121.5,260.8 129.5,261.8 C 138.5,262.8 146.2,259.8 151.2,254 C 152.2,244.8 151.8,235.2 150.2,226.5 C 144.2,227 137.2,223.2 131,216.8 C 128.2,213.8 126.8,210.8 125.8,208 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="hamstrings" data-side="left" d="M 69.0,259.0 C 73.8,262.2 80.0,264.5 85.8,264.8 C 85.8,280.8 85.2,297.8 83.5,313.8 C 82.8,320.5 81.2,326.8 79.5,331.0 C 76.0,321.5 72.0,305.5 69.8,288.5 C 68.2,277.2 68.0,266.8 69.0,259.0 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="hamstrings" data-side="right" d="M 151,259 C 146.2,262.2 140,264.5 134.2,264.8 C 134.2,280.8 134.8,297.8 136.5,313.8 C 137.2,320.5 138.8,326.8 140.5,331 C 144,321.5 148,305.5 150.2,288.5 C 151.8,277.2 152,266.8 151,259 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="hamstrings" data-side="left" d="M 88.5,264.8 C 95.0,264.0 101.2,261.8 105.4,257.8 C 104.6,274.2 101.8,292.5 98.2,309.5 C 96.5,317.8 94.5,325.2 92.2,330.5 C 90.2,325.0 89.0,317.5 88.5,308.5 C 87.8,293.8 87.8,278.8 88.5,264.8 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="hamstrings" data-side="right" d="M 131.5,264.8 C 125,264 118.8,261.8 114.6,257.8 C 115.4,274.2 118.2,292.5 121.8,309.5 C 123.5,317.8 125.5,325.2 127.8,330.5 C 129.8,325 131,317.5 131.5,308.5 C 132.2,293.8 132.2,278.8 131.5,264.8 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="calves" data-side="left" d="M 79.0,344.2 C 82.2,343.5 85.0,346.2 85.8,351.8 C 86.2,360.8 85.5,372.0 83.2,381.2 C 81.8,387.0 79.8,390.8 78.0,391.5 C 74.6,381.2 73.8,367.5 76.0,354.5 C 76.8,349.8 77.8,346.2 79.0,344.2 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="calves" data-side="right" d="M 141,344.2 C 137.8,343.5 135,346.2 134.2,351.8 C 133.8,360.8 134.5,372 136.8,381.2 C 138.2,387 140.2,390.8 142,391.5 C 145.4,381.2 146.2,367.5 144,354.5 C 143.2,349.8 142.2,346.2 141,344.2 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="calves" data-side="left" d="M 93.8,344.8 C 97.0,352.5 98.6,364.0 97.8,374.8 C 97.0,384.5 94.2,392.5 90.5,397.5 C 88.2,392.8 87.2,384.2 87.5,373.5 C 87.8,361.8 88.8,351.8 90.5,346.2 C 91.5,344.0 92.8,343.8 93.8,344.8 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="calves" data-side="right" d="M 126.2,344.8 C 123,352.5 121.4,364 122.2,374.8 C 123,384.5 125.8,392.5 129.5,397.5 C 131.8,392.8 132.8,384.2 132.5,373.5 C 132.2,361.8 131.2,351.8 129.5,346.2 C 128.5,344 127.2,343.8 126.2,344.8 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="calves" data-side="left" d="M 79.8,394.8 C 82.2,392.8 85.0,391.0 87.4,396.5 C 89.2,400.8 91.4,400.2 93.2,397.0 C 91.8,405.2 90.5,412.2 89.6,417.0 L 85.0,417.0 C 83.8,411.5 81.8,403.5 79.8,394.8 Z"/>
      <path class="muscle-part info-tip-svg" data-muscle="calves" data-side="right" d="M 140.2,394.8 C 137.8,392.8 135,391 132.6,396.5 C 130.8,400.8 128.6,400.2 126.8,397 C 128.2,405.2 129.5,412.2 130.4,417 L 135,417 C 136.2,411.5 138.2,403.5 140.2,394.8 Z"/>
    </g>
    <g class="striations-layer" pointer-events="none">
      <path class="fiber-line" d="M 73.2,148.0 C 79.0,157.5 84.2,168.0 88.2,178.5"/>
      <path class="fiber-line" d="M 146.8,148 C 141,157.5 135.8,168 131.8,178.5"/>
      <path class="fiber-line" d="M 76.5,235.5 C 84.8,239.5 95.0,242.8 104.5,244.2"/>
      <path class="fiber-line" d="M 143.5,235.5 C 135.2,239.5 125,242.8 115.5,244.2"/>
    </g>
  </svg>`;
}

function buildMuscleSvgPair(sizeClass, showLabels = true) {
  if (!showLabels) return buildAnteriorSvg(sizeClass) + buildPosteriorSvg(sizeClass);
  return `
    <div class="str-fig-col">${buildAnteriorSvg(sizeClass)}<span class="str-fig-lbl">Anterior</span></div>
    <div class="str-fig-col">${buildPosteriorSvg(sizeClass)}<span class="str-fig-lbl">Posterior</span></div>
  `;
}

function colorMuscleScope(scopeEl, colorMap, tipMap = null) {
  if (!scopeEl) return;
  scopeEl.querySelectorAll('.muscle-part').forEach(p => {
    const m = p.getAttribute('data-muscle');
    p.style.fill = colorMap[m] || '#1e293b';
    if (tipMap && tipMap[m]) p.setAttribute('data-tip', tipMap[m]);
    else p.setAttribute('data-tip', STR_MUSCLE_LABELS[m] || m);
  });
}

function colorExerciseScope(scopeEl, ex) {
  const cmap = {};
  if (ex) {
    (ex.secondary_muscles || []).forEach(m => { cmap[m] = '#f59e0b'; });
    (ex.primary_muscles || []).forEach(m => { cmap[m] = '#ef4444'; });
  }
  colorMuscleScope(scopeEl, cmap);
}

function bindBilateralHover(scopeEl, onMuscleClick = null) {
  if (!scopeEl || scopeEl.dataset.hoverBound) return;
  scopeEl.dataset.hoverBound = '1';
  scopeEl.addEventListener('mouseover', (e) => {
    const part = e.target.closest('.muscle-part');
    if (!part) return;
    const m = part.getAttribute('data-muscle');
    scopeEl.querySelectorAll('.muscle-svg').forEach(s => s.classList.add('has-hover'));
    scopeEl.querySelectorAll('.muscle-part').forEach(p => {
      p.classList.toggle('is-hovered', p.getAttribute('data-muscle') === m);
    });
  });
  scopeEl.addEventListener('mouseout', (e) => {
    if (!e.target.closest('.muscle-part')) return;
    scopeEl.querySelectorAll('.muscle-svg').forEach(s => s.classList.remove('has-hover'));
    scopeEl.querySelectorAll('.muscle-part').forEach(p => p.classList.remove('is-hovered'));
  });
  if (onMuscleClick) {
    scopeEl.addEventListener('click', (e) => {
      const part = e.target.closest('.muscle-part');
      if (part) onMuscleClick(part.getAttribute('data-muscle'));
    });
  }
}
