//! M3 Expressive 可复用组件：填充 / 色调 / 描边按钮、图标按钮、复选框、
//! 文本输入框、状态胶囊、线性进度条。全部带状态层缓动与按压反馈。

use downloader_core::domain::{TaskSnapshot, TaskState};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke};

use crate::theme::{self, shape, text, Palette};

use super::super::DownloaderApp;

impl DownloaderApp {
    pub(crate) fn render_status_badge(&self, ui: &mut egui::Ui, p: &Palette, task: &TaskSnapshot) {
        let label = self.state_label(task.state);
        let (bg, fg) = p.state_container(task.state);
        let font = theme::bold_font(text::LABEL_SMALL);
        let galley = ui
            .painter()
            .layout_no_wrap(label.to_string(), font.clone(), fg);
        let h = 26.0;
        let w = galley.size().x + 26.0;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same((h * 0.5) as u8), bg);
        painter.circle_filled(egui::pos2(rect.left() + 11.0, rect.center().y), 3.2, fg);
        painter.galley(
            egui::pos2(rect.left() + 18.0, rect.center().y - galley.size().y * 0.5),
            galley,
            fg,
        );
    }
}

/// 按钮视觉类型
#[derive(Clone, Copy)]
enum BtnKind {
    /// 填充主色按钮
    Filled,
    /// 色调容器按钮
    Tonal,
    /// 描边按钮
    Outlined,
}

fn draw_button(
    ui: &mut egui::Ui,
    p: &Palette,
    text_str: &str,
    height: f32,
    bg: Color32,
    fg: Color32,
    kind: BtnKind,
) -> egui::Response {
    let size = if height >= 40.0 {
        text::LABEL
    } else {
        text::LABEL_MEDIUM
    };
    let font = theme::bold_font(size);
    let galley = ui
        .painter()
        .layout_no_wrap(text_str.to_string(), font.clone(), fg);
    let pad_x = if height >= 40.0 { 22.0 } else { 16.0 };
    let w = (galley.size().x + pad_x * 2.0).max(height * 1.6);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(w, height), Sense::click());
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("hover"), hovered, 0.15);
    let press_t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("press"), pressed, 0.07);

    // M3 Expressive 按压时略微收缩 + 状态层叠加
    let scale = 1.0 - 0.035 * press_t;
    let r = Rect::from_center_size(rect.center(), rect.size() * scale);
    let radius = CornerRadius::same((height * 0.5) as u8);
    let painter = ui.painter();

    match kind {
        BtnKind::Filled => {
            let fill = theme::mix(theme::mix(bg, fg, 0.10 * hover_t), fg, 0.08 * press_t);
            painter.rect_filled(r, radius, fill);
        }
        BtnKind::Tonal => {
            let fill = theme::mix(bg, fg, 0.09 * hover_t + 0.08 * press_t);
            painter.rect_filled(r, radius, fill);
        }
        BtnKind::Outlined => {
            if hover_t > 0.01 {
                painter.rect_filled(
                    r,
                    radius,
                    theme::with_alpha(p.primary, (14.0 * hover_t) as u8),
                );
            }
            painter.rect_stroke(
                r,
                radius,
                Stroke::new(1.2_f32, theme::mix(p.outline, p.primary, hover_t)),
                egui::StrokeKind::Inside,
            );
        }
    }
    painter.text(r.center(), Align2::CENTER_CENTER, text_str, font, fg);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// 主操作按钮（M3 Filled Button，主色填充 + 胶囊圆角）
pub(super) fn filled_button(
    ui: &mut egui::Ui,
    p: &Palette,
    text_str: &str,
    height: f32,
) -> egui::Response {
    draw_button(
        ui,
        p,
        text_str,
        height,
        p.primary,
        p.on_primary,
        BtnKind::Filled,
    )
}

/// 色调按钮（M3 Tonal Button，用于次要操作）
pub(super) fn tonal_button(
    ui: &mut egui::Ui,
    p: &Palette,
    text_str: &str,
    height: f32,
) -> egui::Response {
    draw_button(
        ui,
        p,
        text_str,
        height,
        p.secondary_container,
        p.on_secondary_container,
        BtnKind::Tonal,
    )
}

/// 语义色调按钮（容器背景 + 容器前景）
pub(super) fn tone_button(
    ui: &mut egui::Ui,
    p: &Palette,
    text_str: &str,
    bg: Color32,
    fg: Color32,
    height: f32,
) -> egui::Response {
    draw_button(ui, p, text_str, height, bg, fg, BtnKind::Tonal)
}

/// 描边按钮（M3 Outlined Button）
pub(super) fn outlined_button(
    ui: &mut egui::Ui,
    p: &Palette,
    text_str: &str,
    height: f32,
) -> egui::Response {
    draw_button(
        ui,
        p,
        text_str,
        height,
        Color32::TRANSPARENT,
        p.primary,
        BtnKind::Outlined,
    )
}

/// 圆形图标按钮（M3 Icon Button，带状态层与按压反馈）
pub(super) fn icon_button(
    ui: &mut egui::Ui,
    p: &Palette,
    glyph: &str,
    color: Color32,
) -> egui::Response {
    icon_button_sized(ui, p, glyph, color, 36.0)
}

pub(super) fn icon_button_sized(
    ui: &mut egui::Ui,
    p: &Palette,
    glyph: &str,
    color: Color32,
    size: f32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), Sense::click());
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("hover"), hovered, 0.15);
    let press_t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("press"), pressed, 0.07);
    let r = Rect::from_center_size(rect.center(), rect.size() * (1.0 - 0.04 * press_t));
    let painter = ui.painter();
    if hover_t > 0.01 {
        painter.rect_filled(
            r,
            CornerRadius::same((size * 0.5) as u8),
            theme::with_alpha(color, (30.0 * hover_t + 12.0 * press_t) as u8),
        );
    }
    let glyph_color = if hovered { color } else { p.on_surface_variant };
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        FontId::new(size * 0.46, egui::FontFamily::Proportional),
        if color == p.on_surface_variant {
            glyph_color
        } else {
            color
        },
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// M3 复选框（自绘圆角方框 + 勾选动画，可带文字标签）
pub(super) fn checkbox(
    ui: &mut egui::Ui,
    p: &Palette,
    checked: &mut bool,
    label: &str,
) -> egui::Response {
    checkbox_impl(ui, p, checked, label, false)
}

/// 触控友好的复选框：整体点击区域 44×44（Android 触控目标），方框 22px
pub(super) fn checkbox_touch(
    ui: &mut egui::Ui,
    p: &Palette,
    checked: &mut bool,
    label: &str,
) -> egui::Response {
    checkbox_impl(ui, p, checked, label, true)
}

fn checkbox_impl(
    ui: &mut egui::Ui,
    p: &Palette,
    checked: &mut bool,
    label: &str,
    touch: bool,
) -> egui::Response {
    let font = theme::font(if touch { 13.5 } else { text::BODY });
    let box_size = if touch { 22.0 } else { 20.0 };
    let base_height = if touch { 44.0 } else { 28.0 };
    let label_galley = if label.is_empty() {
        None
    } else if touch {
        // 触控复选框：长译文允许在可用宽度内换行，避免撑宽弹窗
        let max_w = (ui.available_width() - base_height - 8.0).max(60.0);
        Some(
            ui.painter()
                .layout(label.to_string(), font.clone(), p.on_surface, max_w),
        )
    } else {
        Some(
            ui.painter()
                .layout_no_wrap(label.to_string(), font.clone(), p.on_surface),
        )
    };
    let height = if touch {
        label_galley
            .as_ref()
            .map(|g| (g.size().y + 14.0).max(base_height))
            .unwrap_or(base_height)
    } else {
        base_height
    };
    let label_w = label_galley.as_ref().map(|g| g.size().x).unwrap_or(0.0);
    let (width, label_x) = if touch {
        if label.is_empty() {
            (height, 0.0)
        } else {
            (ui.available_width().max(base_height), base_height + 2.0)
        }
    } else {
        let slot = box_size + 2.0;
        let gap = if label_galley.is_some() { 8.0 } else { 0.0 };
        (slot + gap + label_w + 2.0, slot + gap)
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), Sense::click());
    if response.clicked() {
        *checked = !*checked;
    }
    let hovered = response.hovered();
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("hover"), hovered, 0.15);
    let check_t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("check"), *checked, 0.12);
    let painter = ui.painter();
    let center_x = if touch {
        rect.left() + height * 0.5
    } else {
        rect.left() + 2.0 + box_size * 0.5
    };
    let center = egui::pos2(center_x, rect.center().y);

    // 状态层
    if hover_t > 0.01 {
        painter.circle_filled(
            center,
            box_size * (if touch { 1.05 } else { 0.95 }),
            theme::with_alpha(p.primary, (26.0 * hover_t) as u8),
        );
    }
    let box_rect = Rect::from_center_size(center, egui::vec2(box_size, box_size));
    let radius = CornerRadius::same(shape::XS);
    if *checked {
        let fill = theme::mix(p.primary, p.on_primary, 0.08 * hover_t);
        painter.rect_filled(box_rect, radius, fill);
        painter.text(
            box_rect.center(),
            Align2::CENTER_CENTER,
            "✓",
            theme::bold_font(box_size * 0.7),
            theme::with_alpha(p.on_primary, (255.0 * check_t.clamp(0.35, 1.0)) as u8),
        );
    } else {
        painter.rect_stroke(
            box_rect,
            radius,
            Stroke::new(
                2.0_f32,
                theme::mix(p.on_surface_variant, p.primary, hover_t),
            ),
            egui::StrokeKind::Inside,
        );
    }
    if let Some(galley) = label_galley {
        painter.galley(
            egui::pos2(
                rect.left() + label_x,
                rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            p.on_surface,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// 触控友好的回收站按钮：自绘垃圾桶图标，44×44 点击区域
pub(super) fn trash_button(ui: &mut egui::Ui, p: &Palette, size: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(size, size), Sense::click());
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("hover"), hovered, 0.15);
    let press_t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("press"), pressed, 0.07);
    let painter = ui.painter();
    if hover_t > 0.01 {
        painter.circle_filled(
            rect.center(),
            size * 0.46,
            theme::with_alpha(p.error, (26.0 * hover_t + 10.0 * press_t) as u8),
        );
    }
    let col = if hovered {
        p.error
    } else {
        p.on_surface_variant
    };
    let c = rect.center();
    let k = size / 44.0;
    let stroke = Stroke::new(1.9_f32 * k.max(0.9), col);
    // 桶盖与提手
    painter.line_segment(
        [
            c + egui::vec2(-8.0 * k, -6.5 * k),
            c + egui::vec2(8.0 * k, -6.5 * k),
        ],
        stroke,
    );
    painter.line_segment(
        [
            c + egui::vec2(-3.0 * k, -9.0 * k),
            c + egui::vec2(3.0 * k, -9.0 * k),
        ],
        stroke,
    );
    // 桶身
    let body = egui::Rect::from_min_max(
        c + egui::vec2(-5.5 * k, -4.0 * k),
        c + egui::vec2(5.5 * k, 8.0 * k),
    );
    painter.rect_stroke(
        body,
        CornerRadius::same((2.5 * k) as u8),
        stroke,
        egui::StrokeKind::Inside,
    );
    // 桶身竖线
    for dx in [-2.2_f32, 2.2] {
        painter.line_segment(
            [c + egui::vec2(dx * k, -k), c + egui::vec2(dx * k, 5.0 * k)],
            stroke,
        );
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// 带边框的输入框（M3 Filled Text Field：容器色填充 + 聚焦描边）
pub(super) fn text_input(
    ui: &mut egui::Ui,
    p: &Palette,
    value: &mut String,
    hint: &str,
    outer_width: f32,
) -> egui::Response {
    text_input_with(ui, p, value, hint, outer_width, true)
}

/// 路径类输入框：初始光标位于开头，避免长路径只显示末尾
pub(super) fn path_input(
    ui: &mut egui::Ui,
    p: &Palette,
    value: &mut String,
    hint: &str,
    outer_width: f32,
) -> egui::Response {
    text_input_with(ui, p, value, hint, outer_width, false)
}

fn text_input_with(
    ui: &mut egui::Ui,
    p: &Palette,
    value: &mut String,
    hint: &str,
    outer_width: f32,
    cursor_at_end: bool,
) -> egui::Response {
    let radius = CornerRadius::same(shape::MD);
    let frame = egui::Frame::new()
        .fill(p.surface_container_highest)
        .stroke(Stroke::new(
            1.0_f32,
            theme::with_alpha(p.outline_variant, 120),
        ))
        .corner_radius(radius)
        .inner_margin(egui::Margin::symmetric(14, 11));
    let inner_w = (outer_width - 28.0).max(24.0);
    let out = frame.show(ui, |ui| {
        ui.set_width(inner_w);
        ui.add(
            egui::TextEdit::singleline(value)
                .hint_text(theme::regular(
                    text::BODY,
                    hint,
                    p.on_surface_variant.gamma_multiply(0.75),
                ))
                .desired_width(f32::INFINITY)
                .frame(false)
                .cursor_at_end(cursor_at_end)
                .font(theme::font(text::BODY))
                .text_color(p.on_surface),
        )
    });
    let resp = out.inner;
    if resp.has_focus() {
        ui.painter().rect_stroke(
            out.response.rect,
            radius,
            Stroke::new(2.0_f32, p.primary),
            egui::StrokeKind::Inside,
        );
    }
    resp
}

/// 自绘 M3 线性进度条（全圆角轨道 + 渐变指示条 + 末端停止点）
pub(super) fn draw_progress_bar(
    ui: &mut egui::Ui,
    progress: f32,
    p: &Palette,
    state: TaskState,
    width: f32,
) {
    let height = 10.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), Sense::hover());
    let painter = ui.painter();
    let radius = CornerRadius::same((height * 0.5) as u8);
    painter.rect_filled(rect, radius, p.progress_track());

    let progress = progress.clamp(0.0, 1.0);
    if progress > 0.0 {
        let w = (rect.width() * progress).max(height);
        let fill_rect = Rect::from_min_size(rect.min, egui::vec2(w, rect.height()));
        let color = p.state_color(state);
        // 下载中：主色到第三色的小幅渐变，更有 M3 Expressive 的活力
        if state == TaskState::Downloading {
            let end = theme::mix(color, p.tertiary, 0.55);
            let mut mesh = egui::Mesh::default();
            let r = height * 0.5;
            // 用两段渐变矩形近似圆角渐变条
            let left = fill_rect.left();
            let right = fill_rect.right();
            let c_left = color;
            let c_right = end;
            mesh.colored_vertex(egui::pos2(left, fill_rect.top()), c_left);
            mesh.colored_vertex(egui::pos2(right, fill_rect.top()), c_right);
            mesh.colored_vertex(egui::pos2(left, fill_rect.bottom()), c_left);
            mesh.colored_vertex(egui::pos2(right, fill_rect.bottom()), c_right);
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(1, 3, 2);
            painter.add(egui::Shape::mesh(mesh));
            // 两端圆角补丁（避免渐变条出现直角）
            if fill_rect.width() >= height {
                painter.circle_filled(egui::pos2(left + r, fill_rect.center().y), r, c_left);
                painter.circle_filled(egui::pos2(right - r, fill_rect.center().y), r, c_right);
            }
        } else {
            painter.rect_filled(fill_rect, radius, color);
        }
    }
    // M3 线性进度条末端停止点
    painter.circle_filled(
        egui::pos2(rect.right() - 4.0, rect.center().y),
        2.0,
        p.on_surface_variant,
    );
}
