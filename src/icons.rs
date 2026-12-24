use crate::theme::Rgba;
use objc2_app_kit::{NSBezierPath, NSLineCapStyle, NSLineJoinStyle};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use std::f64::consts::{FRAC_PI_2, TAU};

pub fn fill_rounded_rect(x: f64, y: f64, w: f64, h: f64, r: f64, color: Rgba) {
    let rect = CGRect::new(CGPoint::new(x, y), CGSize::new(w, h));
    let path = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect, r, r);
    color.set_fill();
    path.fill();
}

pub fn stroke_rounded_rect(x: f64, y: f64, w: f64, h: f64, r: f64, width: f64, color: Rgba) {
    let rect = CGRect::new(CGPoint::new(x, y), CGSize::new(w, h));
    let path = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect, r, r);
    path.setLineWidth(width);
    color.set_stroke();
    path.stroke();
}

pub fn fill_circle(cx: f64, cy: f64, radius: f64, color: Rgba) {
    let rect = CGRect::new(
        CGPoint::new(cx - radius, cy - radius),
        CGSize::new(radius * 2.0, radius * 2.0),
    );
    let path = NSBezierPath::bezierPathWithOvalInRect(rect);
    color.set_fill();
    path.fill();
}

pub fn stroke_circle(cx: f64, cy: f64, radius: f64, width: f64, color: Rgba) {
    let rect = CGRect::new(
        CGPoint::new(cx - radius, cy - radius),
        CGSize::new(radius * 2.0, radius * 2.0),
    );
    let path = NSBezierPath::bezierPathWithOvalInRect(rect);
    path.setLineWidth(width);
    color.set_stroke();
    path.stroke();
}

pub fn draw_line(x1: f64, y1: f64, x2: f64, y2: f64, width: f64, color: Rgba) {
    let path = NSBezierPath::bezierPath();
    path.setLineWidth(width);
    path.setLineCapStyle(NSLineCapStyle::Round);
    path.moveToPoint(CGPoint::new(x1, y1));
    path.lineToPoint(CGPoint::new(x2, y2));
    color.set_stroke();
    path.stroke();
}

/// Pure vector Crescent Moon (identical to StandBy Timer Night Mode icon)
pub fn draw_moon(cx: f64, cy: f64, size: f64, color: Rgba, filled: bool) {
    let r = size * 0.43;
    let dx = r * 0.48;
    let dy = -r * 0.28;
    let r_in = r * 0.84;

    let d = (dx * dx + dy * dy).sqrt();
    let a = (r * r - r_in * r_in + d * d) / (2.0 * d);
    let h = (r * r - a * a).max(0.0).sqrt();
    let xm = cx + a * dx / d;
    let ym = cy + a * dy / d;
    let ix1 = xm + h * (-dy / d);
    let iy1 = ym + h * (dx / d);
    let ix2 = xm - h * (-dy / d);
    let iy2 = ym - h * (dx / d);

    let icx = cx + dx;
    let icy = cy + dy;

    let norm = |mut ang: f64| {
        while ang < 0.0 {
            ang += TAU;
        }
        while ang >= TAU {
            ang -= TAU;
        }
        ang
    };
    let o1 = norm((iy1 - cy).atan2(ix1 - cx));
    let mut o2 = norm((iy2 - cy).atan2(ix2 - cx));
    let md = norm((-dy).atan2(-dx));
    let ccw_contains = if o2 >= o1 {
        md >= o1 && md <= o2
    } else {
        md >= o1 || md <= o2
    };
    if ccw_contains {
        if o2 < o1 {
            o2 += TAU;
        }
    } else if o2 > o1 {
        o2 -= TAU;
    }

    let path = NSBezierPath::bezierPath();
    path.setLineWidth((size * 0.13).max(1.2));
    path.setLineCapStyle(NSLineCapStyle::Round);
    path.setLineJoinStyle(NSLineJoinStyle::Round);

    let steps = 24;
    for i in 0..=steps {
        let ang = o1 + (i as f64 / steps as f64) * (o2 - o1);
        let pt = CGPoint::new(cx + r * ang.cos(), cy + r * ang.sin());
        if i == 0 {
            path.moveToPoint(pt);
        } else {
            path.lineToPoint(pt);
        }
    }

    let i2 = norm((iy2 - icy).atan2(ix2 - icx));
    let mut i1 = norm((iy1 - icy).atan2(ix1 - icx));
    let mut diff = i1 - i2;
    if diff > std::f64::consts::PI {
        diff -= TAU;
    } else if diff < -std::f64::consts::PI {
        diff += TAU;
    }
    i1 = i2 + diff;
    for i in 1..=steps {
        let ang = i2 + (i as f64 / steps as f64) * (i1 - i2);
        path.lineToPoint(CGPoint::new(icx + r_in * ang.cos(), icy + r_in * ang.sin()));
    }
    path.closePath();

    if filled {
        color.set_fill();
        path.fill();
    } else {
        color.set_stroke();
        path.stroke();
    }
}

/// Pure vector Opacity / Ghost icon (half-filled circle matching StandBy Timer)
pub fn draw_opacity_icon(cx: f64, cy: f64, size: f64, color: Rgba) {
    let r = size * 0.42;
    stroke_circle(cx, cy, r, (size * 0.13).max(1.2), color);
    let path = NSBezierPath::bezierPath();
    let steps = 16;
    for i in 0..=steps {
        let a = FRAC_PI_2 + (i as f64 / steps as f64) * std::f64::consts::PI;
        let pt = CGPoint::new(cx + r * a.cos(), cy + r * a.sin());
        if i == 0 {
            path.moveToPoint(pt);
        } else {
            path.lineToPoint(pt);
        }
    }
    path.closePath();
    color.set_fill();
    path.fill();
}

/// Pure vector Resize / Pill corners icon
pub fn draw_size_icon(cx: f64, cy: f64, size: f64, color: Rgba) {
    let d = size * 0.38;
    let arm = size * 0.28;
    let lw = (size * 0.13).max(1.2);
    let path = NSBezierPath::bezierPath();
    path.setLineWidth(lw);
    path.setLineCapStyle(NSLineCapStyle::Round);
    path.setLineJoinStyle(NSLineJoinStyle::Round);

    path.moveToPoint(CGPoint::new(cx + d - arm, cy - d));
    path.lineToPoint(CGPoint::new(cx + d, cy - d));
    path.lineToPoint(CGPoint::new(cx + d, cy - d + arm));

    path.moveToPoint(CGPoint::new(cx - d + arm, cy + d));
    path.lineToPoint(CGPoint::new(cx - d, cy + d));
    path.lineToPoint(CGPoint::new(cx - d, cy + d - arm));

    color.set_stroke();
    path.stroke();
}

/// Pure vector Speaker / Mute icon (identical to StandBy Timer)
pub fn draw_sound_icon(cx: f64, cy: f64, size: f64, color: Rgba, enabled: bool) {
    let s = size * 0.44;
    let path = NSBezierPath::bezierPath();
    path.setLineJoinStyle(NSLineJoinStyle::Round);
    path.moveToPoint(CGPoint::new(cx - s * 0.85, cy - s * 0.35));
    path.lineToPoint(CGPoint::new(cx - s * 0.35, cy - s * 0.35));
    path.lineToPoint(CGPoint::new(cx + s * 0.18, cy - s * 0.82));
    path.lineToPoint(CGPoint::new(cx + s * 0.18, cy + s * 0.82));
    path.lineToPoint(CGPoint::new(cx - s * 0.35, cy + s * 0.35));
    path.lineToPoint(CGPoint::new(cx - s * 0.85, cy + s * 0.35));
    path.closePath();
    color.set_fill();
    path.fill();

    let lw = (size * 0.12).max(1.1);
    if enabled {
        let wave = NSBezierPath::bezierPath();
        wave.setLineWidth(lw);
        wave.setLineCapStyle(NSLineCapStyle::Round);
        let r = s * 0.52;
        for i in 0..=10 {
            let a = -0.65 + (i as f64 / 10.0) * 1.30;
            let pt = CGPoint::new(cx + s * 0.32 + r * a.cos(), cy + r * a.sin());
            if i == 0 {
                wave.moveToPoint(pt);
            } else {
                wave.lineToPoint(pt);
            }
        }
        color.set_stroke();
        wave.stroke();
    } else {
        draw_line(
            cx + s * 0.40,
            cy - s * 0.36,
            cx + s * 0.92,
            cy + s * 0.36,
            lw,
            color,
        );
        draw_line(
            cx + s * 0.92,
            cy - s * 0.36,
            cx + s * 0.40,
            cy + s * 0.36,
            lw,
            color,
        );
    }
}

/// Pure vector Close 'x' icon
pub fn draw_close_icon(cx: f64, cy: f64, size: f64, color: Rgba) {
    let d = size * 0.32;
    let lw = (size * 0.14).max(1.25);
    draw_line(cx - d, cy - d, cx + d, cy + d, lw, color);
    draw_line(cx + d, cy - d, cx - d, cy + d, lw, color);
}

/// Pure vector Plus '+' icon
pub fn draw_plus_icon(cx: f64, cy: f64, size: f64, color: Rgba) {
    let d = size * 0.36;
    let lw = (size * 0.15).max(1.35);
    draw_line(cx - d, cy, cx + d, cy, lw, color);
    draw_line(cx, cy - d, cx, cy + d, lw, color);
}

/// Pure vector Checkmark icon (for Focus view Complete circle)
pub fn draw_check_icon(cx: f64, cy: f64, size: f64, color: Rgba) {
    let path = NSBezierPath::bezierPath();
    path.setLineWidth((size * 0.14).max(2.2));
    path.setLineCapStyle(NSLineCapStyle::Round);
    path.setLineJoinStyle(NSLineJoinStyle::Round);
    path.moveToPoint(CGPoint::new(cx - size * 0.34, cy + size * 0.02));
    path.lineToPoint(CGPoint::new(cx - size * 0.08, cy + size * 0.28));
    path.lineToPoint(CGPoint::new(cx + size * 0.36, cy - size * 0.26));
    color.set_stroke();
    path.stroke();
}

/// Pure vector Forward Arrow icon (for Focus view Next/Swap circle)
pub fn draw_arrow_right(cx: f64, cy: f64, size: f64, color: Rgba) {
    let lw = (size * 0.12).max(2.0);
    let path = NSBezierPath::bezierPath();
    path.setLineWidth(lw);
    path.setLineCapStyle(NSLineCapStyle::Round);
    path.setLineJoinStyle(NSLineJoinStyle::Round);
    path.moveToPoint(CGPoint::new(cx - size * 0.32, cy));
    path.lineToPoint(CGPoint::new(cx + size * 0.30, cy));
    path.moveToPoint(CGPoint::new(cx + size * 0.06, cy - size * 0.24));
    path.lineToPoint(CGPoint::new(cx + size * 0.32, cy));
    path.lineToPoint(CGPoint::new(cx + size * 0.06, cy + size * 0.24));
    color.set_stroke();
    path.stroke();
}

/// Pure vector Pill minimize icon (sleek capsule outline)
pub fn draw_pill_icon(cx: f64, cy: f64, size: f64, color: Rgba) {
    let w = size * 0.92;
    let h = size * 0.44;
    stroke_rounded_rect(
        cx - w * 0.5,
        cy - h * 0.5,
        w,
        h,
        h * 0.5,
        (size * 0.12).max(1.2),
        color,
    );
}
