//! Console command `graphiql:download-assets`.
//!
//! Provenance: ported from `src/DownloadAssetsCommand.php` in `mll-lab/laravel-graphiql` v4.2.0
//! (MIT).

use laravel::console::{Console, clap, command};

use crate::GraphiQLConfig;
use crate::download::download_assets;

/// Download the newest version of the GraphiQL assets to serve them locally.
///
/// Downloads all seven GraphiQL 4, React 18, Plugin Explorer 4, and favicon assets into
/// `public/vendor/graphiql/`, verifying Subresource Integrity digests before writing each file.
///
/// PHP equivalent: `php artisan graphiql:download-assets` (`MLL\GraphiQL\DownloadAssetsCommand`).
#[derive(Debug, clap::Parser)]
#[command(
    name = "graphiql:download-assets",
    about = "Download the newest version of the GraphiQL assets to serve them locally."
)]
pub struct DownloadAssetsCommand;

#[command]
impl DownloadAssetsCommand {
    async fn handle(self, console: &mut Console) -> laravel::Result<u8> {
        let app_config = laravel::config();
        let graphiql = app_config.section::<GraphiQLConfig>().clone();
        let base_path = app_config.app.base_path.clone();

        match download_assets(&graphiql, &base_path).await {
            Ok(report) => {
                for item in &report.files {
                    console.info(format!(
                        "Downloaded {} ({} bytes) -> {}",
                        item.kind.local_path(),
                        item.bytes_written,
                        item.destination.display()
                    ));
                }
                Ok(0)
            }
            Err(err) => {
                console.error(err.to_string());
                Ok(1)
            }
        }
    }
}
