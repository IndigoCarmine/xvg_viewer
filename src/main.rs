use eframe::egui;
use std::collections::VecDeque;
use chrono::Local;

const MAX_LOGS: usize = 100;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct DataPoint {
    x: f64,
    y: f64,
}

struct PlotterApp {
    data_points: Vec<DataPoint>,
    logs: VecDeque<String>,
    zoom_level: f64,
    pan_x: f64,
    pan_y: f64,
    last_mouse_pos: (f32, f32),
    is_dragging: bool,
    filename: String,
}

impl Default for PlotterApp {
    fn default() -> Self {
        let mut app = Self {
            data_points: Vec::new(),
            logs: VecDeque::new(),
            zoom_level: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            last_mouse_pos: (0.0, 0.0),
            is_dragging: false,
            filename: String::from("No file loaded"),
        };
        app.add_log("Application started");
        app.add_sample_data();
        app
    }
}

impl PlotterApp {
    fn add_log(&mut self, message: &str) {
        let timestamp = Local::now().format("%H:%M:%S").to_string();
        let log_entry = format!("[{}] {}", timestamp, message);
        
        if self.logs.len() >= MAX_LOGS {
            self.logs.pop_front();
        }
        self.logs.push_back(log_entry);
    }

    fn add_sample_data(&mut self) {
        self.data_points.clear();
        for i in 0..100 {
            let x = i as f64 * 0.1;
            let y = (x * 0.5).sin() * 10.0 + (x * 0.1).cos() * 5.0;
            self.data_points.push(DataPoint { x, y });
        }
        self.add_log("Sample data loaded");
    }

    fn load_csv(&mut self, content: &str) {
        self.data_points.clear();
        let mut count = 0;
        
        for line in content.lines().skip(1) {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            
            let parts: Vec<&str> = line.split(',').collect();
            if parts.len() >= 2 {
                if let (Ok(x), Ok(y)) = (parts[0].trim().parse::<f64>(), parts[1].trim().parse::<f64>()) {
                    self.data_points.push(DataPoint { x, y });
                    count += 1;
                }
            }
        }
        
        self.add_log(&format!("Loaded {} data points from {}", count, self.filename));
        self.zoom_level = 1.0;
        self.pan_x = 0.0;
        self.pan_y = 0.0;
    }

    fn load_xvg(&mut self, content: &str) {
        self.data_points.clear();
        let mut count = 0;
        let mut in_data = false;
        
        for line in content.lines() {
            let line = line.trim();
            
            // Skip comments and metadata
            if line.starts_with('#') || line.starts_with('@') {
                if line.starts_with("@    xaxis") {
                    if let Some(label) = line.split("label").nth(1) {
                        self.add_log(&format!("X-axis: {}", label.trim_matches(|c| c == '"' || c == ' ')));
                    }
                } else if line.starts_with("@    yaxis") {
                    if let Some(label) = line.split("label").nth(1) {
                        self.add_log(&format!("Y-axis: {}", label.trim_matches(|c| c == '"' || c == ' ')));
                    }
                }
                continue;
            }
            
            if line.is_empty() {
                continue;
            }
            
            // Try to parse as data
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 2 {
                if let (Ok(x), Ok(y)) = (parts[0].parse::<f64>(), parts[1].parse::<f64>()) {
                    self.data_points.push(DataPoint { x, y });
                    count += 1;
                    in_data = true;
                }
            } else if in_data && parts.len() < 2 {
                // End of data section
                break;
            }
        }
        
        self.add_log(&format!("Loaded {} data points from {}", count, self.filename));
        self.zoom_level = 1.0;
        self.pan_x = 0.0;
        self.pan_y = 0.0;
    }

    fn get_data_bounds(&self) -> (f64, f64, f64, f64) {
        if self.data_points.is_empty() {
            return (0.0, 10.0, 0.0, 10.0);
        }
        
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        
        for point in &self.data_points {
            min_x = min_x.min(point.x);
            max_x = max_x.max(point.x);
            min_y = min_y.min(point.y);
            max_y = max_y.max(point.y);
        }
        
        let x_pad = (max_x - min_x) * 0.1;
        let y_pad = (max_y - min_y) * 0.1;
        
        (
            min_x - x_pad,
            max_x + x_pad,
            min_y - y_pad,
            max_y + y_pad,
        )
    }

    fn screen_to_data(&self, screen_x: f32, screen_y: f32, plot_rect: egui::Rect) -> (f64, f64) {
        let (data_min_x, data_max_x, data_min_y, data_max_y) = self.get_data_bounds();
        
        let data_width = data_max_x - data_min_x;
        let data_height = data_max_y - data_min_y;
        
        let plot_width = plot_rect.width();
        let plot_height = plot_rect.height();
        
        let norm_x = (screen_x - plot_rect.left()) / plot_width;
        let norm_y = (plot_rect.bottom() - screen_y) / plot_height;
        
        let data_x = data_min_x + norm_x as f64 * data_width / self.zoom_level + self.pan_x;
        let data_y = data_min_y + norm_y as f64 * data_height / self.zoom_level + self.pan_y;
        
        (data_x, data_y)
    }
}

impl eframe::App for PlotterApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("📊 XVG Viewer - Simple Plotter");
            
            ui.horizontal(|ui| {
                if ui.button("📂 Load Sample Data").clicked() {
                    self.add_sample_data();
                }
                if ui.button("🔍 Reset View").clicked() {
                    self.zoom_level = 1.0;
                    self.pan_x = 0.0;
                    self.pan_y = 0.0;
                    self.add_log("View reset");
                }
                ui.label(format!("📄 {}", self.filename));
            });
            
            ui.separator();
            
            let plot_height = 350.0;
            let plot_area = ui.available_rect_before_wrap();
            let plot_rect = egui::Rect::from_min_size(
                plot_area.min,
                egui::vec2(plot_area.width(), plot_height),
            );
            
            // Handle mouse events in plot area
            if ui.rect_contains_pointer(plot_rect) {
                if let Some(pointer_pos) = ctx.pointer_interact_pos() {
                    let mouse_pos = (pointer_pos.x, pointer_pos.y);
                    
                    // Mouse wheel zoom
                    let scroll = ctx.input(|i| i.raw_scroll_delta.y);
                    if scroll != 0.0 {
                        let zoom_factor = 1.1;
                        if scroll > 0.0 {
                            self.zoom_level *= zoom_factor;
                        } else {
                            self.zoom_level /= zoom_factor;
                        }
                        self.zoom_level = self.zoom_level.clamp(0.5, 50.0);
                        let (data_x, data_y) = self.screen_to_data(mouse_pos.0, mouse_pos.1, plot_rect);
                        self.add_log(&format!("Zoomed to {:.2}x at ({:.2}, {:.2})", self.zoom_level, data_x, data_y));
                    }
                    
                    // Mouse drag panning
                    if ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Primary)) {
                        if !self.is_dragging {
                            self.last_mouse_pos = mouse_pos;
                            self.is_dragging = true;
                        }
                    } else {
                        self.is_dragging = false;
                    }
                    
                    if self.is_dragging && self.last_mouse_pos != mouse_pos {
                        let delta_x = (self.last_mouse_pos.0 - mouse_pos.0) as f64;
                        let delta_y = (mouse_pos.1 - self.last_mouse_pos.1) as f64;
                        
                        let (min_x, max_x, min_y, max_y) = self.get_data_bounds();
                        let data_width = (max_x - min_x) / self.zoom_level;
                        let data_height = (max_y - min_y) / self.zoom_level;
                        
                        self.pan_x += delta_x / plot_rect.width() as f64 * data_width;
                        self.pan_y += delta_y / plot_rect.height() as f64 * data_height;
                        
                        self.last_mouse_pos = mouse_pos;
                    }
                }
            }
            
            // Draw plot background
            let painter = ui.painter();
            painter.rect_filled(plot_rect, 0.0, egui::Color32::from_rgb(30, 30, 35));
            painter.rect_stroke(plot_rect, 0.0, egui::Stroke::new(1.0, egui::Color32::from_rgb(200, 200, 200)));
            
            // Draw grid and data
            if !self.data_points.is_empty() {
                let (data_min_x, data_max_x, data_min_y, data_max_y) = self.get_data_bounds();
                let data_width = data_max_x - data_min_x;
                let data_height = data_max_y - data_min_y;
                
                let plot_width = plot_rect.width();
                let plot_height = plot_rect.height();
                
                let grid_color = egui::Color32::from_rgb(60, 60, 70);
                let data_to_screen = |data_x: f64, data_y: f64| {
                    let norm_x = ((data_x - data_min_x - self.pan_x) * self.zoom_level / data_width).clamp(0.0, 1.0);
                    let norm_y = ((data_y - data_min_y - self.pan_y) * self.zoom_level / data_height).clamp(0.0, 1.0);
                    egui::pos2(
                        plot_rect.left() + norm_x as f32 * plot_width,
                        plot_rect.bottom() - norm_y as f32 * plot_height,
                    )
                };
                
                // Draw grid
                for i in 0..=5 {
                    let x = data_min_x + (data_width / 5.0) * i as f64;
                    let y_start = data_to_screen(x, data_min_y);
                    let y_end = data_to_screen(x, data_max_y);
                    painter.line_segment([y_start, y_end], egui::Stroke::new(0.5, grid_color));
                }
                
                // Draw data points and lines
                let point_color = egui::Color32::from_rgb(100, 200, 255);
                let line_color = egui::Color32::from_rgb(150, 200, 255);
                
                for i in 0..self.data_points.len() {
                    let point = &self.data_points[i];
                    let screen_pos = data_to_screen(point.x, point.y);
                    
                    if plot_rect.contains(screen_pos) {
                        painter.circle_filled(screen_pos, 3.0, point_color);
                        
                        if i > 0 {
                            let prev_point = &self.data_points[i - 1];
                            let prev_screen_pos = data_to_screen(prev_point.x, prev_point.y);
                            if plot_rect.contains(prev_screen_pos) {
                                painter.line_segment([prev_screen_pos, screen_pos], egui::Stroke::new(1.5, line_color));
                            }
                        }
                    }
                }
                
                // Draw axes labels
                let label_color = egui::Color32::from_rgb(200, 200, 200);
                painter.text(
                    egui::pos2(plot_rect.left() + 5.0, plot_rect.bottom() - 15.0),
                    egui::Align2::LEFT_BOTTOM,
                    format!("X: {:.2} - {:.2}", data_min_x - self.pan_x, data_max_x - self.pan_x),
                    egui::FontId::monospace(10.0),
                    label_color,
                );
                painter.text(
                    egui::pos2(plot_rect.left() + 5.0, plot_rect.top() + 5.0),
                    egui::Align2::LEFT_TOP,
                    format!("Y: {:.2} - {:.2}", data_min_y - self.pan_y, data_max_y - self.pan_y),
                    egui::FontId::monospace(10.0),
                    label_color,
                );
                painter.text(
                    egui::pos2(plot_rect.right() - 5.0, plot_rect.top() + 5.0),
                    egui::Align2::RIGHT_TOP,
                    format!("Zoom: {:.2}x", self.zoom_level),
                    egui::FontId::monospace(10.0),
                    label_color,
                );
            }
            
            // Instructions
            ui.small("🖱️ Wheel: Zoom | Drag: Pan | Load Sample: Generate data | Drop: Load CSV/XVG files");
        });
        
        // Handle dropped files
        if !ctx.input(|i| i.raw.dropped_files.is_empty()) {
            ctx.input(|i| {
                for file in &i.raw.dropped_files {
                    if let Some(path) = &file.path {
                        let filename = path.file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("unknown")
                            .to_string();
                        
                        if let Ok(content) = std::fs::read_to_string(path) {
                            self.filename = filename.clone();
                            
                            if filename.ends_with(".xvg") {
                                self.load_xvg(&content);
                            } else if filename.ends_with(".csv") {
                                self.load_csv(&content);
                            } else {
                                // Try as space-separated or CSV
                                if content.lines().next().map(|l| l.contains(',')).unwrap_or(false) {
                                    self.load_csv(&content);
                                } else {
                                    self.load_xvg(&content);
                                }
                            }
                        }
                    }
                }
            });
        }
    }
}

fn main() -> Result<(), eframe::Error> {
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "XVG Viewer",
        options,
        Box::new(|_cc| Box::<PlotterApp>::default()),
    )
}
