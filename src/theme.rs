use crate::state::AccentTheme;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSColor, NSFont, NSFontAttributeName, NSFontDescriptorSystemDesignRounded, NSFontWeight,
    NSFontWeightBlack, NSFontWeightBold, NSFontWeightLight, NSFontWeightMedium,
    NSFontWeightRegular, NSFontWeightSemibold, NSForegroundColorAttributeName, NSKernAttributeName,
    NSLineBreakMode, NSMutableParagraphStyle, NSParagraphStyleAttributeName, NSShadow,
    NSShadowAttributeName, NSStringDrawing, NSTextAlignment,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSDictionary, NSNumber, NSString};

#[derive(Clone, Copy)]
pub struct Rgba {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl Rgba {
    pub const fn new(r: f64, g: f64, b: f64, a: f64) -> Self {
        Self { r, g, b, a }
    }

    pub const fn with_alpha(self, a: f64) -> Self {
        Self { a, ..self }
    }

    pub fn to_ns_color(self) -> Retained<NSColor> {
        NSColor::colorWithSRGBRed_green_blue_alpha(self.r, self.g, self.b, self.a)
    }

    pub fn set_fill(self) {
        self.to_ns_color().setFill();
    }

    pub fn set_stroke(self) {
        self.to_ns_color().setStroke();
    }
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
pub struct Theme {
    pub glass_bg: Rgba,
    pub card_bg: Rgba,
    pub item_bg: Rgba,
    pub item_hover_bg: Rgba,
    pub card_border: Rgba,
    pub outer_border: Rgba,
    pub primary: Rgba,
    pub secondary: Rgba,
    pub tertiary: Rgba,
    pub accent: Rgba,
    pub accent_dim: Rgba,
    pub pill_bg: Rgba,
    pub pill_hover_bg: Rgba,
    pub danger_red: Rgba,
    pub night_mode: bool,
    pub is_ghost: bool,
}

impl Theme {
    pub fn resolve(night_mode: bool, accent: AccentTheme, opacity: f64) -> Self {
        let is_ghost = opacity < 0.35;
        if night_mode {
            let red = Rgba::new(1.0, 0.215, 0.176, 1.0);
            Self {
                glass_bg: Rgba::new(0.012, 0.002, 0.002, opacity),
                card_bg: Rgba::new(0.065, 0.012, 0.012, (opacity * 0.62).clamp(0.14, 0.72)),
                item_bg: Rgba::new(0.12, 0.022, 0.022, (opacity * 0.72).clamp(0.18, 0.80)),
                item_hover_bg: Rgba::new(0.20, 0.036, 0.036, (opacity * 0.82).clamp(0.26, 0.90)),
                card_border: Rgba::new(1.0, 0.23, 0.19, 0.14),
                outer_border: Rgba::new(1.0, 0.23, 0.19, 0.22),
                primary: red,
                secondary: Rgba::new(1.0, 0.215, 0.176, 0.62),
                tertiary: Rgba::new(1.0, 0.215, 0.176, 0.34),
                accent: red,
                accent_dim: Rgba::new(1.0, 0.215, 0.176, 0.22),
                pill_bg: Rgba::new(0.22, 0.04, 0.04, 0.65),
                pill_hover_bg: Rgba::new(0.36, 0.06, 0.06, 0.80),
                danger_red: red,
                night_mode: true,
                is_ghost,
            }
        } else {
            let (ar, ag, ab) = accent.rgb();
            let acc = Rgba::new(ar, ag, ab, 1.0);
            Self {
                // Pure deep OLED obsidian translucent black over macOS HUD vibrancy
                glass_bg: Rgba::new(0.006, 0.006, 0.008, opacity),
                card_bg: Rgba::new(0.075, 0.076, 0.084, (opacity * 0.62).clamp(0.14, 0.72)),
                item_bg: Rgba::new(0.125, 0.126, 0.138, (opacity * 0.78).clamp(0.20, 0.86)),
                item_hover_bg: Rgba::new(0.185, 0.186, 0.202, (opacity * 0.88).clamp(0.28, 0.94)),
                card_border: Rgba::new(1.0, 1.0, 1.0, if is_ghost { 0.13 } else { 0.075 }),
                outer_border: Rgba::new(1.0, 1.0, 1.0, if is_ghost { 0.24 } else { 0.15 }),
                primary: Rgba::new(0.965, 0.965, 0.975, 0.97),
                secondary: Rgba::new(0.92, 0.92, 0.96, 0.58),
                tertiary: Rgba::new(0.92, 0.92, 0.96, 0.32),
                accent: acc,
                accent_dim: Rgba::new(ar, ag, ab, 0.24),
                pill_bg: Rgba::new(1.0, 1.0, 1.0, 0.10),
                pill_hover_bg: Rgba::new(1.0, 1.0, 1.0, 0.19),
                danger_red: Rgba::new(1.0, 0.271, 0.227, 1.0),
                night_mode: false,
                is_ghost,
            }
        }
    }
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
pub enum FontDesign {
    Default,
    Rounded,
    Tabular,
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
pub enum Weight {
    Light,
    Regular,
    Medium,
    Semibold,
    Bold,
    Black,
}

impl Weight {
    fn to_ns(self) -> NSFontWeight {
        unsafe {
            match self {
                Weight::Light => NSFontWeightLight,
                Weight::Regular => NSFontWeightRegular,
                Weight::Medium => NSFontWeightMedium,
                Weight::Semibold => NSFontWeightSemibold,
                Weight::Bold => NSFontWeightBold,
                Weight::Black => NSFontWeightBlack,
            }
        }
    }
}

pub fn apple_font(size: f64, weight: Weight, design: FontDesign) -> Retained<NSFont> {
    let w = weight.to_ns();
    match design {
        FontDesign::Tabular => NSFont::monospacedDigitSystemFontOfSize_weight(size, w),
        FontDesign::Default => NSFont::systemFontOfSize_weight(size, w),
        FontDesign::Rounded => {
            let base = NSFont::systemFontOfSize_weight(size, w);
            let desc = base.fontDescriptor();
            let design_key = unsafe { NSFontDescriptorSystemDesignRounded };
            if let Some(rounded_desc) = desc.fontDescriptorWithDesign(design_key) {
                if let Some(f) = NSFont::fontWithDescriptor_size(&rounded_desc, size) {
                    return f;
                }
            }
            base
        }
    }
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
pub enum Align {
    Left,
    Center,
    Right,
}

pub fn draw_text_ex(
    text: &str,
    rect: CGRect,
    font: &NSFont,
    color: Rgba,
    align: Align,
    kern: f64,
    truncate_tail: bool,
    glow: Option<(Rgba, f64)>,
) {
    let ns_str = NSString::from_str(text);
    let ns_color = color.to_ns_color();
    let para = NSMutableParagraphStyle::new();
    para.setAlignment(match align {
        Align::Left => NSTextAlignment::Left,
        Align::Center => NSTextAlignment::Center,
        Align::Right => NSTextAlignment::Right,
    });
    if truncate_tail {
        para.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    } else {
        para.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
    }

    let kern_num = NSNumber::new_f64(kern);

    unsafe {
        let mut keys: Vec<&NSString> = vec![
            NSFontAttributeName,
            NSForegroundColorAttributeName,
            NSParagraphStyleAttributeName,
            NSKernAttributeName,
        ];
        let font_obj: &AnyObject = &*(font as *const NSFont as *const AnyObject);
        let color_obj: &AnyObject = &*(&*ns_color as *const NSColor as *const AnyObject);
        let para_obj: &AnyObject = &*(&*para as *const NSMutableParagraphStyle as *const AnyObject);
        let kern_obj: &AnyObject = &*(&*kern_num as *const NSNumber as *const AnyObject);

        let mut vals: Vec<&AnyObject> = vec![font_obj, color_obj, para_obj, kern_obj];

        let shadow_holder;
        if let Some((glow_color, blur)) = glow {
            let sh = NSShadow::new();
            sh.setShadowColor(Some(&glow_color.to_ns_color()));
            sh.setShadowBlurRadius(blur);
            sh.setShadowOffset(CGSize::new(0.0, 0.0));
            shadow_holder = sh;
            keys.push(NSShadowAttributeName);
            let sh_obj: &AnyObject = &*(&*shadow_holder as *const NSShadow as *const AnyObject);
            vals.push(sh_obj);
        }

        let attrs: Retained<NSDictionary<NSString, AnyObject>> =
            NSDictionary::from_slices(&keys, &vals);
        ns_str.drawInRect_withAttributes(rect, Some(&attrs));
    }
}

pub fn draw_text_centered_at(
    text: &str,
    cx: f64,
    cy: f64,
    w: f64,
    font: &NSFont,
    color: Rgba,
    kern: f64,
    glow: Option<(Rgba, f64)>,
) {
    let asc = font.ascender();
    let desc = font.descender().abs();
    let cap = font.capHeight();
    let line_h = (asc + desc).max(font.pointSize() * 1.18);
    let cap_mid_from_top = asc - cap * 0.5;
    let y = cy - cap_mid_from_top;
    let rect = CGRect::new(CGPoint::new(cx - w * 0.5, y), CGSize::new(w, line_h * 1.15));
    draw_text_ex(text, rect, font, color, Align::Center, kern, true, glow);
}

pub fn draw_text_left_mid(
    text: &str,
    x: f64,
    cy: f64,
    w: f64,
    font: &NSFont,
    color: Rgba,
    kern: f64,
) {
    let asc = font.ascender();
    let desc = font.descender().abs();
    let cap = font.capHeight();
    let line_h = (asc + desc).max(font.pointSize() * 1.18);
    let cap_mid_from_top = asc - cap * 0.5;
    let y = cy - cap_mid_from_top - font.pointSize() * 0.08;
    let rect = CGRect::new(CGPoint::new(x, y), CGSize::new(w, line_h * 1.15));
    draw_text_ex(text, rect, font, color, Align::Left, kern, true, None);
}

pub fn draw_text_right_mid(
    text: &str,
    right_x: f64,
    cy: f64,
    w: f64,
    font: &NSFont,
    color: Rgba,
    kern: f64,
) {
    let asc = font.ascender();
    let desc = font.descender().abs();
    let cap = font.capHeight();
    let line_h = (asc + desc).max(font.pointSize() * 1.18);
    let cap_mid_from_top = asc - cap * 0.5;
    let y = cy - cap_mid_from_top - font.pointSize() * 0.08;
    let rect = CGRect::new(CGPoint::new(right_x - w, y), CGSize::new(w, line_h * 1.15));
    draw_text_ex(text, rect, font, color, Align::Right, kern, true, None);
}
