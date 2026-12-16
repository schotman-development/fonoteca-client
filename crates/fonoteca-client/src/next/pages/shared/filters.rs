//! The filters editor every list page shares: one `FilterEditor` global in the window, handed to
//! whichever page is on show. A page owns its `FilterPanel`, gives it its items when it wires the
//! editor, and asks it which items pass.

use std::cell::RefCell;
use std::rc::Rc;

use slint::{ComponentHandle, ModelRc, VecModel};

use crate::next::ctx::Ctx;
use crate::next::pages::shared::{model_of, show_rows};
use crate::next::ui::{
    FilterEditor, FilterPicker, FilterRule, FilterValueState, ListChoice, PickerValue,
};
use crate::next::view::filters::{Choice, Filterable, Filters, PickerShown, View};

/// Lends a page's items to what needs them: the values a rule can pick, and the steps of a preset.
pub type ItemsOf<T> = Rc<dyn Fn(&mut dyn FnMut(&[T]))>;

pub struct FilterPanel<T: Filterable> {
    filters: RefCell<Filters<T>>,
    rules: Rc<VecModel<FilterRule>>,
}

impl<T: Filterable> Default for FilterPanel<T> {
    fn default() -> Self {
        Self {
            filters: RefCell::new(Filters::new(T::setup(), Vec::new())),
            rules: Rc::default(),
        }
    }
}

impl<T: Filterable> FilterPanel<T> {
    pub fn open(&self) {
        self.filters.borrow_mut().open();
    }

    pub fn close(&self) {
        self.filters.borrow_mut().close();
    }

    pub fn clear(&self) {
        self.filters.borrow_mut().clear();
    }

    pub fn is_narrowing(&self) -> bool {
        self.filters.borrow().is_narrowing()
    }

    pub fn smart_rules(&self) -> Result<crate::rules::Group<crate::smart::Rule>, String> {
        self.filters.borrow().smart_rules()
    }

    pub fn allowed(&self, items: &[T]) -> Option<Vec<bool>> {
        self.filters.borrow().allowed(items)
    }

    pub fn remove_chip(&self, chip: usize) {
        self.filters.borrow_mut().remove_chip(chip);
    }

    /// Closes the topmost thing of the editor that is open. Returns false when none is.
    pub fn close_overlay(&self) -> bool {
        self.filters.borrow_mut().close_overlay()
    }

    /// Loads what this device kept under the page's name, which the old app keeps too.
    pub fn restore_saved(&self, ctx: &Ctx) {
        let key = self.filters.borrow().key();
        let saved = ctx.source.preferences().saved_filters;
        if let Some(saved) = saved.get(key) {
            self.filters.borrow_mut().set_saved(saved.clone());
        }
    }

    /// Takes the editor off the screen the page leaves, which the global outlives.
    pub fn hide(&self, ctx: &Ctx) {
        self.close();
        if let Some(ui) = ctx.ui() {
            ui.global::<FilterEditor>().set_open(false);
        }
    }

    /// Writes what the editor holds into the window's editor, and returns its chips.
    pub fn show(&self, ctx: &Ctx, items: &[T]) -> View {
        let view = self.filters.borrow().view(items);
        if let Some(ui) = ctx.ui() {
            self.write(&ui.global::<FilterEditor>(), &view);
        }
        view
    }

    fn write(&self, editor: &FilterEditor<'_>, view: &View) {
        let filters = self.filters.borrow();
        editor.set_open(view.is_open);
        editor.set_sentence(view.sentence.into());
        editor.set_empty_line(view.empty_line.into());
        editor.set_match_label(view.match_label.into());
        editor.set_favorites_offered(view.is_favorites_offered);
        editor.set_favorites_only(view.is_favorites_only);
        show_rows(
            &self.rules,
            view.rules
                .iter()
                .map(|rule| FilterRule {
                    field: rule.field.as_str().into(),
                    operator: rule.operator.as_str().into(),
                    value: rule.value.as_str().into(),
                    typed: rule.is_typed,
                    hint: rule.hint.as_str().into(),
                    action: rule.action.into(),
                    valueless: rule.is_valueless,
                })
                .collect(),
        );
        editor.set_picker(match view.picker {
            PickerShown::Nothing => FilterPicker::None,
            PickerShown::Values => FilterPicker::Values,
            PickerShown::Presets => FilterPicker::Presets,
            PickerShown::Fields => FilterPicker::Fields,
            PickerShown::Saved => FilterPicker::SavedFilters,
        });
        editor.set_picker_title(view.picker_title.as_str().into());
        editor.set_picker_placeholder(view.picker_placeholder.as_str().into());
        editor.set_picker_search(filters.picker_search().into());
        editor.set_picker_values(model_of(view.picker_values.iter().map(|value| {
            PickerValue {
                label: value.label.as_str().into(),
                count: value.count.as_str().into(),
                state: if value.is_picked {
                    FilterValueState::Picked
                } else {
                    FilterValueState::Default
                },
            }
        })));
        editor.set_preset_choices(list_choices(&view.preset_choices));
        editor.set_field_choices(list_choices(&view.field_choices));
        editor.set_saved_filter_choices(list_choices(&view.saved_choices));
    }

    /// Hands the editor to this page: what is pressed in it changes the page's filters, and
    /// `changed` draws the page again.
    pub fn wire(self: &Rc<Self>, ctx: &Ctx, with_items: ItemsOf<T>, changed: impl Fn() + 'static) {
        let Some(ui) = ctx.ui() else { return };
        let editor = ui.global::<FilterEditor>();
        editor.set_rules(ModelRc::from(self.rules.clone()));
        let changed = Rc::new(changed);
        let run: Run<T> = {
            let (panel, changed) = (self.clone(), changed.clone());
            Rc::new(move |change| {
                with_items(&mut |items| change(&mut panel.filters.borrow_mut(), items));
                changed();
            })
        };
        let plain = |change: fn(&mut Filters<T>)| {
            let run = run.clone();
            move || run(&|filters, _| change(filters))
        };
        let indexed = |change: fn(&mut Filters<T>, &[T], usize)| {
            let run = run.clone();
            move |index: i32| {
                let index = usize::try_from(index).unwrap_or(usize::MAX);
                run(&|filters, items| change(filters, items, index));
            }
        };
        editor.on_filters_done(plain(Filters::close));
        editor.on_filters_cleared(plain(Filters::clear));
        editor.on_match_clicked(plain(Filters::toggle_matching));
        editor.on_rule_added(plain(Filters::add_rule));
        editor.on_picker_closed(plain(Filters::close_picker));
        editor.on_saved_filters_clicked(plain(Filters::open_saved));
        editor.on_favorites_toggled({
            let run = run.clone();
            move |chosen| run(&|filters, _| filters.set_favorites_only(chosen))
        });
        editor.on_rule_removed(indexed(|filters, _, rule| filters.remove_rule(rule)));
        editor.on_rule_field_clicked(indexed(|filters, _, rule| filters.open_field_choices(rule)));
        editor.on_rule_operator_clicked(indexed(|filters, _, rule| filters.cycle_operator(rule)));
        editor.on_rule_value_clicked(indexed(|filters, _, rule| filters.press_value(rule)));
        editor.on_rule_action_clicked(indexed(|filters, _, rule| filters.open_presets(rule)));
        editor.on_field_picked(indexed(|filters, _, choice| filters.pick_field(choice)));
        editor.on_value_picked(indexed(|filters, items, choice| {
            filters.pick_value(items, choice)
        }));
        editor.on_preset_picked(indexed(|filters, items, choice| {
            filters.pick_preset(items, choice);
        }));
        editor.on_saved_filter_picked(indexed(|filters, _, choice| filters.pick_saved(choice)));
        editor.on_rule_value_edited({
            let run = run.clone();
            move |rule, text| {
                let rule = usize::try_from(rule).unwrap_or(usize::MAX);
                run(&|filters, _| filters.type_value(rule, &text));
            }
        });
        editor.on_picker_search_edited({
            let run = run.clone();
            move |text| run(&|filters, _| filters.set_picker_search(text.to_string()))
        });
        editor.on_saved_filter_saved({
            let (panel, ctx, changed) = (self.clone(), ctx.clone(), changed.clone());
            move || {
                panel.keep_named(&ctx);
                changed();
            }
        });
    }

    /// What the Filters button and the chips of a page do: open the editor, drop the rule a chip
    /// says, drop every rule. `redraw` draws the page again.
    pub fn buttons(self: &Rc<Self>, redraw: impl Fn() + Clone + 'static) -> Buttons {
        let (open, remove, clear) = (self.clone(), self.clone(), self.clone());
        let (redraw_open, redraw_remove, redraw_clear) = (redraw.clone(), redraw.clone(), redraw);
        Buttons {
            open: Box::new(move || {
                open.open();
                redraw_open();
            }),
            remove: Box::new(move |chip| {
                remove.remove_chip(usize::try_from(chip).unwrap_or(usize::MAX));
                redraw_remove();
            }),
            clear: Box::new(move || {
                clear.clear();
                redraw_clear();
            }),
        }
    }

    /// Keeps the rules under the name typed in the editor, where this device keeps them.
    fn keep_named(&self, ctx: &Ctx) {
        let Some(ui) = ctx.ui() else { return };
        let editor = ui.global::<FilterEditor>();
        let mut filters = self.filters.borrow_mut();
        filters.set_saved_name(editor.get_saved_filter_name().to_string());
        if !filters.save_as_named() {
            return;
        }
        editor.set_saved_filter_name("".into());
        let mut preferences = ctx.source.preferences();
        preferences
            .saved_filters
            .insert(filters.key().to_owned(), filters.saved().to_vec());
        ctx.source.keep_preferences(&preferences);
    }
}

/// The three presses of a page's own controls over its list.
pub struct Buttons {
    pub open: Box<dyn Fn()>,
    pub remove: Box<dyn Fn(i32)>,
    pub clear: Box<dyn Fn()>,
}

type Run<T> = Rc<dyn Fn(&dyn Fn(&mut Filters<T>, &[T]))>;

fn list_choices(choices: &[Choice]) -> ModelRc<ListChoice> {
    model_of(choices.iter().map(|choice| ListChoice {
        label: choice.label.as_str().into(),
        heading: choice.is_heading,
        checked: choice.is_checked,
    }))
}
