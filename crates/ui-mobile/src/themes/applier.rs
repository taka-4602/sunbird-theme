//! Rewrites Phoenix UI-op batches to apply custom colors, fonts, icons and
//! emoji, and tracks original props so live views update immediately when the
//! theme changes or is cleared.

use std::collections::{HashMap, HashSet};

use phoenix_wire::{Key, Value};

use crate::{
   ChildEdit, Op, Prop, Props, ViewKind, get_prop, prop, set_prop,
   themes::{
      color::{Category, ColorPalette, infer_base_from_background},
      emoji,
      fonts::{DEFAULT_FONT_WEIGHT, resolve_font_path},
      state::{
         BackgroundSelection, ColorsSelection, EmojiSelection, FontsSelection, IconsSelection,
         ThemeBase, ThemesState,
      },
   },
};

const ACTIVE_BACKGROUND: Prop = prop!("activeBackground");
const LOADING_BACKGROUND: Prop = prop!("loadingBackground");
const SCRIM_COLOR: Prop = prop!("scrimColor");
const NAV_SCRIM_COLOR: Prop = prop!("navScrimColor");
const BG: Prop = prop!("bg");
const PLACEHOLDER_COLOR: Prop = prop!("placeholderColor");
const SELECTION_COLOR: Prop = prop!("selectionColor");
const BORDER_COLOR: Prop = prop!("borderColor");
const ACTIVE_BORDER_COLOR: Prop = prop!("activeBorderColor");
const FOCUS_BORDER_COLOR: Prop = prop!("focusBorderColor");
const BG_BORDER: Prop = prop!("bgBorder");
const BORDER_LEFT: Prop = prop!("borderLeft");
const ACTIVE_BORDER_LEFT: Prop = prop!("activeBorderLeft");
const TINT: Prop = prop!("tint");
const HANDLE_COLOR: Prop = prop!("handleColor");
const MIN_TRACK_TINT: Prop = prop!("minTrackTint");
const MAX_TRACK_TINT: Prop = prop!("maxTrackTint");
const THUMB_TINT: Prop = prop!("thumbTint");
const ELEVATION_COLOR: Prop = prop!("elevationColor");
const SPANS: Prop = prop!("spans");
const VALUE_SPANS: Prop = prop!("valueSpans");
const BACKGROUND_GRADIENT: Prop = prop!("backgroundGradient");
const ACTIVE_BACKGROUND_GRADIENT: Prop = prop!("activeBackgroundGradient");
const TEXT_GRADIENT: Prop = prop!("textGradient");
const MASK_GRADIENT: Prop = prop!("maskGradient");
const COLORS: Prop = prop!("colors");
const SHADOW: Prop = prop!("shadow");
const ACTIVE_SHADOW: Prop = prop!("activeShadow");
const TEXT_SHADOW: Prop = prop!("textShadow");
const BG_SHADOW: Prop = prop!("bgShadow");
const SWIPE_SHADOW: Prop = prop!("swipeShadow");
const FONT_WEIGHT: Prop = prop!("fontWeight");
const ITALIC: Prop = prop!("italic");
const IMAGE: Prop = prop!("image");
const ICON: Prop = prop!("icon");
const LEADING_ICON: Prop = prop!("leadingIcon");
const ABSOLUTE: Prop = prop!("absolute");
const TOP: Prop = prop!("top");
const LEFT: Prop = prop!("left");
const WIDTH: Prop = prop!("width");
const HEIGHT: Prop = prop!("height");
const RESIZE_MODE: Prop = prop!("resizeMode");
const ALPHA: Prop = prop!("alpha");
const BLUR: Prop = prop!("blur");
const ACCESSIBILITY_HIDDEN: Prop = prop!("accessibilityHidden");

/// First id handed to injected nodes, decremented per node. Phoenix's own ids
/// count up from small values and never reach this range.
const INJECTED_ID_BASE: i32 = 0x7FFF_F000;

/// Renders `(codepoints, font)` into a local PNG path for font-based emoji
/// packs.
pub type EmojiRenderer<'a> = &'a dyn Fn(&str, &str) -> Option<String>;

/// Live theme engine that rewrites UI-op batches and tracks original props for
/// instant re-theming.
pub struct ThemeApplier {
   base: ThemeBase,
   base_explicit: bool,
   state: ThemesState,
   palette: ColorPalette,
   /// Original un-themed themeable props per live node id.
   originals: HashMap<i32, NodeOriginals>,
   /// Live `panels-chat` container ids — the pane that holds the message
   /// list. The background image is injected under these only, so the
   /// channel/member panes keep their opaque surfaces on phone layouts.
   bg_parents: HashSet<i32>,
   /// Injected background image node per pane (`pane_id -> image_id`).
   bg_images: HashMap<i32, i32>,
   /// Next id for an injected node (counts down from `INJECTED_ID_BASE`).
   next_injected_id: i32,
}

struct NodeOriginals {
   kind: ViewKind,
   props: Props,
}

impl Default for ThemeApplier {
   fn default() -> Self {
      Self::new()
   }
}

impl ThemeApplier {
   #[must_use]
   pub fn new() -> Self {
      Self {
         base: ThemeBase::default(),
         base_explicit: false,
         state: ThemesState::default(),
         palette: ColorPalette::default(),
         originals: HashMap::new(),
         bg_parents: HashSet::new(),
         bg_images: HashMap::new(),
         next_injected_id: INJECTED_ID_BASE,
      }
   }

   #[must_use]
   pub const fn base(&self) -> ThemeBase {
      self.base
   }

   #[must_use]
   pub const fn state(&self) -> &ThemesState {
      &self.state
   }

   /// True when any color, font, icon, or emoji override is active.
   #[must_use]
   pub fn is_active(&self) -> bool {
      !self.palette.is_empty()
         || self
            .state
            .fonts
            .as_ref()
            .is_some_and(|fonts| !fonts.families.is_empty())
         || self
            .state
            .icons
            .as_ref()
            .is_some_and(|icons| !icons.icons.is_empty() || !icons.drawables.is_empty())
         || self
            .state
            .emoji
            .as_ref()
            .is_some_and(|emoji| emoji.images.is_some() || emoji.font.is_some())
         || self.background().is_some()
   }

   /// Whether background image nodes are currently injected.
   #[must_use]
   pub fn has_injections(&self) -> bool {
      !self.bg_images.is_empty()
   }

   /// The theme's background image, when set with a non-empty URL.
   fn background(&self) -> Option<&BackgroundSelection> {
      self
         .state
         .colors
         .as_ref()
         .and_then(|colors| colors.background.as_ref())
         .filter(|background| !background.url.is_empty())
   }

   /// Updates the active base theme (e.g. from `AppState.setTheme`), rebuilding
   /// the color palette if needed. Returns `true` if the base changed.
   pub fn set_base(&mut self, base: ThemeBase) -> bool {
      self.base_explicit = true;
      if self.base == base {
         return false;
      }
      self.base = base;
      self.rebuild_palette();
      true
   }

   pub fn set_state(&mut self, state: ThemesState) {
      self.state = state;
      self.rebuild_palette();
   }

   pub fn set_colors(&mut self, colors: Option<ColorsSelection>) {
      self.state.colors = colors;
      self.rebuild_palette();
   }

   pub fn set_fonts(&mut self, fonts: Option<FontsSelection>) {
      self.state.fonts = fonts;
   }

   pub fn set_icons(&mut self, icons: Option<IconsSelection>) {
      self.state.icons = icons;
   }

   pub fn set_emoji(&mut self, emoji: Option<EmojiSelection>) {
      self.state.emoji = emoji;
   }

   fn rebuild_palette(&mut self) {
      self.palette = self
         .state
         .colors
         .as_ref()
         .map_or_else(ColorPalette::default, |colors| {
            ColorPalette::build(colors, self.base)
         });
   }

   /// Records original themeable props from `ops` and rewrites `ops` in place
   /// when overrides are active. Returns `true` if any op was modified or
   /// appended.
   pub fn rewrite_batch(&mut self, ops: &mut Vec<Op>) -> bool {
      self.rewrite_batch_with_emoji(ops, None)
   }

   /// Like [`Self::rewrite_batch`], with an optional callback that renders
   /// `(codepoints, font)` into a local PNG path for font-based emoji packs.
   pub fn rewrite_batch_with_emoji(
      &mut self,
      ops: &mut Vec<Op>,
      draw_emoji: Option<EmojiRenderer<'_>>,
   ) -> bool {
      if !self.base_explicit
         && let Some(inferred) = detect_base(ops)
         && inferred != self.base
      {
         self.base = inferred;
         self.rebuild_palette();
      }

      self.track_originals(ops);

      if !self.is_active() {
         return false;
      }

      let mut changed = false;
      for op in ops.iter_mut() {
         match op {
            Op::Create { kind, props, .. } => {
               changed |= self.apply_to_props(Some(kind), props, draw_emoji);
            },
            Op::Update { id, props } => {
               let kind = self.originals.get(id).map(|entry| entry.kind.clone());
               changed |= self.apply_to_props(kind.as_ref(), props, draw_emoji);
            },
            _ => {},
         }
      }

      // Keep injected background images pinned as the first child of their
      // pane: `Children` replaces the whole list and `ChildEdits` cursors were
      // computed without our node, so both would drop it unguarded.
      if !self.bg_images.is_empty() {
         for op in ops.iter_mut() {
            match op {
               Op::Children { id, ids } => {
                  if let Some(&image) = self.bg_images.get(id)
                     && !ids.contains(&image)
                  {
                     ids.insert(0, image);
                     changed = true;
                  }
               },
               Op::ChildEdits { id, edits } => {
                  if self.bg_images.contains_key(id) {
                     edits.insert(
                        0,
                        ChildEdit {
                           keep: 1,
                           del:  0,
                           ins:  Vec::new(),
                        },
                     );
                     changed = true;
                  }
               },
               _ => {},
            }
         }
      }

      if self.background().is_some() {
         let pending: Vec<i32> = self
            .bg_parents
            .iter()
            .filter(|pane| !self.bg_images.contains_key(*pane))
            .copied()
            .collect();
         for pane in pending {
            ops.extend(self.inject_background(pane));
            changed = true;
         }
      }

      changed
   }

   /// Builds `Op::Update` ops to apply the current theme (or restore original
   /// props when cleared) across all tracked live nodes, plus the ops that
   /// inject, update, or delete background image nodes.
   pub fn refresh_ops(&mut self) -> Vec<Op> {
      self.refresh_ops_with_emoji(None)
   }

   /// Like [`Self::refresh_ops`], with an optional font-based emoji renderer.
   pub fn refresh_ops_with_emoji(
      &mut self,
      draw_emoji: Option<EmojiRenderer<'_>>,
   ) -> Vec<Op> {
      let mut ops = Vec::with_capacity(self.originals.len());
      let active = self.is_active();
      for (&id, entry) in &self.originals {
         let is_text_like = matches!(entry.kind, ViewKind::Text | ViewKind::Input);
         if entry.props.is_empty() && !is_text_like {
            continue;
         }
         let mut props = entry.props.clone();
         if active {
            let _ = self.apply_to_props(Some(&entry.kind), &mut props, draw_emoji);
         }
         // Omitting `fontFamily` in `Op::Update` leaves a previously injected
         // custom font on the Android view; send `Null` to restore Phoenix's
         // default typeface when no override applies.
         if is_text_like && get_prop(&props, Prop::FONT_FAMILY).is_none() {
            props.push((Prop::FONT_FAMILY, Value::Null));
         }
         if !props.is_empty() {
            ops.push(Op::Update { id, props });
         }
      }

      let background = self.background().cloned();
      let panes: Vec<i32> = self.bg_parents.iter().copied().collect();
      for pane in panes {
         match (&background, self.bg_images.get(&pane).copied()) {
            (Some(_), None) => ops.extend(self.inject_background(pane)),
            (Some(background), Some(image)) => ops.push(Op::Update {
               id: image,
               props: background_props(background),
            }),
            (None, Some(image)) => {
               ops.push(Op::Delete { ids: vec![image] });
               self.bg_images.remove(&pane);
            },
            (None, None) => {},
         }
      }
      ops
   }

   /// Appends the `Create` + `ChildEdits` ops that place an absolutely
   /// positioned background image as the first child of `pane`.
   fn inject_background(&mut self, pane: i32) -> Vec<Op> {
      let Some(background) = self.background().cloned() else {
         return Vec::new();
      };
      let id = self.next_injected_id;
      self.next_injected_id -= 1;
      self.bg_images.insert(pane, id);
      vec![
         Op::Create {
            id,
            kind: ViewKind::Image,
            props: background_props(&background),
         },
         Op::ChildEdits {
            id: pane,
            edits: vec![ChildEdit {
               keep: 0,
               del:  0,
               ins:  vec![id],
            }],
         },
      ]
   }

   fn track_originals(&mut self, ops: &[Op]) {
      for op in ops {
         match op {
            Op::Create { id, kind, props } => {
               if self.bg_images.values().any(|image| image == id) {
                  continue;
               }
               if is_chat_panel(props) {
                  self.bg_parents.insert(*id);
               }
               let kept = props
                  .iter()
                  .filter(|(prop, _)| is_themeable_prop(*prop))
                  .cloned()
                  .collect::<Props>();
               if !kept.is_empty() || matches!(kind, ViewKind::Text | ViewKind::Input) {
                  self.originals.insert(
                     *id,
                     NodeOriginals {
                        kind: kind.clone(),
                        props: kept,
                     },
                  );
               }
            },
            Op::Update { id, props } => {
               if is_chat_panel(props) {
                  self.bg_parents.insert(*id);
               }
               if let Some(entry) = self.originals.get_mut(id) {
                  for (prop, value) in props {
                     if is_themeable_prop(*prop) {
                        set_prop(&mut entry.props, *prop, Some(value.clone()));
                     }
                  }
               }
            },
            Op::Delete { ids } => {
               for id in ids {
                  self.originals.remove(id);
                  self.bg_images.remove(id);
                  self.bg_parents.remove(id);
               }
               // A subtree delete can take an injected node down with it while
               // its pane survives; drop the mapping so it is re-injected.
               self.bg_images.retain(|_, image| !ids.contains(image));
            },
            _ => {},
         }
      }
   }

   fn apply_to_props(
      &self,
      kind: Option<&ViewKind>,
      props: &mut Props,
      draw_emoji: Option<EmojiRenderer<'_>>,
   ) -> bool {
      let mut changed = false;

      if !self.palette.is_empty() {
         for (prop, value) in props.iter_mut() {
            if let Some(category) = color_prop_category(*prop) {
               changed |= remap_color_value(&self.palette, value, category);
            } else if is_gradient_prop(*prop) {
               changed |= remap_gradient(&self.palette, value);
            } else if is_shadow_prop(*prop) {
               changed |= remap_shadow(&self.palette, value);
            }
         }
      }

      if !self.palette.is_empty() || self.state.icons.is_some() || self.state.emoji.is_some() {
         for (prop, value) in props.iter_mut() {
            if *prop == SPANS || *prop == VALUE_SPANS {
               changed |= self.remap_spans(value, draw_emoji);
            }
         }
      }

      if self.state.icons.is_some() || self.state.emoji.is_some() {
         for (prop, value) in props.iter_mut() {
            if !is_uri_prop(*prop) {
               continue;
            }
            let Value::Str(uri) = value else {
               continue;
            };
            if let Some(replacement) = self.resolve_uri(uri, draw_emoji)
               && replacement != *uri
            {
               *uri = replacement;
               changed = true;
            }
         }
      }

      if let Some(fonts) = &self.state.fonts
         && !fonts.families.is_empty()
      {
         let weight = get_prop(props, FONT_WEIGHT)
            .and_then(Value::as_i32)
            .unwrap_or(DEFAULT_FONT_WEIGHT);
         let italic =
            get_prop(props, ITALIC).is_some_and(|value| matches!(value, Value::Bool(true)));
         let current_family = get_prop(props, Prop::FONT_FAMILY).and_then(Value::as_str);
         let is_text_like = matches!(kind, Some(ViewKind::Text | ViewKind::Input));
         if (current_family.is_some() || is_text_like)
            && let Some(path) = resolve_font_path(fonts, current_family, weight, italic)
            && current_family != Some(path)
         {
            set_prop(props, Prop::FONT_FAMILY, Some(Value::Str(path.to_owned())));
            changed = true;
         }
      }

      changed
   }

   fn remap_spans(
      &self,
      value: &mut Value,
      draw_emoji: Option<EmojiRenderer<'_>>,
   ) -> bool {
      let Value::Arr(spans) = value else {
         return false;
      };
      let color_key = Prop::COLOR.key();
      let bg_key = BG.key();
      let bg_border_key = BG_BORDER.key();
      let uri_key = Prop::URI.key();
      let image_key = IMAGE.key();
      let icon_key = ICON.key();
      let remap_colors = !self.palette.is_empty();
      let remap_uris = self.state.icons.is_some() || self.state.emoji.is_some();
      let mut changed = false;
      for span in spans {
         let Value::Obj(entries) = span else {
            continue;
         };
         for (key, field_val) in entries {
            if remap_colors {
               if *key == color_key {
                  changed |= remap_color_value(&self.palette, field_val, Category::Text);
                  continue;
               }
               if *key == bg_key {
                  changed |= remap_color_value(&self.palette, field_val, Category::Background);
                  continue;
               }
               if *key == bg_border_key {
                  changed |= remap_color_value(&self.palette, field_val, Category::Border);
                  continue;
               }
            }
            if remap_uris && (*key == uri_key || *key == image_key || *key == icon_key) {
               match field_val {
                  Value::Str(uri) => {
                     if let Some(replacement) = self.resolve_uri(uri, draw_emoji)
                        && replacement != *uri
                     {
                        *uri = replacement;
                        changed = true;
                     }
                  },
                  Value::Obj(nested) if *key == image_key => {
                     for (nested_key, nested_val) in nested {
                        if *nested_key == uri_key
                           && let Value::Str(uri) = nested_val
                           && let Some(replacement) = self.resolve_uri(uri, draw_emoji)
                           && replacement != *uri
                        {
                           *uri = replacement;
                           changed = true;
                        }
                     }
                  },
                  _ => {},
               }
            }
         }
      }
      changed
   }

   fn resolve_uri(
      &self,
      uri: &str,
      draw_emoji: Option<EmojiRenderer<'_>>,
   ) -> Option<String> {
      if let Some(icons) = &self.state.icons
         && let Some(res_name) = uri.strip_prefix("res://")
      {
         let short = res_name.strip_prefix("ic_mana_").unwrap_or(res_name);
         let pascal_icon = snake_to_pascal_icon(short);
         let replacement = icons
            .icons
            .get(res_name)
            .or_else(|| icons.icons.get(short))
            .or_else(|| icons.icons.get(&pascal_icon))
            .or_else(|| icons.drawables.get(res_name))
            .or_else(|| icons.drawables.get(short))
            .or_else(|| icons.drawables.get(&pascal_icon));
         if let Some(path) = replacement
            && !path.is_empty()
         {
            return Some(as_file_uri(path));
         }
      }

      if let Some(emoji_sel) = &self.state.emoji {
         if let Some(path) = emoji::resolve_asset(emoji_sel, uri) {
            return Some(as_file_uri(&path.to_string_lossy()));
         }
         if let (Some(font), Some(render), Some(codepoints)) = (
            emoji_sel.font.as_deref(),
            draw_emoji,
            emoji::codepoints_from_asset(uri),
         ) && let Some(path) = render(&codepoints, font)
         {
            return Some(as_file_uri(&path));
         }
      }

      None
   }
}

/// Converts a Phoenix `ic_mana_*` stem like `arrow_large_left` to Valenced's
/// React Native icon name `ArrowLargeLeftIcon`.
fn snake_to_pascal_icon(snake: &str) -> String {
   let mut out = String::with_capacity(snake.len() + 4);
   for part in snake.split('_').filter(|part| !part.is_empty()) {
      let mut chars = part.chars();
      if let Some(first) = chars.next() {
         for upper in first.to_uppercase() {
            out.push(upper);
         }
         out.push_str(chars.as_str());
      }
   }
   out.push_str("Icon");
   out
}

/// `accessibilityId` of the pane that holds the message list — the only
/// surface a theme background image is injected under.
const CHAT_PANEL_AID: &str = "panels-chat";

fn is_chat_panel(props: &Props) -> bool {
   matches!(
      get_prop(props, Prop::ACCESSIBILITY_ID),
      Some(Value::Str(aid)) if aid == CHAT_PANEL_AID
   )
}

/// Props for an injected background image: absolutely positioned to fill its
/// pane and drawn behind the pane's real children.
fn background_props(background: &BackgroundSelection) -> Props {
   let mut props: Props = vec![
      (ABSOLUTE, Value::Bool(true)),
      (TOP, Value::F64(0.0)),
      (LEFT, Value::F64(0.0)),
      (WIDTH, Value::Str("fill".to_owned())),
      (HEIGHT, Value::Str("fill".to_owned())),
      (
         Prop::URI,
         Value::Str(
            background
               .resolved
               .clone()
               .unwrap_or_else(|| background.url.clone()),
         ),
      ),
      (RESIZE_MODE, Value::Str("cover".to_owned())),
      (ACCESSIBILITY_HIDDEN, Value::Bool(true)),
   ];
   if let Some(alpha) = background.alpha {
      props.push((ALPHA, Value::F64(alpha)));
   }
   if let Some(blur) = background.blur {
      props.push((BLUR, Value::F64(blur)));
   }
   props
}

fn as_file_uri(path: &str) -> String {
   if path.starts_with("data:")
      || path.starts_with("file://")
      || path.starts_with("https://")
      || path.starts_with("http://")
      || path.starts_with("res://")
   {
      path.to_owned()
   } else {
      format!("file://{path}")
   }
}

fn detect_base(ops: &[Op]) -> Option<ThemeBase> {
   for op in ops {
      let Op::Create { props, .. } = op else {
         continue;
      };
      let Some(bg) = get_prop(props, Prop::BACKGROUND).and_then(value_as_argb) else {
         continue;
      };
      if let Some(base) = infer_base_from_background(bg) {
         return Some(base);
      }
   }
   None
}

fn is_themeable_prop(prop: Prop) -> bool {
   color_prop_category(prop).is_some()
      || prop == SPANS
      || prop == VALUE_SPANS
      || is_gradient_prop(prop)
      || is_shadow_prop(prop)
      || is_uri_prop(prop)
      || prop == Prop::FONT_FAMILY
      || prop == FONT_WEIGHT
      || prop == ITALIC
}

const fn is_uri_prop(prop: Prop) -> bool {
   matches!(prop, Prop::URI | IMAGE | ICON | LEADING_ICON)
}

const fn color_prop_category(prop: Prop) -> Option<Category> {
   match prop {
      Prop::BACKGROUND
      | ACTIVE_BACKGROUND
      | LOADING_BACKGROUND
      | SCRIM_COLOR
      | NAV_SCRIM_COLOR
      | BG => Some(Category::Background),
      Prop::COLOR | PLACEHOLDER_COLOR | SELECTION_COLOR => Some(Category::Text),
      BORDER_COLOR | ACTIVE_BORDER_COLOR | FOCUS_BORDER_COLOR | BG_BORDER | BORDER_LEFT
      | ACTIVE_BORDER_LEFT => Some(Category::Border),
      TINT | HANDLE_COLOR | MIN_TRACK_TINT | MAX_TRACK_TINT | THUMB_TINT | ELEVATION_COLOR => {
         Some(Category::Generic)
      },
      _ => None,
   }
}

const fn is_gradient_prop(prop: Prop) -> bool {
   matches!(
      prop,
      BACKGROUND_GRADIENT | ACTIVE_BACKGROUND_GRADIENT | TEXT_GRADIENT | MASK_GRADIENT | COLORS
   )
}

const fn is_shadow_prop(prop: Prop) -> bool {
   matches!(
      prop,
      SHADOW | ACTIVE_SHADOW | TEXT_SHADOW | BG_SHADOW | SWIPE_SHADOW
   )
}

fn value_as_argb(value: &Value) -> Option<u32> {
   match *value {
      Value::I64(n) => u32::try_from(n).ok().or_else(|| {
         // Signed 32-bit ARGB values sign-extended to i64 (e.g. -1 -> 0xFFFFFFFF).
         i32::try_from(n).ok().map(i32::cast_unsigned)
      }),
      Value::I32(n) => Some(n.cast_unsigned()),
      _ => None,
   }
}

fn write_argb(value: &mut Value, argb: u32) {
   match value {
      Value::I64(slot) => *slot = i64::from(argb),
      Value::I32(slot) => *slot = argb.cast_signed(),
      _ => {},
   }
}

fn remap_color_value(palette: &ColorPalette, value: &mut Value, category: Category) -> bool {
   let Some(argb) = value_as_argb(value) else {
      return false;
   };
   let Some(next) = palette.remap(argb, category) else {
      return false;
   };
   if next == argb {
      return false;
   }
   write_argb(value, next);
   true
}

fn remap_gradient(palette: &ColorPalette, value: &mut Value) -> bool {
   let Value::Arr(items) = value else {
      return false;
   };
   let color_key = Prop::COLOR.key();
   let mut changed = false;
   for item in items {
      match item {
         Value::I64(_) | Value::I32(_) => {
            changed |= remap_color_value(palette, item, Category::Background);
         },
         Value::Obj(entries) => {
            changed |= remap_obj_field(palette, entries, color_key, Category::Background);
         },
         _ => {},
      }
   }
   changed
}

fn remap_shadow(palette: &ColorPalette, value: &mut Value) -> bool {
   let Value::Obj(entries) = value else {
      return false;
   };
   remap_obj_field(palette, entries, Prop::COLOR.key(), Category::Generic)
}

fn remap_obj_field(
   palette: &ColorPalette,
   entries: &mut [(Key, Value)],
   target: Key,
   category: Category,
) -> bool {
   let mut changed = false;
   for (key, value) in entries {
      if *key == target {
         changed |= remap_color_value(palette, value, category);
      }
   }
   changed
}
