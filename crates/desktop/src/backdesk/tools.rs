//! [`cc_core::traits::BackDesk`] for the back desk, so tools and the
//! background hub need no platform crate.

use super::BackDesktop;
use async_trait::async_trait;
use cc_core::Result;
use cc_core::traits::AppEntry;
use std::path::Path;

#[async_trait]
impl cc_core::traits::BackDesk for BackDesktop {
    async fn open_browser(&self, url: Option<&str>) -> Result<()> {
        let _ = url;
        todo!("C3: BackDesk::open_browser")
    }
    async fn open(&self, path: &Path) -> Result<()> {
        let _ = path;
        todo!("C3: gio open on the back desk")
    }
    async fn launch(&self, app: &AppEntry) -> Result<()> {
        let _ = app;
        todo!("C3: Chrome with the task's profile, else gio launch on the back desk")
    }
    async fn current_url(&self) -> Option<String> {
        todo!("C3: BackDesk::current_url")
    }
    async fn begin_task(&self) {
        todo!("C3: BackDesk::begin_task")
    }
    fn finish_task(&self) {
        todo!("C3: BackDesk::finish_task")
    }
    async fn release_task(&self) {
        todo!("C3: BackDesk::release_task")
    }
}
