use crate::Route;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SecuritySettings {
    pub pin_enabled: bool,
    pub setup_prompted: bool,
    pub screenshot_block_all: bool,
    pub lock_timeout_ms: u64,
}
impl Default for SecuritySettings {
    fn default() -> Self {
        Self {
            pin_enabled: false,
            setup_prompted: false,
            screenshot_block_all: false,
            lock_timeout_ms: 60_000,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    RootBlocked,
    Loading,
    Locked,
    PinSetup,
    Screen(Route),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackOutcome {
    Consumed,
    ExitToAndroid,
}
#[derive(Clone, Debug)]
pub struct Shell {
    settings: Option<SecuritySettings>,
    signed_in: bool,
    locked: bool,
    rooted: Option<bool>,
    route: Route,
    stopped_at: Option<u64>,
}
impl Default for Shell {
    fn default() -> Self {
        Self::new()
    }
}
impl Shell {
    pub fn new() -> Self {
        Self {
            settings: None,
            signed_in: false,
            locked: true,
            rooted: None,
            route: Route::Login,
            stopped_at: None,
        }
    }
    /// Call only after **both** local profile and security data have loaded. Unknown
    /// root assessment remains a separate blocking state; no default unprotected frame.
    pub fn hydrate(&mut self, s: SecuritySettings, signed_in: bool) {
        self.locked = if let Some(old) = self.settings {
            s.pin_enabled && (!old.pin_enabled || self.locked)
        } else {
            s.pin_enabled
        };
        if self.settings.is_none() || self.signed_in != signed_in {
            self.route = if signed_in { Route::Home } else { Route::Login };
        }
        self.settings = Some(s);
        self.signed_in = signed_in;
    }
    pub fn set_rooted(&mut self, is_rooted: bool) {
        self.rooted = Some(is_rooted);
    }
    pub fn surface(&self) -> Surface {
        if self.rooted == Some(true) {
            return Surface::RootBlocked;
        }
        let s = match (self.rooted, self.settings) {
            (Some(false), Some(s)) => s,
            _ => return Surface::Loading,
        };
        if self.locked {
            return Surface::Locked;
        }
        if self.signed_in && !s.setup_prompted && !s.pin_enabled && !self.route.is_portal() {
            return Surface::PinSetup;
        }
        Surface::Screen(self.route)
    }
    pub fn needs_secure_window(&self) -> bool {
        !matches!(self.surface(),Surface::Screen(r) if r!=Route::Login && !r.is_portal() && self.settings.is_some_and(|s|!s.screenshot_block_all))
    }
    pub fn tabs_visible(&self) -> bool {
        matches!(self.surface(),Surface::Screen(r) if self.signed_in && r!=Route::Login && !r.is_portal())
    }
    pub fn go(&mut self, to: Route) -> bool {
        if !matches!(self.surface(), Surface::Screen(_)) || matches!(to,Route::Subject(n) if n<=0) {
            return false;
        }
        if !self.signed_in && !matches!(to, Route::Login | Route::Sync) {
            return false;
        }
        if self.signed_in && to == Route::Login {
            return false;
        } // use explicit logout
        self.route = to;
        true
    }
    pub fn back(&mut self) -> BackOutcome {
        match self.surface() {
            Surface::Screen(r) if r.is_tab() || r == Route::Login => BackOutcome::ExitToAndroid,
            Surface::Screen(_) => {
                self.route = if self.signed_in {
                    Route::Home
                } else {
                    Route::Login
                };
                BackOutcome::Consumed
            }
            // Finishing the Activity at a gate does not unlock it or enter the data view.
            _ => BackOutcome::ExitToAndroid,
        }
    }
    /// The platform must call this only after successfully verifying a PIN or biometric.
    pub fn unlock_verified(&mut self) -> bool {
        if self.surface() == Surface::Locked {
            self.locked = false;
            true
        } else {
            false
        }
    }
    /// True only when valid persisted security settings have been refreshed.
    pub fn skip_setup_committed(&mut self) -> bool {
        if self.surface() != Surface::PinSetup {
            return false;
        }
        if let Some(ref mut s) = self.settings {
            s.setup_prompted = true;
        }
        true
    }
    /// A checked official session transition is distinct from tapping the login button.
    pub fn signed_in_verified(&mut self) -> bool {
        if !matches!(
            self.surface(),
            Surface::Screen(Route::Sync | Route::AutoSync)
        ) {
            return false;
        }
        self.signed_in = true;
        self.route = Route::Home;
        true
    }
    pub fn signed_out(&mut self) {
        self.signed_in = false;
        self.route = Route::Login;
    }
    /// Platform passes monotonic elapsed time, not wall time.
    pub fn on_background(&mut self, t_ms: u64) {
        if self.stopped_at.is_none() {
            self.stopped_at = Some(t_ms);
        }
    }
    pub fn on_foreground(&mut self, t_ms: u64) {
        if let Some(then) = self.stopped_at.take() {
            if let Some(s) = self.settings {
                if s.pin_enabled
                    && t_ms
                        .checked_sub(then)
                        .map_or(true, |dt| dt >= s.lock_timeout_ms)
                {
                    self.locked = true;
                }
            }
        }
    }
}
