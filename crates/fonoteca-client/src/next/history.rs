//! Where the person has been, for the back and forward buttons.

pub struct History<Place> {
    places: Vec<Place>,
    position: usize,
}

impl<Place: PartialEq + Clone> History<Place> {
    pub fn starting_at(first: Place) -> Self {
        Self {
            places: vec![first],
            position: 0,
        }
    }

    pub fn current(&self) -> &Place {
        &self.places[self.position]
    }

    /// Goes to a new place, dropping whatever lay ahead. Returns false, and changes nothing, when
    /// the person is there already.
    pub fn visit(&mut self, place: Place) -> bool {
        if *self.current() == place {
            return false;
        }
        self.places.truncate(self.position + 1);
        self.places.push(place);
        self.position += 1;
        true
    }

    pub fn back(&mut self) -> Option<Place> {
        let earlier = self.position.checked_sub(1)?;
        self.position = earlier;
        Some(self.current().clone())
    }

    pub fn forward(&mut self) -> Option<Place> {
        let later = self.position + 1;
        if later >= self.places.len() {
            return None;
        }
        self.position = later;
        Some(self.current().clone())
    }

    pub fn can_go_back(&self) -> bool {
        self.position > 0
    }

    pub fn can_go_forward(&self) -> bool {
        self.position + 1 < self.places.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_and_forward_walk_the_places_visited() {
        let mut history = History::starting_at("home");
        history.visit("albums");
        history.visit("album");
        assert_eq!(history.back(), Some("albums"));
        assert_eq!(history.back(), Some("home"));
        assert_eq!(history.back(), None);
        assert_eq!(history.forward(), Some("albums"));
        assert!(history.can_go_back() && history.can_go_forward());
    }

    #[test]
    fn visiting_drops_what_lay_ahead() {
        let mut history = History::starting_at("home");
        history.visit("albums");
        history.back();
        history.visit("artists");
        assert!(!history.can_go_forward());
        assert_eq!(history.back(), Some("home"));
    }

    #[test]
    fn visiting_the_current_place_changes_nothing() {
        let mut history = History::starting_at("home");
        assert!(!history.visit("home"));
        assert!(!history.can_go_back());
    }

    #[test]
    fn the_ends_have_nowhere_to_go() {
        let mut history = History::starting_at("home");
        assert_eq!(history.back(), None);
        assert_eq!(history.forward(), None);
    }
}
