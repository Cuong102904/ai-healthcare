#!/usr/bin/env python3
"""Offline InBody 570 OCR parser using RapidOCR (PaddleOCR v4 ONNX).
Uses clean table anchors + ruler filtering + mathematical cross-checks.
"""
import json
import re
import sys
import cv2
import numpy as np
from rapidocr_onnxruntime import RapidOCR

FLOAT_RE = re.compile(r"[-+]?\d+(?:\.\d+)?")
DEC_RE = re.compile(r"[-+]?\d+\.\d+")

# Canonical InBody 570 sheet anchor coordinates in [0..1, 0..1] space.
CANONICAL_ANCHORS = [
    ("testdate", (0.559, 0.098)),
    ("bodycompositionanalysis", (0.221, 0.132)),
    ("inbodyscore", (0.730, 0.157)),
    ("targetweight", (0.720, 0.239)),
    ("obesityanalysis", (0.138, 0.368)),
    ("researchparameters", (0.784, 0.585)),
    ("ecwratioanalysis", (0.114, 0.700)),
    ("impedance", (0.749, 0.842)),
]


def first_float(text: str):
    m = FLOAT_RE.search(text.replace(",", ".").replace("−", "-"))
    return float(m.group(0)) if m else None


def first_decimal(text: str):
    m = DEC_RE.search(text.replace(",", ".").replace("−", "-"))
    return float(m.group(0)) if m else None


def norm(s: str) -> str:
    return re.sub(r"[^a-z0-9]", "", s.lower())


def parse_inbody570(image_path: str) -> dict:
    ocr = RapidOCR()
    raw, _ = ocr(image_path)
    if not raw:
        raise RuntimeError("No text detected in image")

    boxes = []
    max_x, max_y = 1.0, 1.0
    for poly, text, conf in raw:
        xs = [p[0] for p in poly]
        ys = [p[1] for p in poly]
        cx = sum(xs) / 4.0
        cy = sum(ys) / 4.0
        max_x = max(max_x, max(xs))
        max_y = max(max_y, max(ys))
        boxes.append({
            "x": cx, "y": cy,
            "text": text.strip(),
            "norm": norm(text),
            "conf": float(conf),
        })

    origin_y = 0.0
    top_cands = [
        b["y"] for b in boxes
        if any(k in b["norm"] for k in ("inbody570", "testdate", "bodycompositionanalysis"))
    ]
    if top_cands:
        anchor_top = min(top_cands)
        span_est = max(1.0, max_y - anchor_top)
        sheet_top = max(0.0, anchor_top - 0.09 * span_est)
        sheet_boxes = [b for b in boxes if b["y"] >= sheet_top]
        if len(sheet_boxes) >= 20:
            boxes = sheet_boxes
            origin_y = sheet_top

    # Compute 4+ anchor homography into canonical [0..1, 0..1] sheet space;
    # fall back to sheet_top bounding-box normalization if < 4 anchors match.
    src_pts = []
    dst_pts = []
    for key, dst_xy in CANONICAL_ANCHORS:
        cands = [b for b in boxes if key in b["norm"]]
        if cands:
            cands.sort(key=lambda b: b["y"])
            src_pts.append([cands[0]["x"], cands[0]["y"]])
            dst_pts.append([dst_xy[0], dst_xy[1]])

    homography_ok = False
    if len(src_pts) >= 4:
        src_arr = np.array(src_pts, dtype=np.float32).reshape(-1, 1, 2)
        dst_arr = np.array(dst_pts, dtype=np.float32).reshape(-1, 1, 2)
        H, _ = cv2.findHomography(src_arr, dst_arr, cv2.RANSAC, 0.05)
        if H is not None:
            all_pts = np.array([[b["x"], b["y"]] for b in boxes], dtype=np.float32).reshape(-1, 1, 2)
            rectified = cv2.perspectiveTransform(all_pts, H).reshape(-1, 2)
            for b, (nx, ny) in zip(boxes, rectified):
                b["nx"] = float(nx)
                b["ny"] = float(ny)
            boxes = [b for b in boxes if -0.05 <= b["nx"] <= 1.08 and -0.05 <= b["ny"] <= 1.08]
            homography_ok = True

    if not homography_ok:
        min_x = min(b["x"] for b in boxes)
        max_x = max(b["x"] for b in boxes)
        max_y = max(b["y"] for b in boxes)
        span_x = max(1.0, max_x - min_x)
        span_y = max(1.0, max_y - origin_y)
        for b in boxes:
            b["nx"] = (b["x"] - min_x) / span_x
            b["ny"] = (b["y"] - origin_y) / span_y

    # Merge split decimal tokens on the same row (e.g. "3." + "57" -> "3.57").
    merged_boxes = []
    skip_idx = set()
    for i, b in enumerate(boxes):
        if i in skip_idx:
            continue
        if re.fullmatch(r"\d+\.", b["text"]):
            best_j = None
            best_dx = 0.04
            for j, b2 in enumerate(boxes):
                if j == i or j in skip_idx:
                    continue
                dx = b2["nx"] - b["nx"]
                dy = abs(b2["ny"] - b["ny"])
                if 0.0 < dx < best_dx and dy <= 0.012 and re.fullmatch(r"\d+", b2["text"]):
                    best_dx = dx
                    best_j = j
            if best_j is not None:
                b2 = boxes[best_j]
                skip_idx.add(best_j)
                combined = b["text"] + b2["text"]
                merged_boxes.append({
                    **b,
                    "nx": (b["nx"] + b2["nx"]) / 2.0,
                    "ny": (b["ny"] + b2["ny"]) / 2.0,
                    "text": combined,
                    "norm": norm(combined),
                })
                continue
        merged_boxes.append(b)
    boxes = merged_boxes

    def find_anchor(keyword: str, min_nx=0.0, max_nx=1.0, min_ny=0.0, max_ny=1.0):
        k = norm(keyword)
        cands = [
            b for b in boxes
            if k in b["norm"] and min_nx <= b["nx"] <= max_nx and min_ny <= b["ny"] <= max_ny
        ]
        return cands[0] if cands else None

    def nearest_num_right(
        anchor, dx_min=0.02, dx_max=0.45, dy_tol=0.022,
        min_val=-999.0, max_val=9999.0, decimal_only=False, exclude_vals=None
    ):
        if not anchor:
            return None
        cands = []
        for b in boxes:
            dx = b["nx"] - anchor["nx"]
            dy = abs(b["ny"] - anchor["ny"])
            if dx_min <= dx <= dx_max and dy <= dy_tol:
                if "(" in b["text"] or "~" in b["text"]:
                    continue
                v = first_decimal(b["text"]) if decimal_only else first_float(b["text"])
                if v is None or not (min_val <= v <= max_val):
                    continue
                if exclude_vals and any(abs(v - ex) < 1e-6 for ex in exclude_vals):
                    continue
                cands.append((dx + dy * 3.0, v))
        cands.sort(key=lambda t: t[0])
        return cands[0][1] if cands else None

    def nearest_below_text(anchor, dy_min=0.008, dy_max=0.055, dx_tol=0.09):
        if not anchor:
            return None
        cands = []
        for b in boxes:
            dy = b["ny"] - anchor["ny"]
            dx = abs(b["nx"] - anchor["nx"])
            if dy_min <= dy <= dy_max and dx <= dx_tol:
                cands.append((dy + dx, b["text"]))
        cands.sort(key=lambda t: t[0])
        return cands[0][1] if cands else None

    def nearest_below_num(anchor, dy_min=0.015, dy_max=0.085, dx_tol=0.07, min_val=0.0, max_val=999.0):
        if not anchor:
            return None
        cands = []
        for b in boxes:
            dy = b["ny"] - anchor["ny"]
            dx = abs(b["nx"] - anchor["nx"])
            if dy_min <= dy <= dy_max and dx <= dx_tol and "(" not in b["text"] and "~" not in b["text"]:
                v = first_decimal(b["text"])
                if v is not None and min_val <= v <= max_val:
                    cands.append((dy + dx * 2.0, v))
        cands.sort(key=lambda t: t[0])
        return cands[0][1] if cands else None

    # 1. Header fields (extract full YYYY-MM-DDTHH:MM timestamp; tolerate spaces after dots)
    test_date = None
    date_re = re.compile(r"(\d{2})\s*[./-]\s*(\d{2})\s*[./-]\s*(\d{4})(?:\s+(\d{1,2})\s*[:.]\s*(\d{2}))?")
    dt_candidates = []
    dt_text = nearest_below_text(find_anchor("testdate", 0.30, 0.78, 0.00, 0.22), dx_tol=0.18)
    if dt_text:
        dt_candidates.append(dt_text)
    for b in boxes:
        if 0.00 <= b["ny"] <= 0.22 and 0.30 <= b["nx"] <= 0.80:
            dt_candidates.append(b["text"])
    for cand in dt_candidates:
        m = date_re.search(cand)
        if m:
            dd, mm, yyyy, hh, mi = m.group(1), m.group(2), m.group(3), m.group(4), m.group(5)
            if hh is not None and mi is not None:
                test_date = f"{yyyy}-{mm}-{dd}T{int(hh):02d}:{mi}"
            else:
                test_date = f"{yyyy}-{mm}-{dd}T00:00"
            break

    height_text = nearest_below_text(find_anchor("height", 0.15, 0.4, 0.05, 0.15))
    height_cm = first_float(height_text) if height_text else None
    age_text = nearest_below_text(find_anchor("age", 0.25, 0.5, 0.05, 0.15))
    age = int(first_float(age_text)) if age_text and first_float(age_text) else None
    gender_text = nearest_below_text(find_anchor("gender", 0.35, 0.6, 0.05, 0.15))
    sex = "female" if gender_text and "fem" in gender_text.lower() else "male"

    # 2. Clean top-left Body Composition Analysis table (no rulers!)
    tbw_l = nearest_num_right(find_anchor("totalbodywater", 0.0, 0.25, 0.14, 0.24), dx_max=0.25, min_val=15, max_val=80, decimal_only=True)
    bfm_kg = nearest_num_right(find_anchor("bodyfatmass", 0.0, 0.22, 0.20, 0.27), dx_max=0.25, min_val=2, max_val=100, decimal_only=True)
    ffm_kg = nearest_below_num(find_anchor("fatfreemass", 0.35, 0.60, 0.12, 0.20), min_val=25, max_val=120)
    weight_kg = nearest_below_num(find_anchor("weight", 0.48, 0.68, 0.12, 0.20), min_val=30, max_val=200)

    # 3. Clean right-column Research Parameters (no rulers!)
    icw_l = nearest_num_right(find_anchor("intracellularwater", 0.55, 0.85, 0.58, 0.74), dx_max=0.25, dy_tol=0.014, min_val=10, max_val=60, decimal_only=True)
    ecw_l = nearest_num_right(find_anchor("extracellularwater", 0.55, 0.85, 0.60, 0.76), dx_max=0.25, dy_tol=0.014, min_val=5, max_val=35, decimal_only=True)
    smm_kg = nearest_num_right(find_anchor("skeletalmusclemass", 0.55, 0.85, 0.62, 0.76), dx_max=0.25, dy_tol=0.014, min_val=15, max_val=80, decimal_only=True)
    bmr_kcal = nearest_num_right(find_anchor("basalmetabolicrate", 0.55, 0.85, 0.64, 0.78), dx_max=0.25, dy_tol=0.014, min_val=900, max_val=3500)
    whr = nearest_num_right(find_anchor("waisthipratio", 0.55, 0.85, 0.66, 0.80), dx_max=0.25, dy_tol=0.014, min_val=0.5, max_val=1.3, decimal_only=True)
    visceral_fat = nearest_num_right(find_anchor("visceralfatlevel", 0.55, 0.85, 0.68, 0.82), dx_max=0.25, dy_tol=0.014, min_val=1, max_val=30)
    smi = nearest_num_right(find_anchor("smi", 0.55, 0.80, 0.76, 0.88), dx_max=0.25, dy_tol=0.014, min_val=4.0, max_val=15.0, decimal_only=True)
    rec_anchor = find_anchor("recommended", 0.55, 0.90, 0.78, 0.90)
    rec_kcal = None
    if rec_anchor:
        v_inline = first_float(rec_anchor["text"])
        if v_inline is not None and 1200 <= v_inline <= 5000:
            rec_kcal = v_inline
    if rec_kcal is None:
        rec_kcal = nearest_num_right(rec_anchor, dx_max=0.25, min_val=1200, max_val=5000)

    # 4. Obesity Analysis (filter out ruler ticks)
    bmi_rulers = {10.0, 15.0, 18.5, 22.0, 25.0, 30.0, 35.0, 40.0, 45.0, 50.0, 55.0}
    pbf_rulers = {0.0, 5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 35.0, 40.0, 45.0, 50.0}
    bmi = nearest_num_right(find_anchor("bmi", 0.0, 0.18, 0.38, 0.50), dx_max=0.55, dy_tol=0.028, min_val=12, max_val=55, decimal_only=True, exclude_vals=bmi_rulers)
    pbf_pct = nearest_num_right(find_anchor("pbf", 0.0, 0.18, 0.42, 0.52), dx_max=0.55, dy_tol=0.028, min_val=3, max_val=60, decimal_only=True, exclude_vals=pbf_rulers)

    # Fallbacks from exact physiological identities if ruler overlapped
    if tbw_l is None and icw_l and ecw_l:
        tbw_l = round(icw_l + ecw_l, 1)
    if weight_kg is None and ffm_kg and bfm_kg:
        weight_kg = round(ffm_kg + bfm_kg, 1)
    if ffm_kg is None and weight_kg and bfm_kg:
        ffm_kg = round(weight_kg - bfm_kg, 1)
    if bfm_kg is None and weight_kg and ffm_kg:
        bfm_kg = round(weight_kg - ffm_kg, 1)
    if weight_kg and height_cm:
        calc_bmi = round(weight_kg / ((height_cm / 100.0) ** 2), 1)
        if bmi is None or abs(bmi - calc_bmi) > 0.5:
            bmi = calc_bmi
    if bfm_kg and weight_kg:
        calc_pbf = round((bfm_kg / weight_kg) * 100.0, 1)
        if pbf_pct is None or abs(pbf_pct - calc_pbf) > 0.5:
            pbf_pct = calc_pbf

    # 5. Segmental Lean Analysis (require decimals to skip integer ruler ticks)
    ra_anchor = find_anchor("rightarm", 0.0, 0.18, 0.49, 0.62)
    la_anchor = find_anchor("leftarm", 0.0, 0.18, 0.53, 0.66)
    tr_anchor = find_anchor("trunk", 0.0, 0.18, 0.55, 0.72)
    rl_anchor = find_anchor("rightleg", 0.0, 0.18, 0.60, 0.74)
    ll_anchor = find_anchor("leftleg", 0.0, 0.18, 0.63, 0.78)
    if tr_anchor is None and la_anchor and rl_anchor:
        tr_anchor = {"nx": la_anchor["nx"], "ny": (la_anchor["ny"] + rl_anchor["ny"]) / 2.0}
    ra_kg = nearest_num_right(ra_anchor, dx_max=0.60, dy_tol=0.025, min_val=1, max_val=12, decimal_only=True)
    la_kg = nearest_num_right(la_anchor, dx_max=0.60, dy_tol=0.025, min_val=1, max_val=12, decimal_only=True)
    tr_kg = nearest_num_right(tr_anchor, dx_max=0.65, dy_tol=0.030, min_val=10, max_val=55, decimal_only=True)
    rl_kg = nearest_num_right(rl_anchor, dx_max=0.60, dy_tol=0.025, min_val=3, max_val=22, decimal_only=True)
    ll_kg = nearest_num_right(ll_anchor, dx_max=0.60, dy_tol=0.025, min_val=3, max_val=22, decimal_only=True)

    # 6. ECW Ratio (direct, bar-merged token like '10.359', or ECW / TBW identity)
    ecw_rulers = {0.320, 0.340, 0.360, 0.380, 0.390, 0.400, 0.410, 0.420, 0.430, 0.440, 0.450}
    ecw_anchor = find_anchor("ecwratio", 0.0, 0.25, 0.68, 0.85)
    ecw_ratio = nearest_num_right(ecw_anchor, dx_max=0.45, dy_tol=0.035, min_val=0.31, max_val=0.45, decimal_only=True, exclude_vals=ecw_rulers)
    if ecw_ratio is None and ecw_anchor:
        for b in boxes:
            dx = b["nx"] - ecw_anchor["nx"]
            dy = abs(b["ny"] - ecw_anchor["ny"])
            if 0.02 <= dx <= 0.45 and dy <= 0.035:
                m = re.search(r"0\.[34]\d{2}", b["text"].replace(",", "."))
                if m:
                    v = float(m.group(0))
                    if v not in ecw_rulers:
                        ecw_ratio = v
                        break
    if ecw_ratio is None and ecw_l and tbw_l:
        ecw_ratio = round(ecw_l / tbw_l, 3)

    # 7. InBody Score & Weight Control
    score_anchor = find_anchor("inbodyscore", 0.55, 0.90, 0.12, 0.24)
    inbody_score = None
    if score_anchor:
        for b in boxes:
            if 0.01 <= b["ny"] - score_anchor["ny"] <= 0.06 and b["nx"] > 0.65:
                m = re.search(r"(\d{2,3})\s*/", b["text"])
                if m:
                    inbody_score = int(m.group(1))
                    break
        if inbody_score is None:
            img = cv2.imread(image_path)
            if img is not None:
                ih, iw = img.shape[:2]
                sx, sy = score_anchor["x"], score_anchor["y"]
                x1, x2 = max(0, int(sx - 0.02 * iw)), min(iw, int(sx + 0.26 * iw))
                y1, y2 = max(0, int(sy + 0.002 * ih)), min(ih, int(sy + 0.055 * ih))
                if x2 > x1 and y2 > y1:
                    roi = cv2.resize(img[y1:y2, x1:x2], None, fx=2.0, fy=2.0, interpolation=cv2.INTER_CUBIC)
                    roi_raw, _ = ocr(roi)
                    for _, rtxt, _ in (roi_raw or []):
                        m = re.search(r"(\d{2,3})\s*/", rtxt)
                        if m:
                            val = int(m.group(1))
                            if 30 <= val <= 120:
                                inbody_score = val
                                break

    target_weight_kg = nearest_num_right(find_anchor("targetweight", 0.55, 0.85, 0.20, 0.35), dx_max=0.30, min_val=30, max_val=150, decimal_only=True)
    weight_control_kg = nearest_num_right(find_anchor("weightcontrol", 0.55, 0.85, 0.22, 0.36), dx_max=0.30, min_val=-50, max_val=50, decimal_only=True)
    fat_control_kg = nearest_num_right(find_anchor("fatcontrol", 0.55, 0.85, 0.24, 0.38), dx_max=0.30, min_val=-50, max_val=50, decimal_only=True)
    muscle_control_kg = nearest_num_right(find_anchor("musclecontrol", 0.55, 0.85, 0.26, 0.40), dx_max=0.30, min_val=-20, max_val=30, decimal_only=True)

    if smi is None and ra_kg and la_kg and rl_kg and ll_kg and height_cm:
        smi = round((ra_kg + la_kg + rl_kg + ll_kg) / ((height_cm / 100.0) ** 2), 1)
    if weight_control_kg is None and target_weight_kg and weight_kg:
        weight_control_kg = round(target_weight_kg - weight_kg, 1)
    if muscle_control_kg is None and weight_control_kg is not None and fat_control_kg is not None:
        muscle_control_kg = round(weight_control_kg - fat_control_kg, 1)

    # 7.5 Segmental Fat Analysis (right column, ny ~0.45-0.62)
    def parse_seg_fat_row(keyword: str, min_ny: float, max_ny: float):
        anc = find_anchor(keyword, 0.55, 0.76, min_ny, max_ny)
        if not anc:
            return None, None
        kg_cands = []
        pct_cands = []
        for b in boxes:
            dx = b["nx"] - anc["nx"]
            dy = abs(b["ny"] - anc["ny"])
            if 0.03 <= dx <= 0.36 and dy <= 0.012:
                t = b["text"].replace(",", ".")
                if "%" in t:
                    v = first_decimal(t) or first_float(t)
                    if v is not None and 20.0 <= v <= 400.0:
                        pct_cands.append((dy, v))
                elif "kg" in t.lower() or "(" in t:
                    v = first_decimal(t) or first_float(t)
                    if v is not None and 0.1 <= v <= 60.0:
                        kg_cands.append((dy, v))
        kg_cands.sort()
        pct_cands.sort()
        return (kg_cands[0][1] if kg_cands else None), (pct_cands[0][1] if pct_cands else None)

    sf_ra_kg, sf_ra_pct = parse_seg_fat_row("rightar", 0.43, 0.56)
    sf_la_kg, sf_la_pct = parse_seg_fat_row("leftar", 0.45, 0.58)
    sf_tr_kg, sf_tr_pct = parse_seg_fat_row("trunk", 0.47, 0.60)
    sf_rl_kg, sf_rl_pct = parse_seg_fat_row("rightleg", 0.49, 0.62)
    sf_ll_kg, sf_ll_pct = parse_seg_fat_row("leftleg", 0.50, 0.64)

    # 8. Mathematical cross-checks
    checks = {}
    if ffm_kg and bmr_kcal:
        cunningham = round(370.0 + 21.6 * ffm_kg, 1)
        checks["cunningham_bmr_expected"] = cunningham
        checks["bmr_diff_kcal"] = round(bmr_kcal - cunningham, 1)
    if ffm_kg and bfm_kg and weight_kg:
        checks["weight_sum_diff_kg"] = round(weight_kg - (ffm_kg + bfm_kg), 2)
    if ecw_l and tbw_l and ecw_ratio:
        checks["ecw_ratio_calc"] = round(ecw_l / tbw_l, 3)

    return {
        "test_date": test_date,
        "height_cm": height_cm,
        "age": age,
        "sex": sex,
        "weight_kg": weight_kg,
        "smm_kg": smm_kg,
        "body_fat_mass_kg": bfm_kg,
        "pbf_pct": pbf_pct,
        "bmi": bmi,
        "ffm_kg": ffm_kg,
        "tbw_l": tbw_l,
        "icw_l": icw_l,
        "ecw_l": ecw_l,
        "ecw_ratio": ecw_ratio,
        "bmr_kcal": bmr_kcal,
        "visceral_fat_level": int(visceral_fat) if visceral_fat else None,
        "whr": whr,
        "smi": smi,
        "inbody_score": inbody_score,
        "recommended_kcal": rec_kcal,
        "target_weight_kg": target_weight_kg,
        "weight_control_kg": weight_control_kg,
        "fat_control_kg": fat_control_kg,
        "muscle_control_kg": muscle_control_kg,
        "segmental_lean": {
            "right_arm_kg": ra_kg,
            "left_arm_kg": la_kg,
            "trunk_kg": tr_kg,
            "right_leg_kg": rl_kg,
            "left_leg_kg": ll_kg,
        },
        "segmental_fat": {
            "right_arm_kg": sf_ra_kg,
            "right_arm_pct": sf_ra_pct,
            "left_arm_kg": sf_la_kg,
            "left_arm_pct": sf_la_pct,
            "trunk_kg": sf_tr_kg,
            "trunk_pct": sf_tr_pct,
            "right_leg_kg": sf_rl_kg,
            "right_leg_pct": sf_rl_pct,
            "left_leg_kg": sf_ll_kg,
            "left_leg_pct": sf_ll_pct,
        },
        "math_checks": checks,
    }


if __name__ == "__main__":
    if len(sys.argv) < 2:
        print(json.dumps({"error": "usage: parse_inbody570.py <image_path>"}))
        sys.exit(1)
    print(json.dumps(parse_inbody570(sys.argv[1]), indent=2))
